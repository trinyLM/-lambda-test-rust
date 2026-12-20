// ============================================================================
// src/checker.rs — Motor concurrente de Health-Checks (tokio + reqwest)
// ============================================================================
// CONCEPTOS CLAVE DE RUST EN ESTE ARCHIVO:
// 1. Funciones puras + Borrowing (`&str`, `&TargetConfig`): `evaluate_response`
//    no hace llamadas de red ni clona datos; por eso es rapidísima y trivial de testear.
// 2. `if let Some(x) = ...`: desempaquetado seguro de `Option<T>`.
// 3. Concurrencia controlada con `Arc<Semaphore>` + `tokio::task::JoinSet`:
//    - `Arc` (Atomic Reference Counting): permite compartir un recurso de forma
//      segura entre múltiples tareas asíncronas/hilos.
//    - `Semaphore`: limita cuántas peticiones HTTP corren al mismo tiempo.
//    - `JoinSet`: lanza tareas en paralelo y recolecta sus resultados conforme terminan.
// 4. Pruebas unitarias nativas (`#[cfg(test)] mod tests`): viven junto al código
//    y NO se compilan dentro del binario final `--release` de AWS Lambda.

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::error::HealthCheckError;
use crate::models::{CheckRequest, HealthReport, HealthStatus, TargetConfig, TargetResult};

/// Evalúa la respuesta de un endpoint contra sus reglas configuradas.
///
/// Observa las firmas con `&` (Borrowing):
/// - `body: &str` recibe un slice de texto prestado (no exige ser dueño del `String`).
/// - `config: &TargetConfig` solo lee la configuración sin moverla ni clonarla.
pub fn evaluate_response(
    http_status: u16,
    latency_ms: u64,
    body: &str,
    config: &TargetConfig,
) -> HealthStatus {
    // Regla 1: El código HTTP debe coincidir con el esperado.
    if http_status != config.expected_status {
        return HealthStatus::Down {
            reason: format!(
                "HTTP status inesperado: recibido {}, esperado {}",
                http_status, config.expected_status
            ),
        };
    }

    // Regla 2: Si el usuario pidió buscar un texto en el body (`Some(expected)`), verificarlo.
    // `if let Some(expected) = &config.expected_body_contains` presta el String interno sin moverlo.
    if let Some(expected) = &config.expected_body_contains {
        if !body.contains(expected.as_str()) {
            return HealthStatus::Down {
                reason: format!("El body de respuesta no contiene el texto esperado: '{expected}'"),
            };
        }
    }

    // Regla 3: Si respondió bien pero más lento que el SLA definido -> DEGRADED.
    if latency_ms > config.max_latency_ms {
        return HealthStatus::Degraded {
            reason: format!(
                "Latencia alta: {} ms (máximo esperado: {} ms)",
                latency_ms, config.max_latency_ms
            ),
        };
    }

    HealthStatus::Healthy
}

