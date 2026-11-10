//! Creación de ventanas. Reemplaza a src/assets/js/windows/mainWindow.js y
//! updateWindow.js de la versión Electron, con los mismos tamaños y opciones.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const MAIN: &str = "main";
pub const UPDATE: &str = "update";

pub const LOGIN_SIZE: (f64, f64) = (480.0, 650.0);
pub const HOME_SIZE: (f64, f64) = (1280.0, 720.0);
const UPDATE_SIZE: (f64, f64) = (400.0, 500.0);

/// Las ventanas solo cargan la interfaz empaquetada del launcher (o el
/// servidor de Vite en desarrollo). Cualquier otra navegación se bloquea,
/// igual que hacía `will-navigate` + `preventDefault()` en Electron.
fn is_app_url(url: &Url) -> bool {
    match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) => true,
        ("http" | "https", Some("tauri.localhost")) => true,
        ("http", Some("127.0.0.1")) => cfg!(debug_assertions) && url.port() == Some(1420),
        _ => false,
    }
}

/// Se ejecuta antes que cualquier script de la página: deja la plataforma como
/// constante de solo lectura para `api.system.platform`.
fn init_script() -> String {
    format!(
        "Object.defineProperty(window, '__MD_PLATFORM__', {{ value: '{}', writable: false, configurable: false }});",
        crate::commands::system::platform()
    )
}

/// Ventana principal (launcher.html). Arranca oculta con el tamaño de login y
/// se muestra al terminar de cargar (equivale a `ready-to-show`).
pub fn create_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(existing) = app.get_webview_window(MAIN) {
        return Ok(existing);
    }

    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("launcher.html".into()))
        .title("MetalDaze-Launcher")
        .inner_size(LOGIN_SIZE.0, LOGIN_SIZE.1)
        .min_inner_size(LOGIN_SIZE.0, LOGIN_SIZE.1)
        .resizable(true)
        .maximizable(true)
        .decorations(false)
        .visible(false)
        .center()
        .initialization_script(init_script())
        .on_navigation(is_app_url)
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()?;

    // La ventana se puede maximizar por vías que no pasan por el botón de la
    // UI (doble click en la barra, snap de Windows): se avisa del estado real
    // para que el ícono de maximizar/restaurar no se desincronice.
    let last_maximized = Arc::new(AtomicBool::new(false));
    let watched = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Resized(_) = event {
            let maximized = watched.is_maximized().unwrap_or(false);
            if last_maximized.swap(maximized, Ordering::Relaxed) != maximized {
                let _ = watched.emit_to(MAIN, "window-maximized-change", maximized);
            }
        }
    });

    Ok(window)
}

/// Ventana de actualización / splash (index.html): fija, sin marco y
/// transparente.
pub fn create_update(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(existing) = app.get_webview_window(UPDATE) {
        return Ok(existing);
    }

    WebviewWindowBuilder::new(app, UPDATE, WebviewUrl::App("index.html".into()))
        .title("Mise à jour")
        .inner_size(UPDATE_SIZE.0, UPDATE_SIZE.1)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .visible(false)
        .center()
        .initialization_script(init_script())
        .on_navigation(is_app_url)
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()
}
