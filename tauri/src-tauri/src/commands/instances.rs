//! Instancias en disco (docs/api-contract.md, sección 7).
//!
//! Reemplaza los usos de `fs`/`path` de la UI sobre
//! `%APPDATA%\.MetalDaze\instances\<nombre>\` y los de `storage-open-folder`.
//! La UI solo envía el NOMBRE de la instancia: la ruta la arma este módulo,
//! y un nombre que pudiera salir de esa carpeta se rechaza.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use sha1::{Digest, Sha1};
use sysinfo::Disks;
use tauri::{AppHandle, State};

use crate::commands::backend::Backend;
use crate::error::{ApiError, ApiResult};
use crate::paths;

/// Tamaño máximo aceptado para options.txt (el real ronda los pocos KB).
const MAX_OPTIONS_BYTES: usize = 1024 * 1024;

fn instances_root(app: &AppHandle) -> ApiResult<PathBuf> {
    Ok(paths::instances_dir(app)?.join("instances"))
}

/// Un nombre de instancia es un único nombre de carpeta: sin separadores,
/// sin `..`, sin caracteres que Windows prohíbe en nombres de archivo.
pub fn validate_instance_name(name: &str) -> ApiResult<()> {
    let forbidden = |c: char| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let valid = !name.is_empty()
        && name.chars().count() <= 128
        && name != "."
        && name != ".."
        && !name.chars().any(forbidden)
        && !name.ends_with(' ')
        && !name.ends_with('.')
        && !name.starts_with(' ');
    if valid {
        Ok(())
    } else {
        Err(ApiError::invalid_argument(format!("nombre de instancia no válido: {name:?}")))
    }
}

fn instance_dir(app: &AppHandle, name: &str) -> ApiResult<PathBuf> {
    validate_instance_name(name)?;
    Ok(instances_root(app)?.join(name))
}

fn options_path(app: &AppHandle, name: &str) -> ApiResult<PathBuf> {
    Ok(instance_dir(app, name)?.join("options.txt"))
}

fn open_path(path: &Path) -> ApiResult<()> {
    opener::open(path).map_err(|err| ApiError::io(format!("no se pudo abrir {}: {err}", path.display())))
}

fn modified_ms(path: &Path) -> f64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

/// Nombres de las carpetas de instancia. Lista vacía si la raíz aún no existe.
#[tauri::command]
pub async fn instances_list(app: AppHandle) -> ApiResult<Vec<String>> {
    let root = instances_root(&app)?;
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    Ok(names)
}

/// Contenido de options.txt, o `null` si todavía no existe.
#[tauri::command]
pub async fn instances_read_options(app: AppHandle, name: String) -> ApiResult<Option<String>> {
    match std::fs::read(options_path(&app, &name)?) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// Escribe options.txt (crea la carpeta de la instancia si falta, como hacía
/// `fs.mkdirSync(..., { recursive: true })` en el modo seguro).
#[tauri::command]
pub async fn instances_write_options(app: AppHandle, name: String, text: String) -> ApiResult<()> {
    if text.len() > MAX_OPTIONS_BYTES {
        return Err(ApiError::invalid_argument("options.txt demasiado grande"));
    }
    let path = options_path(&app, &name)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(std::fs::write(path, text)?)
}

/// Borra options.txt; no es error que no exista (`fs.rmSync(..., { force: true })`).
#[tauri::command]
pub async fn instances_delete_options(app: AppHandle, name: String) -> ApiResult<()> {
    match std::fs::remove_file(options_path(&app, &name)?) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Abre `%APPDATA%\.MetalDaze` en el explorador.
#[tauri::command]
pub async fn instances_open_root(app: AppHandle) -> ApiResult<()> {
    open_path(&paths::instances_dir(&app)?)
}

/// Abre la carpeta de una instancia en el explorador.
#[tauri::command]
pub async fn instances_open_folder(app: AppHandle, name: String) -> ApiResult<()> {
    open_path(&instance_dir(&app, &name)?)
}

/// Abre el `.txt` más reciente de `crash-reports/`. Devuelve `false` si no hay ninguno.
#[tauri::command]
pub async fn instances_open_latest_crash_report(app: AppHandle, name: String) -> ApiResult<bool> {
    let dir = instance_dir(&app, &name)?.join("crash-reports");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(false) };
    let latest = entries
        .flatten()
        .filter(|entry| entry.file_type().map(|kind| kind.is_file()).unwrap_or(false))
        .map(|entry| entry.path())
        .filter(|path| path.extension().map(|ext| ext.eq_ignore_ascii_case("txt")).unwrap_or(false))
        .map(|path| (modified_ms(&path), path))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match latest {
        Some((_, path)) => open_path(&path).map(|()| true),
        None => Ok(false),
    }
}

fn folder_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_size(&entry.path()),
            // Los enlaces simbólicos no se siguen: evita ciclos y contar dos veces.
            Ok(kind) if kind.is_symlink() => 0,
            _ => entry.metadata().map(|meta| meta.len()).unwrap_or(0),
        })
        .sum()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    instances_size: u64,
    disk_free: u64,
    disk_total: u64,
}

