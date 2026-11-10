//! Comandos del contrato window.api que TODAVÍA NO están portados a Rust.
//!
//! Cada uno responde `{ code: "NOT_IMPLEMENTED" }`: nunca datos falsos.
//! Al portar uno, se quita de aquí y se implementa en su propio módulo
//! (el nombre del comando y sus permisos en capabilities/ no cambian).
//! Estado por fase: docs/api-contract.md.

use crate::error::{ApiError, ApiResult};

macro_rules! sin_portar {
    ($($(#[$doc:meta])* $name:ident => $fase:literal;)+) => {
        $(
            $(#[$doc])*
            #[tauri::command]
            pub fn $name() -> ApiResult<()> {
                Err(ApiError::not_implemented(stringify!($name), $fase))
            }
        )+
    };
}

sin_portar! {
    // ── Cuentas (minecraft-java-core: Microsoft, Mojang, AZauth) ──
    auth_microsoft_login => "Fase 2";
    auth_microsoft_refresh => "Fase 2";
    auth_mojang_refresh => "Fase 3";
    auth_azauth_login => "Fase 3";
    auth_azauth_verify => "Fase 3";

    // ── Juego (minecraft-java-core: Launch) ──
    game_launch => "Fase 2 (puente) / Fase 3 (núcleo en Rust)";
    game_kill => "Fase 2 (puente) / Fase 3 (núcleo en Rust)";

    // ── Otros ──
    server_status => "Fase 2";
    updater_check => "Fase 2";
    updater_start => "Fase 2";
    updater_latest_release => "Fase 2";
}
