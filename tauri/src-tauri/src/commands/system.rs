//! Tema, rutas y datos del sistema (docs/api-contract.md, sección 2).

use serde::Serialize;
use sysinfo::System;
use tauri::{AppHandle, Theme, WebviewWindow};

use crate::error::ApiResult;
use crate::paths;

/// `'dark'` → true, `'light'` → false, cualquier otro valor → tema del sistema
/// (igual que `is-dark-theme` con `nativeTheme.shouldUseDarkColors`).
#[tauri::command]
pub fn theme_is_dark(window: WebviewWindow, theme: Option<String>) -> ApiResult<bool> {
    match theme.as_deref() {
        Some("dark") => Ok(true),
        Some("light") => Ok(false),
        _ => Ok(matches!(window.theme()?, Theme::Dark)),
    }
}

#[tauri::command]
pub fn path_user_data(app: AppHandle) -> ApiResult<String> {
    paths::user_data_dir(&app).map(paths::data_path_to_ui_string)
}

#[tauri::command]
pub fn path_app_data(app: AppHandle) -> ApiResult<String> {
    paths::app_data_dir(&app).map(paths::data_path_to_ui_string)
}

#[tauri::command]
pub fn path_instances(app: AppHandle) -> ApiResult<String> {
    paths::instances_dir(&app).map(paths::to_ui_string)
}

/// Mismos valores que `process.platform` de Node, que es lo que compara la UI.
/// No es un comando: se inyecta como constante al crear cada ventana (windows.rs).
pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    }
}

#[derive(Serialize)]
pub struct MemoryInfo {
    /// Memoria física total, en bytes (`os.totalmem()`).
    total: u64,
    /// Memoria física disponible, en bytes (`os.freemem()`).
    free: u64,
}

#[tauri::command]
pub fn system_memory() -> MemoryInfo {
    let mut system = System::new();
    system.refresh_memory();
    MemoryInfo { total: system.total_memory(), free: system.available_memory() }
}
