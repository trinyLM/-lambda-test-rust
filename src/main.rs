// ============================================================================
// src/main.rs — Punto de entrada de AWS Lambda (Cold Start vs Warm Start)
// ============================================================================
// CONCEPTOS CLAVE DE RUST + AWS LAMBDA EN ESTE ARCHIVO:
// 1. Módulos (`mod`): organizamos el código en archivos separados con
//    responsabilidades claras (`error`, `models`, `checker`) en lugar de un
//    solo archivo gigante.
// 2. Patrón de Warm Start en AWS Lambda:
//    Todo lo que inicializas dentro de `main()` ANTES de `run(...)` se ejecuta
//    UNA SOLA VEZ durante el Cold Start del contenedor de AWS.
//    Aquí creamos un único `reqwest::Client` (que mantiene su pool de conexiones
//    TLS/HTTP reutilizable) y se lo prestamos (`&client`) al handler en cada
//    invocación posterior.

mod checker;
mod error;
mod models;

use lambda_runtime::{run, service_fn, Error, LambdaEvent};
use reqwest::Client;
use serde_json::{json, Value};

use crate::checker::run_health_checks;
use crate::models::CheckRequest;

/// Handler que AWS Lambda ejecuta en cada invocación.
///
/// Recibe:
/// - `client: &Client` -> referencia prestada al cliente HTTP creado en el Cold Start.
/// - `event: LambdaEvent<Value>` -> contiene `payload` (JSON enviado) y `context` (RequestId, etc.).
async fn function_handler(client: &Client, event: LambdaEvent<Value>) -> Result<Value, Error> {
    let request_id = event.context.request_id;

    // 1. Deserializar el JSON genérico (`Value`) hacia nuestro struct fuertemente tipado `CheckRequest`.
    // Si falta algún campo obligatorio o un tipo es inválido, respondemos 400 con el detalle exacto.
    let request: CheckRequest = match serde_json::from_value(event.payload) {
        Ok(req) => req,
        Err(err) => {
            return Ok(json!({
                "statusCode": 400,
                "request_id": request_id,
                "error": format!("Payload JSON inválido: {err}")
            }));
        }
    };

    // 2. Ejecutar el motor de health-checks concurrente y mapear el `Result` a respuesta JSON.
    match run_health_checks(client, request).await {
        Ok(report) => Ok(json!({
            "statusCode": 200,
            "request_id": request_id,
            "report": report
        })),
        Err(err) => Ok(json!({
            "statusCode": 400,
            "request_id": request_id,
            "error": err.to_string()
        })),
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Inicialización única (Cold Start): creamos el cliente HTTP con un User-Agent descriptivo.
    // Nota: GitHub API y muchas APIs públicas rechazan peticiones que no envíen User-Agent.
    let http_client = Client::builder()
        .user_agent("lambda-test-rust-health-checker/0.1")
        .build()?;

    // Pasamos una referencia `&http_client` al closure asíncrono.
    // Así, el mismo cliente (y sus conexiones keep-alive) se reutiliza en todas las invocaciones.
    let client_ref = &http_client;
    run(service_fn(move |event| function_handler(client_ref, event))).await
}
