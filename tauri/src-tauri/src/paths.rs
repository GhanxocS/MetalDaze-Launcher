//! Rutas del launcher. Replican las de la versión Electron (src/app.js):
//!
//! - Desarrollo (`NODE_ENV=dev` en Electron, build de depuración acá): los
//!   datos van a `./data/Launcher` y `./data`, dentro del proyecto, para no
//!   tocar la instalación real del jugador.
//! - Producción: `userData` = `%APPDATA%\MetalDaze-Launcher` y
//!   `appData` = `%APPDATA%`.
//! - La raíz de instancias es siempre `~\AppData\Roaming\.MetalDaze`
//!   (`storage-get-instances-path`), también en desarrollo.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::{ApiError, ApiResult};

/// Nombre de la carpeta `userData` de Electron: el campo `name` del
/// package.json (`productname` está mal escrito allí y Electron lo ignora).
/// PENDIENTE Fase 2: confirmarlo contra una instalación real antes de leer o
/// escribir datos de producción.
#[cfg_attr(debug_assertions, allow(dead_code))]
const ELECTRON_USER_DATA_DIR: &str = "MetalDaze-Launcher";

fn path_error(err: tauri::Error) -> ApiError {
    ApiError::io(format!("no se pudo resolver una ruta del sistema: {err}"))
}

/// Carpeta de datos de desarrollo. Se puede cambiar con la variable de
/// entorno `MD_DATA_DIR` (por ejemplo, para probar con una copia de datos
/// reales fuera del proyecto).
#[cfg(debug_assertions)]
fn dev_data_root() -> PathBuf {
    match std::env::var_os("MD_DATA_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        // <repositorio>/tauri/data (ignorada por git)
        _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().map(|tauri_dir| tauri_dir.join("data")).unwrap_or_else(|| PathBuf::from("data")),
    }
}

/// Equivale a `app.getPath('appData')`.
pub fn app_data_dir(app: &AppHandle) -> ApiResult<PathBuf> {
    #[cfg(debug_assertions)]
    {
        let _ = app;
        let dir = dev_data_root();
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
    #[cfg(not(debug_assertions))]
    {
        app.path().data_dir().map_err(path_error)
    }
}

/// Equivale a `app.getPath('userData')`.
pub fn user_data_dir(app: &AppHandle) -> ApiResult<PathBuf> {
    #[cfg(debug_assertions)]
    {
        let dir = app_data_dir(app)?.join("Launcher");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
    #[cfg(not(debug_assertions))]
    {
        Ok(app_data_dir(app)?.join(ELECTRON_USER_DATA_DIR))
    }
}

/// Carpeta donde vive el juego: `<appData>/.<dataDirectory>` (en macOS sin el
/// punto), como armaba home.js para minecraft-java-core. `data_directory` es
/// el campo `dataDirectory` de `/config` y solo se acepta un nombre simple.
pub fn game_root(app: &AppHandle, data_directory: &str) -> ApiResult<PathBuf> {
    let valid = !data_directory.is_empty()
        && data_directory.len() <= 64
        && data_directory.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !valid {
        return Err(ApiError::invalid_argument("dataDirectory no válido en la configuración del backend"));
    }
    let folder = if cfg!(target_os = "macos") { data_directory.to_owned() } else { format!(".{data_directory}") };
    Ok(app_data_dir(app)?.join(folder))
}

/// Raíz de instancias del juego: `~\AppData\Roaming\.MetalDaze`.
pub fn instances_dir(app: &AppHandle) -> ApiResult<PathBuf> {
    let home = app.path().home_dir().map_err(path_error)?;
    Ok(home.join("AppData").join("Roaming").join(".MetalDaze"))
}

/// Las rutas viajan a la UI como texto.
pub fn to_ui_string(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

/// `userData` y `appData` como los entrega Electron: en desarrollo app.js
/// los pasa con barras `/` (`path.resolve(...).replace(/\\/g, '/')`); en
/// producción son rutas nativas de `app.getPath`.
pub fn data_path_to_ui_string(path: PathBuf) -> String {
    let text = to_ui_string(path);
    if cfg!(debug_assertions) {
        text.replace('\\', "/")
    } else {
        text
    }
}
