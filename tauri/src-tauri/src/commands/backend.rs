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
    /// Última lista de `/instances`: de aquí salen las URLs de manifiesto,
    /// para que la UI no tenga que enviar ninguna.
    instances: Mutex<Vec<Value>>,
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
        Self { client, config: Mutex::new(None), instances: Mutex::new(Vec::new()) }
    }

    /// La última respuesta de `/config`, pidiéndola si aún no se tiene.
    pub async fn config(&self) -> ApiResult<Value> {
        let cached = self.config.lock().ok().and_then(|config| config.clone());
        match cached {
            Some(config) => Ok(config),
            None => fetch_config(self).await,
        }
    }

    /// Un campo de texto de la última respuesta de `/config`.
    pub fn config_text(&self, key: &str) -> Option<String> {
        let config = self.config.lock().ok()?;
        config.as_ref()?.get(key)?.as_str().map(str::to_owned)
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// URL del manifiesto (campo `url`) de una instancia ya recibida del backend.
    pub fn instance_url(&self, name: &str) -> Option<reqwest::Url> {
        let instances = self.instances.lock().ok()?;
        let instance = instances.iter().find(|i| i.get("name").and_then(Value::as_str) == Some(name))?;
        let url = reqwest::Url::parse(instance.get("url")?.as_str()?).ok()?;
        matches!(url.scheme(), "http" | "https").then_some(url)
    }
}

fn network_error(err: reqwest::Error) -> ApiError {
    ApiError::network(err.to_string())
}

/// Mismo texto que `response.statusText` de node-fetch ("Not Found", …).
fn status_text(status: StatusCode) -> String {
    status.canonical_reason().map(str::to_owned).unwrap_or_else(|| status.as_u16().to_string())
}

pub(crate) async fn fetch_config(backend: &Backend) -> ApiResult<Value> {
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
pub(crate) async fn fetch_instances(app: &AppHandle, backend: &Backend, uuid: Option<String>) -> ApiResult<Vec<Value>> {
    let mut headers = HeaderMap::new();
    if let Some(token) = dev_token(app) {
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
    let list: Vec<Value> = match instances {
        Value::Object(map) => map.into_iter().map(|(_, instance)| instance).collect(),
        Value::Array(list) => list,
        _ => Vec::new(),
    };
    if let Ok(mut cached) = backend.instances.lock() {
        *cached = list.clone();
    }
    Ok(list)
}

#[tauri::command]
pub async fn backend_get_instances(app: AppHandle, backend: State<'_, Backend>, uuid: Option<String>) -> ApiResult<Vec<Value>> {
    fetch_instances(&app, &backend, uuid).await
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

/// Convierte un RSS en la lista `{ title, content, author, publish_date }` que
/// espera la UI (antes: `xml-js` en config.js, leyendo `title`,
/// `content:encoded`, `dc:creator` y `pubDate` de cada `<item>`).
pub fn parse_rss(xml: &str) -> ApiResult<Vec<Value>> {
    let doc = roxmltree::Document::parse(xml).map_err(|err| ApiError::new("RSS", format!("RSS no válido: {err}")))?;
    let text_of = |item: roxmltree::Node, tag: &str| -> String {
        item.children()
            .find(|node| node.is_element() && node.tag_name().name() == tag)
            .map(|node| node.children().filter_map(|child| child.text()).collect::<String>())
            .unwrap_or_default()
    };
    Ok(doc
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "item")
        .map(|item| {
            serde_json::json!({
                "title": text_of(item, "title"),
                "content": text_of(item, "encoded"),
                "author": text_of(item, "creator"),
                "publish_date": text_of(item, "pubDate"),
            })
        })
        .collect())
}

/// Noticias: el RSS de `config.rss` si el backend lo define; si no, `/articles`.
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
        let rss_url = config.get("rss").and_then(Value::as_str).unwrap_or_default();
        let rss_url = crate::commands::external::parse_web_url(rss_url)?;
        let response = backend.client.get(rss_url).send().await.map_err(network_error)?;
        if response.status() != StatusCode::OK {
            return Err(ApiError::new(status_text(response.status()), "No se puede acceder al servidor"));
        }
        let xml = response.text().await.map_err(network_error)?;
        return Ok(Value::Array(parse_rss(&xml)?));
    }

    let response = backend.client.get(format!("{BACKEND_URL}/articles")).send().await.map_err(network_error)?;
    if response.status() != StatusCode::OK {
        return Err(ApiError::new(status_text(response.status()), "No se puede acceder al servidor"));
    }
    response.json().await.map_err(network_error)
}


