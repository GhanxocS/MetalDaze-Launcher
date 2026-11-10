// Lista cerrada de comandos del contrato window.api (docs/api-contract.md).
// Al declararlos aquí, Tauri deja de permitirlos por defecto: cada ventana solo
// puede invocar los que su archivo de capabilities/ autoriza explícitamente
// (permiso "allow-<comando-con-guiones>").
const COMMANDS: &[&str] = &[
    // Ventana
    "window_minimize",
    "window_toggle_maximize",
    "window_close",
    "window_hide",
    "window_show",
    "window_set_login_size",
    "window_set_home_size",
    "window_set_progress",
    "window_set_progress_indeterminate",
    "window_reset_progress",
    "window_open_devtools",
    "window_open_main",
    // Tema, rutas y sistema
    "theme_is_dark",
    "path_user_data",
    "path_app_data",
    "path_instances",
    "system_memory",
    // Base de datos local
    "db_create",
    "db_read",
    "db_read_all",
    "db_update",
    "db_delete",
    // Backend
    "backend_get_config",
    "backend_get_instances",
    "backend_get_tags",
    "backend_get_news",
    "backend_register_player",
    // Cuentas
    "auth_microsoft_login",
    "auth_microsoft_refresh",
    "auth_offline_login",
    "auth_mojang_refresh",
    "auth_azauth_login",
    "auth_azauth_verify",
    // Juego
    "game_launch",
    "game_kill",
    // Instancias en disco
    "instances_list",
    "instances_read_options",
    "instances_write_options",
    "instances_delete_options",
    "instances_open_root",
    "instances_open_folder",
    "instances_open_latest_crash_report",
    "instances_storage_info",
    "instances_manifest_hash",
    "instances_screenshots",
    // Otros
    "shell_open_external",
    "dialog_pick_java",
    "server_status",
    "skins_fetch_texture",
    "discord_init",
    "discord_destroy",
    "updater_check",
    "updater_start",
    "updater_latest_release",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("no se pudo preparar la compilación de Tauri");
}
