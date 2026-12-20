// ============================================================================
// src/models.rs — Structs, Enums con datos, Option<T>, serde e impl
// ============================================================================
// CONCEPTOS CLAVE DE RUST EN ESTE ARCHIVO:
// 1. Structs + `#[derive(Deserialize, Serialize)]`: contratos de entrada/salida
//    fuertemente tipados (si el JSON viene mal formado, falla antes de correr lógica).
// 2. `Option<T>`: reemplaza a `null`. Si un campo puede faltar, DEBE ser Option<T>.
// 3. `enum` con datos (Algebraic Data Types): cada variante puede llevar sus
//    propios campos (ej. `Degraded { reason }` vs `Healthy` sin datos extra).
// 4. Borrowing (`&self`) vs Ownership (`self` o `Vec<T>`): cuándo leer prestado
//    y cuándo transferir propiedad de la memoria sin clonar innecesariamente.

use serde::{Deserialize, Serialize};

use crate::error::HealthCheckError;

// --- Funciones auxiliares para valores por defecto en serde ---
fn default_max_concurrency() -> usize {
    5
}

fn default_expected_status() -> u16 {
    200
}

fn default_timeout_ms() -> u64 {
    5_000
}

fn default_max_latency_ms() -> u64 {
    1_500
}

/// Payload JSON que recibe la AWS Lambda al ser invocada.
///
/// Ejemplo mínimo de entrada:
/// ```json
/// {
///   "targets": [
///     { "name": "rick-and-morty", "url": "https://rickandmortyapi.com/api/character/1" }
///   ]
/// }
/// ```
#[derive(Debug, Deserialize)]
pub struct CheckRequest {
    /// Lista de endpoints a verificar.
    pub targets: Vec<TargetConfig>,

    /// Límite máximo de peticiones HTTP simultáneas (evita saturar APIs o Lambda).
    /// Si no viene en el JSON, serde llama a `default_max_concurrency()` -> 5.
    #[serde(default = "default_max_concurrency")]
    pub max_concurrency: usize,
}

impl CheckRequest {
    /// Valida el payload completo antes de lanzar peticiones de red.
    ///
    /// Nota sobre Borrowing: recibe `&self` (referencia inmutable prestada),
    /// así que NO consume ni clona `CheckRequest`; solo lo inspecciona.
    pub fn validate(&self) -> Result<(), HealthCheckError> {
        if self.targets.is_empty() {
            return Err(HealthCheckError::EmptyTargets);
        }

        if self.max_concurrency == 0 {
            return Err(HealthCheckError::InvalidConcurrency(self.max_concurrency));
        }

        // Iteramos por referencia (`&self.targets`) para no mover los elementos.
        // El operador `?` retorna inmediatamente si algún target falla la validación.
        for target in &self.targets {
            target.validate()?;
        }

        Ok(())
    }
}

/// Configuración individual de cada endpoint a monitorear.
#[derive(Debug, Clone, Deserialize)]
pub struct TargetConfig {
    /// Nombre legible del servicio (ej. "rick-and-morty-api", "github-status").
    pub name: String,

    /// URL completa a consultar (debe iniciar con http:// o https://).
    pub url: String,

    /// Código HTTP esperado para considerar sano el servicio (por defecto: 200).
    #[serde(default = "default_expected_status")]
    pub expected_status: u16,

    /// Tiempo máximo de espera por intento en milisegundos (por defecto: 5000 ms).
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,

    /// Umbral de latencia en ms. Si responde OK pero tarda más que esto -> DEGRADED.
    #[serde(default = "default_max_latency_ms")]
    pub max_latency_ms: u64,

    /// Cantidad de reintentos adicionales ante fallo de red, timeout o status inesperado.
    #[serde(default)]
    pub retries: u8,

    /// Texto opcional que debe aparecer en el cuerpo de la respuesta (ej. "Rick Sanchez").
    /// `Option<String>` significa: `Some(texto)` si se especificó, o `None` si se omitió.
    #[serde(default)]
    pub expected_body_contains: Option<String>,
}