/// `POST /players/register` con la cuenta activa (home.js lo hacía al abrir
/// Inicio). La base es el campo `url` de `/config` si es una dirección https;
/// si no, el backend principal.
#[tauri::command]
pub async fn backend_register_player(backend: State<'_, Backend>, uuid: String, name: String) -> ApiResult<()> {
    let valid_uuid = !uuid.is_empty() && uuid.len() <= 64 && uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let valid_name = !name.is_empty() && name.chars().count() <= 64 && !name.chars().any(char::is_control);
    if !valid_uuid || !valid_name {
        return Err(ApiError::invalid_argument("cuenta no válida"));
    }
    let configured = backend
        .config
        .lock()
        .ok()
        .and_then(|config| config.as_ref().and_then(|c| c.get("url")).and_then(Value::as_str).map(str::to_owned))
        .filter(|url| url.starts_with("https://"));
    // Sin `url` en `/config` se usa el backend de siempre. La versión Electron
    // caía aquí a una dirección antigua de Railway que ya no existe, así que
    // los registros no llegaban a ningún sitio.
    let base = configured.unwrap_or_else(|| BACKEND_URL.to_owned());
    let endpoint = format!("{}/players/register", base.trim_end_matches('/'));
    backend
        .client
        .post(endpoint)
        .json(&serde_json::json!({ "uuid": uuid, "name": name }))
        .send()
        .await
        .map_err(network_error)?;
    Ok(())
}

/// Repositorio de las versiones publicadas (campo `repository` del package.json).
const RELEASES_LATEST_URL: &str = "https://api.github.com/repos/GhanxocS/MetalDaze-Launcher/releases/latest";

/// Última versión publicada en GitHub (`tag_name`, `html_url`, `assets`).
/// La usa Inicio para ofrecer "ACTUALIZAR" (antes: node-fetch desde home.js).
#[tauri::command]
pub async fn updater_latest_release(backend: State<'_, Backend>) -> ApiResult<Value> {
    let response = backend
        .client
        .get(RELEASES_LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(network_error)?;
    if !response.status().is_success() {
        return Err(ApiError::new(status_text(response.status()), "GitHub no devolvió la última versión"));
    }
    response.json().await.map_err(network_error)
}

#[cfg(test)]
mod tests {
    use super::parse_rss;

    #[test]
    fn rss_a_noticias() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <channel>
    <title>Blog</title>
    <item>
      <title>Primera</title>
      <dc:creator><![CDATA[Metal]]></dc:creator>
      <pubDate>Mon, 09 Nov 2026 10:00:00 +0000</pubDate>
      <content:encoded><![CDATA[<p>Hola</p>]]></content:encoded>
    </item>
    <item><title>Segunda</title></item>
  </channel>
</rss>"#;
        let news = parse_rss(xml).unwrap();
        assert_eq!(news.len(), 2);
        assert_eq!(news[0]["title"], "Primera");
        assert_eq!(news[0]["author"], "Metal");
        assert_eq!(news[0]["content"], "<p>Hola</p>");
        assert_eq!(news[0]["publish_date"], "Mon, 09 Nov 2026 10:00:00 +0000");
        assert_eq!(news[1]["title"], "Segunda");
        assert_eq!(news[1]["author"], "");
    }
}