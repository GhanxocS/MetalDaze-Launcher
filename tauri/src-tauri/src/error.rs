//! Error único de los comandos del contrato window.api.
//! La UI lo recibe como `{ code, message }` (docs/api-contract.md, "Reglas").

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }

    /// Comando del contrato que todavía no está portado a Rust.
    /// Nunca se devuelven datos falsos en su lugar.
    pub fn not_implemented(command: &str, fase: &str) -> Self {
        Self::new(
            "NOT_IMPLEMENTED",
            format!("{command} todavía no está portado a Rust ({fase})."),
        )
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new("INVALID_ARGUMENT", message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new("IO", message)
    }

    pub fn network(message: impl Into<String>) -> Self {
        Self::new("NETWORK", message)
    }
}

impl From<std::io::Error> for ApiError {
    fn from(err: std::io::Error) -> Self {
        Self::io(err.to_string())
    }
}

impl From<tauri::Error> for ApiError {
    fn from(err: tauri::Error) -> Self {
        Self::new("WINDOW", err.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(err: serde_json::Error) -> Self {
        Self::io(format!("JSON inválido: {err}"))
    }
}
