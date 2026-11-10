//! Controles de ventana (docs/api-contract.md, sección 1).
//! Cada comando actúa sobre la ventana que lo invoca.

use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, LogicalSize, WebviewWindow};

use crate::error::ApiResult;
use crate::windows::{self, HOME_SIZE, LOGIN_SIZE, MAIN};

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) -> ApiResult<()> {
    Ok(window.minimize()?)
}

#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow) -> ApiResult<()> {
    if window.is_maximized()? {
        window.unmaximize()?;
    } else {
        window.maximize()?;
    }
    Ok(())
}

/// Ventana principal: cierra la aplicación (igual que `main-window-close`).
/// Ventana de actualización: se cierra solo ella; si era la última ventana,
/// Tauri termina la aplicación.
#[tauri::command]
pub fn window_close(app: AppHandle, window: WebviewWindow) -> ApiResult<()> {
    if window.label() == MAIN {
        app.exit(0);
        Ok(())
    } else {
        Ok(window.close()?)
    }
}

#[tauri::command]
pub fn window_hide(window: WebviewWindow) -> ApiResult<()> {
    Ok(window.hide()?)
}

#[tauri::command]
pub fn window_show(window: WebviewWindow) -> ApiResult<()> {
    window.show()?;
    Ok(window.set_focus()?)
}

// La ventana queda siempre redimensionable a propósito (ver el comentario de
// `main-window-login-size` en src/app.js): una ventana no redimensionable
// rompe el maximizado nativo de Windows. Solo cambian el tamaño mínimo y el
// actual según la pantalla.
fn apply_size(window: &WebviewWindow, (width, height): (f64, f64)) -> ApiResult<()> {
    window.set_resizable(true)?;
    window.set_min_size(Some(LogicalSize::new(width, height)))?;
    window.set_size(LogicalSize::new(width, height))?;
    Ok(window.center()?)
}

#[tauri::command]
pub fn window_set_login_size(window: WebviewWindow) -> ApiResult<()> {
    apply_size(&window, LOGIN_SIZE)
}

#[tauri::command]
pub fn window_set_home_size(window: WebviewWindow) -> ApiResult<()> {
    apply_size(&window, HOME_SIZE)
}

fn set_progress(window: &WebviewWindow, status: ProgressBarStatus, progress: Option<u64>) -> ApiResult<()> {
    Ok(window.set_progress_bar(ProgressBarState { status: Some(status), progress })?)
}

/// Barra de progreso de la barra de tareas: `progress / size`, en porcentaje.
#[tauri::command]
pub fn window_set_progress(window: WebviewWindow, progress: f64, size: f64) -> ApiResult<()> {
    let ratio = if size > 0.0 { (progress / size).clamp(0.0, 1.0) } else { 0.0 };
    set_progress(&window, ProgressBarStatus::Normal, Some((ratio * 100.0).round() as u64))
}

/// Equivale a `setProgressBar(2)` de Electron: progreso indeterminado.
#[tauri::command]
pub fn window_set_progress_indeterminate(window: WebviewWindow) -> ApiResult<()> {
    set_progress(&window, ProgressBarStatus::Indeterminate, None)
}

#[tauri::command]
pub fn window_reset_progress(window: WebviewWindow) -> ApiResult<()> {
    set_progress(&window, ProgressBarStatus::None, None)
}

/// Solo abre las herramientas de desarrollo en builds de depuración.
#[tauri::command]
pub fn window_open_devtools(window: WebviewWindow) -> ApiResult<()> {
    #[cfg(debug_assertions)]
    window.open_devtools();
    #[cfg(not(debug_assertions))]
    let _ = window;
    Ok(())
}

/// La invoca la ventana de actualización cuando termina sus comprobaciones.
/// Es `async` porque en Windows crear una ventana desde un comando síncrono
/// bloquea el hilo principal.
#[tauri::command]
pub async fn window_open_main(app: AppHandle) -> ApiResult<()> {
    windows::create_main(&app)?;
    Ok(())
}
