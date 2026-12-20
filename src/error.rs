// ============================================================================
// src/error.rs — Manejo de errores idiomático en Rust (sin excepciones)
// ============================================================================
// CONCEPTO CLAVE DE RUST:
// Rust NO tiene try/catch ni excepciones. Toda operación que puede fallar
// devuelve un `Result<T, E>`:
//   - Ok(valor)  -> salió bien
//   - Err(error) -> falló con un tipo concreto `E`
//
// Usar un `enum` para los errores nos obliga (en tiempo de compilación) a
// modelar exactamente qué puede salir mal y nos permite propagar errores con `?`.

use thiserror::Error;

/// Errores de validación o inicialización del Health-Checker.
///
/// `#[derive(Debug, Error)]` (de la librería `thiserror`) genera automáticamente
/// las implementaciones de `std::fmt::Display` y `std::error::Error` usando los
/// mensajes definidos en cada atributo `#[error("...")]`.
#[derive(Debug, Error)]
pub enum HealthCheckError {
    /// Error cuando el JSON de entrada no trae ningún endpoint que monitorear.
    #[error("La lista 'targets' no puede estar vacía; envía al menos un endpoint.")]
    EmptyTargets,

    /// Error cuando `max_concurrency` se configura en 0 (bloquearía el Semaphore).
    #[error("max_concurrency debe ser mayor o igual a 1 (valor recibido: {0}).")]
    InvalidConcurrency(usize),

    /// Error cuando una URL está vacía o no empieza con http:// o https://.
    #[error("URL inválida para el target '{name}': '{url}' ({reason})")]
    InvalidTarget {
        name: String,
        url: String,
        reason: String,
    },

    /// `#[from]` le dice a Rust cómo convertir automáticamente un `reqwest::Error`
    /// en `HealthCheckError::HttpClientInit` cuando usamos el operador `?`.
    #[error("No se pudo inicializar el cliente HTTP: {0}")]
    HttpClientInit(#[from] reqwest::Error),
}