impl TargetConfig {
    /// Valida las reglas básicas del target antes de hacer llamadas HTTP.
    pub fn validate(&self) -> Result<(), HealthCheckError> {
        // `.trim()` devuelve `&str` (un slice prestado de `self.name`), sin copiar memoria.
        if self.name.trim().is_empty() {
            return Err(HealthCheckError::InvalidTarget {
                name: "<vacío>".to_string(),
                url: self.url.clone(),
                reason: "el nombre no puede estar vacío".to_string(),
            });
        }

        let url = self.url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(HealthCheckError::InvalidTarget {
                name: self.name.clone(),
                url: self.url.clone(),
                reason: "la URL debe comenzar con http:// o https://".to_string(),
            });
        }

        if self.timeout_ms == 0 {
            return Err(HealthCheckError::InvalidTarget {
                name: self.name.clone(),
                url: self.url.clone(),
                reason: "timeout_ms debe ser mayor a 0".to_string(),
            });
        }

        Ok(())
    }
}

/// Estado individual de un endpoint tras evaluarlo.
///
/// CONCEPTO CLAVE (Tagged Enum en serde):
/// `#[serde(tag = "state", rename_all = "UPPERCASE")]` serializa esto de forma súper limpia:
/// - `HealthStatus::Healthy` -> `{"state": "HEALTHY"}`
/// - `HealthStatus::Degraded { reason }` -> `{"state": "DEGRADED", "reason": "..."}`
/// - `HealthStatus::Down { reason }` -> `{"state": "DOWN", "reason": "..."}`
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "UPPERCASE")]
pub enum HealthStatus {
    Healthy,
    Degraded { reason: String },
    Down { reason: String },
}

/// Estado global agregado de todo el lote de endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OverallStatus {
    Healthy,
    Degraded,
    Down,
}

/// Resultado detallado de un endpoint individual.
#[derive(Debug, Clone, Serialize)]
pub struct TargetResult {
    pub name: String,
    pub url: String,
    pub status: HealthStatus,
    /// `None` si la petición falló por timeout o DNS antes de recibir respuesta HTTP.
    pub http_status: Option<u16>,
    pub latency_ms: u64,
    /// Número total de intentos realizados (1 = pasó al primer intento).
    pub attempts: u8,
}

/// Reporte final que devuelve la Lambda en JSON.
#[derive(Debug, Serialize)]
pub struct HealthReport {
    pub overall_status: OverallStatus,
    pub total_targets: usize,
    pub healthy: usize,
    pub degraded: usize,
    pub down: usize,
    pub total_duration_ms: u64,
    pub results: Vec<TargetResult>,
}

impl HealthReport {
    /// Construye el resumen global consumiendo el vector de resultados (`Ownership`).
    ///
    /// Aquí `results: Vec<TargetResult>` se recibe por valor (propiedad transferida)
    /// para guardarlo directamente dentro de `HealthReport` sin hacer ningún `.clone()`.
    pub fn from_results(results: Vec<TargetResult>, total_duration_ms: u64) -> Self {
        let mut healthy = 0;
        let mut degraded = 0;
        let mut down = 0;

        // `match` exhaustivo: si mañana agregamos una 4ta variante a `HealthStatus`,
        // el compilador de Rust nos avisará aquí para que no olvidemos contabilizarla.
        for item in &results {
            match item.status {
                HealthStatus::Healthy => healthy += 1,
                HealthStatus::Degraded { .. } => degraded += 1,
                HealthStatus::Down { .. } => down += 1,
            }
        }

        // Regla DevOps de estado agregado:
        // - Si al menos 1 está DOWN -> todo el reporte es DOWN.
        // - Si ninguno está DOWN pero alguno está DEGRADED -> DEGRADED.
        // - Si todos están bien -> HEALTHY.
        let overall_status = if down > 0 {
            OverallStatus::Down
        } else if degraded > 0 {
            OverallStatus::Degraded
        } else {
            OverallStatus::Healthy
        };

        Self {
            overall_status,
            total_targets: results.len(),
            healthy,
            degraded,
            down,
            total_duration_ms,
            results,
        }
    }
}
