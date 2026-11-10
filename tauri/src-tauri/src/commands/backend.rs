//! Cliente HTTP del backend (docs/api-contract.md, sección 4).
//! Reemplaza a node-fetch en src/assets/js/utils/config.js. La UI no elige la
//! URL ni ve el dev-token: ambos se resuelven acá.

use std::sync::Mutex;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::StatusCode;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::error::{ApiError, ApiResult};
use crate::paths;

/// Campo `url` del package.json de la versión Electron. No cambia en la migración.
const BACKEND_URL: &str = "https://metaldaze-backend.onrender.com";

pub struct Backend {
    client: reqwest::Client,
    /// Última respuesta de `/config` (la UI la pide al arrancar).
    config: Mutex<Option<Value>>,
}

impl Backend {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent(concat!("MetalDaze-Launcher/", env!("CARGO_PKG_VERSION")))
            // node-fetch no tenía límite; se pone uno amplio porque el backend
            // puede tardar en despertar, pero sin dejar la UI esperando para siempre.
            .timeout(Duration::from_secs(90))
            .build()
            .expect("no se pudo crear el cliente HTTP");
        Self { client, config: Mutex::new(None) }
    }
}

fn network_error(err: reqwest::Error) -> ApiError {
    ApiError::network(err.to_string())
}

/// Mismo texto que `response.statusText` de node-fetch ("Not Found", …).
fn status_text(status: StatusCode) -> String {
    status.canonical_reason().map(str::to_owned).unwrap_or_else(|| status.as_u16().to_string())
}

async fn fetch_config(backend: &Backend) -> ApiResult<Value> {
    let response = backend.client.get(format!("{BACKEND_URL}/config")).send().await.map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Err(ApiError::new(status_text(response.status()), "server not accessible"));
    }
    let config: Value = response.json().await.map_err(network_error)?;
    if let Ok(mut cached) = backend.config.lock() {
        *cached = Some(config.clone());
    }
    Ok(config)
}

#[tauri::command]
pub async fn backend_get_config(backend: State<'_, Backend>) -> ApiResult<Value> {
    fetch_config(&backend).await
}

/// Token opcional de desarrollador: si existe `<userData>/dev-token.txt` se
/// manda como `x-dev-token` al pedir `/instances`, para que el backend incluya
/// las instancias con whitelist. Nunca se entrega a la UI ni se registra.
fn dev_token(app: &AppHandle) -> Option<String> {
    let path = paths::user_data_dir(app).ok()?.join("dev-token.txt");
    let token = std::fs::read_to_string(path).ok()?;
    let token = token.trim();
    (!token.is_empty()).then(|| token.to_owned())
}

/// `uuid`: cuenta activa. Se manda como `x-account-uuid` para que el backend
/// incluya las instancias privadas en las que ese jugador está habilitado.
/// La respuesta es un objeto `{ nombre: instancia }`; se devuelve la lista de
/// instancias en el mismo orden.
#[tauri::command]
pub async fn backend_get_instances(app: AppHandle, backend: State<'_, Backend>, uuid: Option<String>) -> ApiResult<Vec<Value>> {
    let mut headers = HeaderMap::new();
    if let Some(token) = dev_token(&app) {
        let value = HeaderValue::from_str(&token)
            .map_err(|_| ApiError::invalid_argument("dev-token.txt contiene caracteres no válidos"))?;
        headers.insert("x-dev-token", value);
    }
    if let Some(uuid) = uuid.filter(|u| !u.is_empty()) {
        let valid = uuid.len() <= 64 && uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if !valid {
            return Err(ApiError::invalid_argument("uuid de cuenta no válido"));
        }
        let value = HeaderValue::from_str(&uuid).map_err(|_| ApiError::invalid_argument("uuid de cuenta no válido"))?;
        headers.insert("x-account-uuid", value);
    }

    let response = backend
        .client
        .get(format!("{BACKEND_URL}/instances"))
        .headers(headers)
        .send()
        .await
        .map_err(network_error)?;
    let instances: Value = response.json().await.map_err(network_error)?;
    Ok(match instances {
        Value::Object(map) => map.into_iter().map(|(_, instance)| instance).collect(),
        Value::Array(list) => list,
        _ => Vec::new(),
    })
}

/// Catálogo de etiquetas. Es opcional: si el backend no responde 200 se
/// devuelve una lista vacía, como hacía la versión Electron.
#[tauri::command]
pub async fn backend_get_tags(backend: State<'_, Backend>) -> ApiResult<Value> {
    let response = backend.client.get(format!("{BACKEND_URL}/tags")).send().await.map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Ok(Value::Array(Vec::new()));
    }
    response.json().await.map_err(network_error)
}

/// Noticias: `/articles`. Si `/config` define un `rss`, la versión Electron
/// leía ese RSS; eso todavía no está portado y se responde NOT_IMPLEMENTED.
#[tauri::command]
pub async fn backend_get_news(backend: State<'_, Backend>) -> ApiResult<Value> {
    let cached = backend.config.lock().ok().and_then(|config| config.clone());
    let config = match cached {
        Some(config) => config,
        None => fetch_config(&backend).await?,
    };
    let uses_rss = match config.get("rss") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(url)) => !url.is_empty(),
        Some(_) => true,
    };
    if uses_rss {
        return Err(ApiError::not_implemented("backend_get_news (RSS)", "Fase 2"));
    }

    let response = backend.client.get(format!("{BACKEND_URL}/articles")).send().await.map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Err(ApiError::new(status_text(response.status()), "No se puede acceder al servidor"));
    }
    response.json().await.map_err(network_error)
}
