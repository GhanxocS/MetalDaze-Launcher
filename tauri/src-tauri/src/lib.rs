//! MetalDaze Launcher — proceso principal (Tauri v2).
//! Reemplaza a src/app.js de la versión Electron. Plan de migración: MIGRACION.md.

mod commands;
mod error;
mod paths;
mod windows;

use commands::{auth, backend, db, stubs, system, window};

pub fn run() {
    tauri::Builder::default()
        // Igual que requestSingleInstanceLock() en Electron: un segundo launcher
        // se cierra solo, sin tocar al que ya está abierto (que puede estar
        // oculto a propósito mientras el juego corre). Debe registrarse primero.
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .manage(db::DbLock::default())
        .manage(backend::Backend::new())
        .setup(|app| {
            // Igual que Electron: en desarrollo se abre directo la ventana
            // principal; en producción primero la de actualización, que abre la
            // principal al terminar. Para ver la de actualización en desarrollo:
            // variable de entorno MD_SPLASH=1.
            let skip_update_window = cfg!(debug_assertions) && std::env::var_os("MD_SPLASH").is_none();
            if skip_update_window {
                windows::create_main(app.handle())?;
            } else {
                windows::create_update(app.handle())?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Ventana
            window::window_minimize,
            window::window_toggle_maximize,
            window::window_close,
            window::window_hide,
            window::window_show,
            window::window_set_login_size,
            window::window_set_home_size,
            window::window_set_progress,
            window::window_set_progress_indeterminate,
            window::window_reset_progress,
            window::window_open_devtools,
            window::window_open_main,
            // Tema, rutas y sistema
            system::theme_is_dark,
            system::path_user_data,
            system::path_app_data,
            system::path_instances,
            system::system_memory,
            // Base de datos local
            db::db_create,
            db::db_read,
            db::db_read_all,
            db::db_update,
            db::db_delete,
            // Backend
            backend::backend_get_config,
            backend::backend_get_instances,
            backend::backend_get_tags,
            backend::backend_get_news,
            // Cuentas (solo modo offline)
            auth::auth_offline_login,
            // Sin portar todavía (NOT_IMPLEMENTED)
            stubs::backend_register_player,
            stubs::auth_microsoft_login,
            stubs::auth_microsoft_refresh,
            stubs::auth_mojang_refresh,
            stubs::auth_azauth_login,
            stubs::auth_azauth_verify,
            stubs::game_launch,
            stubs::game_kill,
            stubs::instances_list,
            stubs::instances_read_options,
            stubs::instances_write_options,
            stubs::instances_delete_options,
            stubs::instances_open_root,
            stubs::instances_open_folder,
            stubs::instances_open_latest_crash_report,
            stubs::instances_storage_info,
            stubs::instances_manifest_hash,
            stubs::instances_screenshots,
            stubs::shell_open_external,
            stubs::dialog_pick_java,
            stubs::server_status,
            stubs::skins_fetch_texture,
            stubs::discord_init,
            stubs::discord_destroy,
            stubs::updater_check,
            stubs::updater_start,
            stubs::updater_latest_release,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar MetalDaze Launcher");
}
