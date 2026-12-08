//! Errores propios de Jamendo. Los estados HTTP los traduce `module-sdk`.

use module_sdk::module_api::error::{ErrorCode, ModuleError};
use serde::Deserialize;

/// Cabecera de toda respuesta de la API: `code` 0 es éxito.
#[derive(Deserialize)]
pub struct Headers {
    #[serde(default)]
    pub code: i64,
    #[serde(default)]
    pub error_message: String,
}

/// Jamendo responde 200 aun con errores de la aplicación; se leen del `code` de la cabecera.
pub fn check(headers: &Headers) -> Result<(), ModuleError> {
    if headers.code == 0 {
        return Ok(());
    }
    Err(ModuleError::new(
        ErrorCode::ModuleInternal,
        format!("Jamendo error {}: {}", headers.code, headers.error_message),
    ))
}

/// El Client ID se inyecta al compilar y no está en el repositorio.
pub fn missing_client_id() -> ModuleError {
    ModuleError::new(
        ErrorCode::ModuleInternal,
        "Jamendo client_id missing: build with SONARIUM_JAMENDO_CLIENT_ID set",
    )
}

pub fn unavailable(message: impl Into<String>) -> ModuleError {
    ModuleError::new(ErrorCode::ContentUnavailable, message)
}
