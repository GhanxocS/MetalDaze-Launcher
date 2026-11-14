//! MetalDaze Launcher — proceso principal (Tauri v2).
//! Reemplaza a src/app.js de la versión Electron. Plan de migración: MIGRACION.md.

mod commands;
mod error;
mod modpack;
mod paths;
mod store_crypto;
mod windows;

use commands::{auth, backend, db, discord, external, game, instances, microsoft, stubs, system, updater, window};
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        // Igual que requestSingleInstanceLock() en Electron: un segundo launcher
        // se cierra solo, sin tocar al que ya está abierto (que puede estar
        // oculto a propósito mientras el juego corre). Debe registrarse primero.
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::PendingUpdate::default())
        .manage(db::DbLock::default())
        .manage(db::Secrets::default())
        .manage(backend::Backend::new())
        .manage(discord::Discord::default())
        .manage(game::GameState::new())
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
            // Igual que Electron: Rich Presence desde el arranque. Se conecta en
            // segundo plano para no retrasar la ventana si Discord no responde.
            let discord = app.state::<discord::Discord>().inner().clone();
            tauri::async_runtime::spawn_blocking(move || discord.init());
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
            backend::backend_register_player,
            // Instancias en disco
            instances::instances_list,
            instances::instances_read_options,
            instances::instances_write_options,
            instances::instances_delete_options,
            instances::instances_open_root,
            instances::instances_open_folder,
            instances::instances_open_latest_crash_report,
            instances::instances_storage_info,
            instances::instances_manifest_hash,
            instances::instances_screenshots,
            // Enlaces, diálogo, skins y Discord
            external::shell_open_external,
            external::dialog_pick_java,
            external::skins_fetch_texture,
            discord::discord_init,
            discord::discord_destroy,
            // Juego
            game::game_launch,
            game::game_kill,
            // Actualizador
            updater::updater_check,
            updater::updater_start,
            // Cuentas (solo modo offline)
            auth::auth_offline_login,
            microsoft::auth_microsoft_login,
            microsoft::auth_microsoft_refresh,
            backend::updater_latest_release,
            // Sin portar todavía (NOT_IMPLEMENTED)
            stubs::auth_mojang_refresh,
            stubs::auth_azauth_login,
            stubs::auth_azauth_verify,
            stubs::server_status,
        ])
        .build(tauri::generate_context!())
        .expect("error al iniciar MetalDaze Launcher")
        .run(|app, event| {
            // Al salir se borra la actividad de Discord (antes: before-quit).
            if let tauri::RunEvent::Exit = event {
                app.state::<discord::Discord>().destroy();
                app.state::<game::GameState>().on_app_exit();
            }
        });
}