/// Ejecuta el health-check de UN solo endpoint, aplicando timeout y reintentos con backoff.
pub async fn check_single_target(client: &Client, config: &TargetConfig) -> TargetResult {
    // saturating_add evita overflow si alguien pasara retries = 255 (u8::MAX).
    let max_attempts = config.retries.saturating_add(1);
    let timeout = Duration::from_millis(config.timeout_ms);

    let mut last_http_status: Option<u16> = None;
    let mut last_latency_ms: u64 = 0;
    let mut last_status = HealthStatus::Down {
        reason: "Sin intentos ejecutados".to_string(),
    };
    let mut attempts_done: u8 = 0;

    for attempt in 1..=max_attempts {
        attempts_done = attempt;
        let started = Instant::now();

        let response_result = client.get(&config.url).timeout(timeout).send().await;

        match response_result {
            Ok(response) => {
                let code = response.status().as_u16();
                last_http_status = Some(code);

                // Optimización: solo leemos el body completo si realmente vamos a inspeccionarlo.
                let body_result = if config.expected_body_contains.is_some() {
                    response.text().await
                } else {
                    Ok(String::new())
                };

                // Medimos la latencia incluyendo la lectura del body si se solicitó.
                last_latency_ms = started.elapsed().as_millis() as u64;

                match body_result {
                    Ok(body) => {
                        last_status = evaluate_response(code, last_latency_ms, &body, config);
                    }
                    Err(err) => {
                        last_status = HealthStatus::Down {
                            reason: format!("Error leyendo el cuerpo de la respuesta: {err}"),
                        };
                    }
                }
            }
            Err(err) => {
                last_latency_ms = started.elapsed().as_millis() as u64;
                last_http_status = None;

                // Clasificamos la causa de fallo de red para un diagnóstico claro en logs/reportes.
                let reason = if err.is_timeout() {
                    format!("Timeout superado tras {} ms", config.timeout_ms)
                } else if err.is_connect() {
                    format!("Error de conexión/DNS hacia el host: {err}")
                } else {
                    format!("Error en petición HTTP: {err}")
                };

                last_status = HealthStatus::Down { reason };
            }
        }

        // Si ya está Healthy o Degraded, no hace falta reintentar.
        if !matches!(last_status, HealthStatus::Down { .. }) {
            break;
        }

        // Backoff lineal simple entre reintentos (200ms, 400ms, 600ms...) si aún quedan intentos.
        if attempt < max_attempts {
            tokio::time::sleep(Duration::from_millis(200 * u64::from(attempt))).await;
        }
    }

    TargetResult {
        name: config.name.clone(),
        url: config.url.clone(),
        status: last_status,
        http_status: last_http_status,
        latency_ms: last_latency_ms,
        attempts: attempts_done,
    }
}

/// Orquesta todos los health-checks en paralelo con concurrencia controlada.
pub async fn run_health_checks(
    client: &Client,
    request: CheckRequest,
) -> Result<HealthReport, HealthCheckError> {
    // 1. Validación temprana: el operador `?` devuelve Err(...) si algo viene mal.
    request.validate()?;

    let batch_started = Instant::now();

    // `Arc<Semaphore>` permite compartir los permisos de concurrencia entre todas las tareas.
    let semaphore = Arc::new(Semaphore::new(request.max_concurrency));
    let mut join_set: JoinSet<(usize, TargetResult)> = JoinSet::new();

    // `into_iter().enumerate()` consume `request.targets` entregando cada `TargetConfig`
    // directamente a su tarea sin necesidad de clonar toda la lista.
    for (index, target) in request.targets.into_iter().enumerate() {
        // `reqwest::Client` usa un `Arc` internamente: `.clone()` es baratísimo (solo copia el puntero
        // al pool de conexiones compartidas, NO crea un cliente nuevo ni abre nuevos sockets).
        let client_ref = client.clone();
        let sem_ref = Arc::clone(&semaphore);

        // `move` transfiere la propiedad de `target`, `client_ref`, `sem_ref` e `index` a la tarea async.
        join_set.spawn(async move {
            // Adquiere un permiso del semáforo; cuando `_permit` sale del scope (RAII / Drop),
            // Rust libera automáticamente el permiso para que arranque el siguiente endpoint.
            let _permit = sem_ref
                .acquire_owned()
                .await
                .expect("El semáforo nunca se cierra mientras existen tareas activas");

            let result = check_single_target(&client_ref, &target).await;
            (index, result)
        });
    }

    // Recolectamos los resultados a medida que las tareas terminan.
    let mut indexed_results = Vec::new();
    while let Some(joined) = join_set.join_next().await {
        if let Ok(pair) = joined {
            indexed_results.push(pair);
        }
    }

    // Ordenamos por el índice original para que el JSON de salida mantenga el mismo orden
    // en que se enviaron los targets, aunque hayan terminado en distinto orden.
    indexed_results.sort_by_key(|(index, _)| *index);

    // Iterador + `.map()` + `.collect()`: descarta los índices y nos quedamos con Vec<TargetResult>.
    let ordered_results: Vec<TargetResult> = indexed_results
        .into_iter()
        .map(|(_, result)| result)
        .collect();

    let total_duration_ms = batch_started.elapsed().as_millis() as u64;
    Ok(HealthReport::from_results(ordered_results, total_duration_ms))
}

