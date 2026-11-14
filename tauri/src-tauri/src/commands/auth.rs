//! Cuentas (docs/api-contract.md, sección 5).
//! Por ahora solo el modo offline; Microsoft, Mojang online y AZauth siguen
//! en stubs.rs.

use serde_json::{json, Value};
use uuid::Uuid;

use crate::commands::db::Secrets;
use crate::error::{ApiError, ApiResult};

/// Equivale a `Mojang.login(nombre)` sin contraseña de minecraft-java-core
/// (build/Authenticator/Mojang.js): no hace ninguna petición, solo arma una
/// cuenta local con un identificador aleatorio de 32 dígitos hexadecimales.
///
/// OJO, comportamiento heredado: la versión Electron llama a esta función en
/// cada arranque para "refrescar" las cuentas offline, así que su `uuid`
/// cambia en cada inicio del launcher. Se conserva igual; decidir en la
/// Fase 3 si conviene un uuid estable derivado del nombre.
#[tauri::command]
pub fn auth_offline_login(secrets: tauri::State<'_, Secrets>, name: String) -> ApiResult<Value> {
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(ApiError::invalid_argument("nombre de usuario no válido"));
    }
    let uuid = Uuid::new_v4().simple().to_string();
    Ok(secrets.keep(json!({
        "access_token": uuid,
        "client_token": uuid,
        "uuid": uuid,
        "name": name,
        "user_properties": "{}",
        "meta": { "online": false, "type": "Mojang" }
    })))
}
