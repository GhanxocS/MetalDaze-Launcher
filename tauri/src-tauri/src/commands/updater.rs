//! Actualizaciones del launcher (docs/api-contract.md, sección 8).
//!
//! Reemplaza a `electron-updater` con `tauri-plugin-updater`, manteniendo la
//! pantalla de actualización de siempre (index.js): mismos nombres de evento.
//!
//! - `updater_check` consulta `latest.json` de la última versión publicada.
//!   Si hay una más nueva avisa con `updateAvailable`; si no, con
//!   `update-not-available`. Si la consulta falla, rechaza y la UI sigue con
//!   el arranque normal: un fallo del actualizador nunca impide abrir el launcher.
//! - `updater_start` descarga (avisando con `download-progress`), comprueba
//!   la firma, instala y reinicia.
//!
//! Solo se aceptan paquetes firmados con la clave privada cuya parte pública
//! está en tauri.conf.json (`plugins.updater.pubkey`).

use std::sync::Mutex;

use serde_json::json;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{ApiError, ApiResult};
use crate::windows;

/// La actualización encontrada por `updater_check`, a la espera de `updater_start`.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

fn emit(app: &AppHandle, event: &str, payload: serde_json::Value) {
    let _ = app.emit_to(windows::UPDATE, &format!("updater://{event}"), payload);
}

fn updater_error(err: tauri_plugin_updater::Error) -> ApiError {
    ApiError::new("UPDATER", err.to_string())
}

#[tauri::command]
pub async fn updater_check(app: AppHandle, pending: State<'_, PendingUpdate>) -> ApiResult<()> {
    // En desarrollo no se busca nada (Electron tampoco lo hacía con NODE_ENV=dev).
    if cfg!(debug_assertions) {
        emit(&app, "update-not-available", json!(null));
        return Ok(());
    }
    let found = app.updater().map_err(updater_error)?.check().await.map_err(updater_error)?;
    match found {
        Some(update) => {
            let version = update.version.clone();
            if let Ok(mut slot) = pending.0.lock() {
                *slot = Some(update);
            }
            emit(&app, "updateAvailable", json!({ "version": version }));
        }
        None => emit(&app, "update-not-available", json!(null)),
    }
    Ok(())
}

#[tauri::command]
pub async fn updater_start(app: AppHandle, pending: State<'_, PendingUpdate>) -> ApiResult<()> {
    let update = pending.0.lock().ok().and_then(|mut slot| slot.take());
    let Some(update) = update else {
        emit(&app, "error", json!("no hay ninguna actualización pendiente"));
        return Ok(());
    };
    let mut transferred: u64 = 0;
    let progress_app = app.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                transferred += chunk as u64;
                emit(&progress_app, "download-progress", json!({ "transferred": transferred, "total": total.unwrap_or(transferred) }));
            },
            || {},
        )
        .await;
    match result {
        // En Windows el instalador ya cerró la app; en el resto se reinicia aquí.
        Ok(()) => app.restart(),
        Err(err) => {
            emit(&app, "error", json!(err.to_string()));
            Ok(())
        }
    }
}