// ============================================================================
// PRUEBAS UNITARIAS (`cargo test`)
// ============================================================================
// Todo lo que está dentro de `#[cfg(test)]` SOLO se compila cuando ejecutas `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::OverallStatus;

    fn sample_target() -> TargetConfig {
        TargetConfig {
            name: "rick-and-morty".to_string(),
            url: "https://rickandmortyapi.com/api/character/1".to_string(),
            expected_status: 200,
            timeout_ms: 5000,
            max_latency_ms: 1000,
            retries: 0,
            expected_body_contains: Some("Rick Sanchez".to_string()),
        }
    }

    #[test]
    fn deserialize_request_uses_defaults() {
        let json = r#"{
            "targets": [
                { "name": "api-test", "url": "https://rickandmortyapi.com/api/character/1" }
            ]
        }"#;

        let req: CheckRequest = serde_json::from_str(json).expect("JSON válido");
        assert_eq!(req.max_concurrency, 5);
        assert_eq!(req.targets.len(), 1);
        assert_eq!(req.targets[0].expected_status, 200);
        assert_eq!(req.targets[0].timeout_ms, 5000);
        assert_eq!(req.targets[0].max_latency_ms, 1500);
        assert_eq!(req.targets[0].retries, 0);
        assert_eq!(req.targets[0].expected_body_contains, None);
    }

    #[test]
    fn validate_rejects_empty_targets_and_bad_url() {
        let empty = CheckRequest {
            targets: vec![],
            max_concurrency: 5,
        };
        assert!(matches!(empty.validate(), Err(HealthCheckError::EmptyTargets)));

        let bad_url = CheckRequest {
            targets: vec![TargetConfig {
                url: "ftp://servidor-invalido".to_string(),
                ..sample_target()
            }],
            max_concurrency: 5,
        };
        assert!(matches!(
            bad_url.validate(),
            Err(HealthCheckError::InvalidTarget { .. })
        ));
    }

    #[test]
    fn evaluate_response_returns_healthy_when_all_rules_pass() {
        let cfg = sample_target();
        let status = evaluate_response(200, 250, r#"{"name":"Rick Sanchez"}"#, &cfg);
        assert_eq!(status, HealthStatus::Healthy);
    }

    #[test]
    fn evaluate_response_returns_degraded_when_latency_exceeds_sla() {
        let cfg = sample_target();
        let status = evaluate_response(200, 1800, r#"{"name":"Rick Sanchez"}"#, &cfg);
        assert!(matches!(status, HealthStatus::Degraded { .. }));
    }

    #[test]
    fn evaluate_response_returns_down_on_wrong_status_or_missing_body() {
        let cfg = sample_target();

        let wrong_code = evaluate_response(503, 120, r#"{"name":"Rick Sanchez"}"#, &cfg);
        assert!(matches!(wrong_code, HealthStatus::Down { .. }));

        let missing_text = evaluate_response(200, 120, r#"{"name":"Morty Smith"}"#, &cfg);
        assert!(matches!(missing_text, HealthStatus::Down { .. }));
    }

    #[test]
    fn report_aggregates_overall_status_correctly() {
        let make_result = |status: HealthStatus| TargetResult {
            name: "svc".to_string(),
            url: "https://example.com".to_string(),
            status,
            http_status: Some(200),
            latency_ms: 100,
            attempts: 1,
        };

        let healthy_report =
            HealthReport::from_results(vec![make_result(HealthStatus::Healthy)], 100);
        assert_eq!(healthy_report.overall_status, OverallStatus::Healthy);

        let degraded_report = HealthReport::from_results(
            vec![
                make_result(HealthStatus::Healthy),
                make_result(HealthStatus::Degraded {
                    reason: "lento".to_string(),
                }),
            ],
            200,
        );
        assert_eq!(degraded_report.overall_status, OverallStatus::Degraded);
        assert_eq!(degraded_report.healthy, 1);
        assert_eq!(degraded_report.degraded, 1);

        let down_report = HealthReport::from_results(
            vec![
                make_result(HealthStatus::Degraded {
                    reason: "lento".to_string(),
                }),
                make_result(HealthStatus::Down {
                    reason: "timeout".to_string(),
                }),
            ],
            300,
        );
        assert_eq!(down_report.overall_status, OverallStatus::Down);
        assert_eq!(down_report.down, 1);
    }
}
