//! Enlaces externos, diálogo de Java y texturas de skins
//! (docs/api-contract.md, sección 8).

use std::net::IpAddr;

use base64::Engine;
use tauri::{State, Url};

use crate::commands::backend::Backend;
use crate::error::{ApiError, ApiResult};

/// Tamaño máximo de una textura de skin (las reales pesan unos pocos KB).
const MAX_TEXTURE_BYTES: usize = 2 * 1024 * 1024;
const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Solo direcciones web: `http://` o `https://` con un host.
pub fn parse_web_url(raw: &str) -> ApiResult<Url> {
    let url = Url::parse(raw).map_err(|_| ApiError::invalid_argument("dirección no válida"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(ApiError::invalid_argument("solo se admiten direcciones http(s)"));
    }
    Ok(url)
}

/// Abre un enlace en el navegador del sistema (`shell.openExternal`).
/// Se rechaza cualquier cosa que no sea http(s): nada de `file:`, rutas
/// locales ni protocolos de otras aplicaciones.
#[tauri::command]
pub async fn shell_open_external(url: String) -> ApiResult<()> {
    let url = parse_web_url(&url)?;
    opener::open_browser(url.as_str()).map_err(|err| ApiError::io(format!("no se pudo abrir el enlace: {err}")))
}

/// Diálogo nativo para elegir el ejecutable de Java. Devuelve la ruta
/// elegida o `null` si se cancela. Reemplaza al `<input type="file">` de
/// Electron, que dependía de `File.path`.
#[tauri::command]
pub async fn dialog_pick_java() -> ApiResult<Option<String>> {
    let mut dialog = rfd::AsyncFileDialog::new().set_title("Seleccionar Java");
    if cfg!(windows) {
        dialog = dialog.add_filter("Java (java.exe, javaw.exe)", &["exe"]);
    }
    Ok(dialog.pick_file().await.map(|file| file.path().to_string_lossy().into_owned()))
}

/// La textura la pide Rust, así que no debe poder usarse para alcanzar
/// servicios del propio equipo o de la red local.
fn is_public_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".localhost") {
        return false;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => !(ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast()),
        Ok(IpAddr::V6(ip)) => !(ip.is_loopback() || ip.is_unspecified() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80),
        Err(_) => true,
    }
}

/// Descarga la textura de una skin y la devuelve como
/// `data:image/png;base64,…` (antes: `node-fetch` + `buffer.toString('base64')`
/// en skin2D.js). Solo acepta PNG reales y de tamaño razonable.
#[tauri::command]
pub async fn skins_fetch_texture(backend: State<'_, Backend>, url: String) -> ApiResult<String> {
    let url = parse_web_url(&url)?;
    if !is_public_host(&url) {
        return Err(ApiError::invalid_argument("dirección de textura no permitida"));
    }
    let response = backend.client().get(url).send().await.map_err(|err| ApiError::network(err.to_string()))?;
    if !response.status().is_success() {
        return Err(ApiError::network(format!("la textura respondió {}", response.status().as_u16())));
    }
    let bytes = response.bytes().await.map_err(|err| ApiError::network(err.to_string()))?;
    if bytes.len() > MAX_TEXTURE_BYTES || !bytes.starts_with(PNG_MAGIC) {
        return Err(ApiError::invalid_argument("la textura no es un PNG válido"));
    }
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::{is_public_host, parse_web_url};

    #[test]
    fn solo_http_y_https() {
        assert!(parse_web_url("https://discord.gg/abc").is_ok());
        assert!(parse_web_url("http://textures.minecraft.net/texture/x").is_ok());
        for raw in ["file:///C:/Windows/win.ini", "C:\\Windows\\system32\\calc.exe", "javascript:alert(1)", "ms-settings:", "", "notaurl"] {
            assert!(parse_web_url(raw).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn texturas_no_alcanzan_la_red_local() {
        let public = |raw: &str| is_public_host(&parse_web_url(raw).unwrap());
        assert!(public("http://textures.minecraft.net/texture/x"));
        for raw in ["http://localhost/x", "http://127.0.0.1:8080/x", "http://192.168.1.1/", "http://10.0.0.5/", "http://169.254.169.254/", "http://[::1]/", "http://app.localhost/"] {
            assert!(!public(raw), "{raw}");
        }
    }
}