/// Tamaño de `%APPDATA%\.MetalDaze` y espacio libre/total del disco donde
/// está (`storage-get-info`). Recorre la carpeta fuera del hilo principal.
#[tauri::command]
pub async fn instances_storage_info(app: AppHandle) -> ApiResult<StorageInfo> {
    let root = paths::instances_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let instances_size = if root.is_dir() { folder_size(&root) } else { 0 };
        let disks = Disks::new_with_refreshed_list();
        // El disco de la carpeta es el punto de montaje más largo que la contiene.
        let disk = disks
            .list()
            .iter()
            .filter(|disk| root.starts_with(disk.mount_point()))
            .max_by_key(|disk| disk.mount_point().as_os_str().len());
        StorageInfo {
            instances_size,
            disk_free: disk.map(|d| d.available_space()).unwrap_or(0),
            disk_total: disk.map(|d| d.total_space()).unwrap_or(0),
        }
    })
    .await
    .map_err(|err| ApiError::io(format!("no se pudo calcular el almacenamiento: {err}")))
}

/// SHA-1 del manifiesto de la instancia (su campo `url` de `/instances`), para
/// detectar actualizaciones del modpack. `null` si no se puede obtener.
/// La URL sale de la última lista recibida del backend, nunca de la UI.
#[tauri::command]
pub async fn instances_manifest_hash(backend: State<'_, Backend>, name: String) -> ApiResult<Option<String>> {
    validate_instance_name(&name)?;
    let Some(url) = backend.instance_url(&name) else { return Ok(None) };
    let response = backend.client().get(url).send().await.map_err(|err| ApiError::network(err.to_string()))?;
    if !response.status().is_success() {
        return Ok(None);
    }
    let bytes = response.bytes().await.map_err(|err| ApiError::network(err.to_string()))?;
    // Electron hacía sha1 de `res.text()`: el cuerpo interpretado como UTF-8.
    // Se replica igual para que los hashes ya guardados sigan coincidiendo.
    let text = String::from_utf8_lossy(&bytes);
    let digest = Sha1::digest(text.as_bytes());
    Ok(Some(digest.iter().map(|byte| format!("{byte:02x}")).collect()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    instance: String,
    file_name: String,
    /// Fecha de modificación en milisegundos (como `mtimeMs` de Node).
    mtime: f64,
    /// Ruta completa: la UI la convierte en una URL del protocolo `asset:`,
    /// cuyo alcance (tauri.conf.json) solo cubre `instances/*/screenshots/*`.
    path: String,
}

fn is_screenshot(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
        .unwrap_or(false)
}

/// Capturas de pantalla (`screenshots/`) de todas las instancias.
#[tauri::command]
pub async fn instances_screenshots(app: AppHandle) -> ApiResult<Vec<Screenshot>> {
    let root = instances_root(&app)?;
    let Ok(instances) = std::fs::read_dir(&root) else { return Ok(Vec::new()) };
    let mut shots = Vec::new();
    for instance in instances.flatten() {
        if !instance.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let Ok(instance_name) = instance.file_name().into_string() else { continue };
        let Ok(files) = std::fs::read_dir(instance.path().join("screenshots")) else { continue };
        for file in files.flatten() {
            let path = file.path();
            if !file.file_type().map(|kind| kind.is_file()).unwrap_or(false) || !is_screenshot(&path) {
                continue;
            }
            let Ok(file_name) = file.file_name().into_string() else { continue };
            shots.push(Screenshot {
                instance: instance_name.clone(),
                file_name,
                mtime: modified_ms(&path),
                path: paths::to_ui_string(path),
            });
        }
    }
    Ok(shots)
}

#[cfg(test)]
mod tests {
    use super::validate_instance_name;

    #[test]
    fn acepta_nombres_reales() {
        for name in ["Neoforge 1.21.1", "Velgrave Classic", "vanilla", "Mi-Pack_2"] {
            assert!(validate_instance_name(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn rechaza_rutas_y_caracteres_peligrosos() {
        for name in ["", ".", "..", "../x", "..\\x", "a/b", "a\\b", "C:", "C:\\Windows", "x\0y", "fin.", "fin ", " ini", "a|b", "a*"] {
            assert!(validate_instance_name(name).is_err(), "{name:?}");
        }
    }
}
