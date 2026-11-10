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
    // ── Backend ──
    /// `POST /players/register`.
    backend_register_player => "Fase 2";

    // ── Cuentas (minecraft-java-core: Microsoft, Mojang, AZauth) ──
    auth_microsoft_login => "Fase 2";
    auth_microsoft_refresh => "Fase 2";
    auth_mojang_refresh => "Fase 3";
    auth_azauth_login => "Fase 3";
    auth_azauth_verify => "Fase 3";

    // ── Juego (minecraft-java-core: Launch) ──
    game_launch => "Fase 2 (puente) / Fase 3 (núcleo en Rust)";
    game_kill => "Fase 2 (puente) / Fase 3 (núcleo en Rust)";

    // ── Instancias en disco ──
    instances_list => "Fase 2";
    instances_read_options => "Fase 2";
    instances_write_options => "Fase 2";
    instances_delete_options => "Fase 2";
    instances_open_root => "Fase 2";
    instances_open_folder => "Fase 2";
    instances_open_latest_crash_report => "Fase 2";
    instances_storage_info => "Fase 2";
    instances_manifest_hash => "Fase 2";
    instances_screenshots => "Fase 2";

    // ── Otros ──
    shell_open_external => "Fase 2";
    dialog_pick_java => "Fase 2";
    server_status => "Fase 2";
    skins_fetch_texture => "Fase 2";
    discord_init => "Fase 2";
    discord_destroy => "Fase 2";
    updater_check => "Fase 2";
    updater_start => "Fase 2";
    updater_latest_release => "Fase 2";
}
