//! Cuentas de Microsoft (docs/api-contract.md, sección 5).
//!
//! Reemplaza a la clase `Microsoft` de minecraft-java-core 4.2.5
//! (build/Authenticator/Microsoft.js y GUI/Electron.js) con los mismos pasos y
//! el mismo objeto de cuenta, para que las cuentas ya guardadas sigan sirviendo:
//!
//! 1. Ventana de `login.live.com` → código de autorización.
//! 2. Código (o refresh_token) → token de Microsoft.
//! 3. Xbox Live → XSTS → Minecraft → compra del juego → perfil → cuenta Xbox.
//!
//! La ventana de inicio de sesión carga una página externa: no tiene ninguna
//! capability, así que no puede invocar comandos del launcher.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager, State, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use uuid::Uuid;

use crate::commands::backend::Backend;
use crate::commands::db::{self, DbLock, Secrets};
use crate::error::{ApiError, ApiResult};

/// Los mismos valores por defecto que minecraft-java-core.
const DEFAULT_CLIENT_ID: &str = "00000000402b5328";
const REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
const LOGIN_WINDOW: &str = "microsoft-login";

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|t| t.as_secs_f64() * 1000.0).unwrap_or(0.0).floor()
}

fn client_id(backend: &Backend) -> String {
    let id = backend.config_text("client_id").unwrap_or_default();
    let valid = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if valid { id } else { DEFAULT_CLIENT_ID.to_owned() }
}

fn authorize_url(client_id: &str) -> Url {
    Url::parse_with_params(
        "https://login.live.com/oauth20_authorize.srf",
        &[
            ("client_id", client_id),
            ("response_type", "code"),
            ("redirect_uri", REDIRECT_URI),
            ("scope", "XboxLive.signin offline_access"),
            ("cobrandid", "8058f65d-ce06-4c30-9559-473c9275a65d"),
            ("prompt", "select_account"),
        ],
    )
    .expect("dirección fija")
}

/// Resultado de una navegación de la ventana de inicio de sesión.
#[derive(Debug, PartialEq)]
enum Redirect {
    /// Todavía no es la página final.
    NotYet,
    /// Página final con código de autorización.
    Code(String),
    /// Página final sin código (el usuario rechazó o hubo un error).
    Cancelled,
}

fn inspect_redirect(url: &Url) -> Redirect {
    if !url.as_str().starts_with(REDIRECT_URI) {
        return Redirect::NotYet;
    }
    match url.query_pairs().find(|(key, _)| key == "code") {
        Some((_, code)) if !code.is_empty() => Redirect::Code(code.into_owned()),
        _ => Redirect::Cancelled,
    }
}

/// Abre la ventana de Microsoft y espera el código. `None` = cancelado.
async fn ask_for_code(app: &AppHandle, client_id: &str) -> ApiResult<Option<String>> {
    if let Some(existing) = app.get_webview_window(LOGIN_WINDOW) {
        let _ = existing.set_focus();
        return Err(ApiError::new("BUSY", "ya hay una ventana de inicio de sesión abierta"));
    }

    let (sender, receiver) = tokio::sync::oneshot::channel::<Option<String>>();
    let sender = Arc::new(Mutex::new(Some(sender)));
    let finish = move |sender: &Arc<Mutex<Option<tokio::sync::oneshot::Sender<Option<String>>>>>, result: Option<String>| {
        if let Some(sender) = sender.lock().ok().and_then(|mut slot| slot.take()) {
            let _ = sender.send(result);
        }
    };

    let on_navigation = {
        let sender = sender.clone();
        let app = app.clone();
        move |url: &Url| match inspect_redirect(url) {
            Redirect::NotYet => true,
            outcome => {
                finish(&sender, match outcome {
                    Redirect::Code(code) => Some(code),
                    _ => None,
                });
                if let Some(window) = app.get_webview_window(LOGIN_WINDOW) {
                    let _ = window.close();
                }
                false
            }
        }
    };

    // Modo privado: no guarda cookies, así que siempre pide elegir cuenta
    // (la versión Electron borraba las cookies de live.com antes de abrir).
    let window = WebviewWindowBuilder::new(app, LOGIN_WINDOW, WebviewUrl::External(authorize_url(client_id)))
        .title("Iniciar sesión con Microsoft")
        .inner_size(1000.0, 650.0)
        .resizable(false)
        .center()
        .incognito(true)
        .on_navigation(on_navigation)
        .build()?;

    let on_close = sender.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
            if let Some(sender) = on_close.lock().ok().and_then(|mut slot| slot.take()) {
                let _ = sender.send(None);
            }
        }
    });

    Ok(receiver.await.unwrap_or(None))
}

/// `{ error, errorType, ...respuesta }`, la forma de error de la librería.
fn error_object(error: Value, kind: &str, response: &Value, refresh_token: Option<&Value>) -> Value {
    let mut out = Map::new();
    out.insert("error".into(), error);
    out.insert("errorType".into(), kind.into());
    if let Value::Object(fields) = response {
        for (key, value) in fields {
            out.insert(key.clone(), value.clone());
        }
    }
    if let Some(token) = refresh_token {
        out.insert("refresh_token".into(), token.clone());
    }
    Value::Object(out)
}

fn network_error_object(err: impl std::fmt::Display) -> Value {
    json!({ "error": err.to_string(), "errorType": "network" })
}

fn has_error(value: &Value) -> bool {
    !matches!(value.get("error"), None | Some(Value::Null) | Some(Value::Bool(false)))
        && value.get("error").and_then(Value::as_str) != Some("")
}

async fn post_json(client: &reqwest::Client, url: &str, body: Value) -> Result<Value, reqwest::Error> {
    client.post(url).header("Accept", "application/json").json(&body).send().await?.json().await
}

async fn get_json(client: &reqwest::Client, url: &str, bearer: &str) -> Result<Value, reqwest::Error> {
    client.get(url).bearer_auth(bearer).send().await?.json().await
}

/// `data:image/png;base64,…` de una textura; vacío tras la coma si no responde bien.
async fn texture_data_url(client: &reqwest::Client, url: &str) -> String {
    let bytes = match client.get(url).send().await {
        Ok(response) if response.status().is_success() => response.bytes().await.ok(),
        _ => None,
    };
    let encoded = bytes.map(|b| base64::engine::general_purpose::STANDARD.encode(&b)).unwrap_or_default();
    format!("data:image/png;base64,{encoded}")
}

/// Perfil de Minecraft con skins y capas en base64 (`getProfile`).
/// Devuelve `{ id, name, skins, capes }` o `{ error }`.
async fn get_profile(client: &reqwest::Client, access_token: &str) -> Value {
    let mut profile = match get_json(client, "https://api.minecraftservices.com/minecraft/profile", access_token).await {
        Ok(profile) => profile,
        Err(err) => return json!({ "error": err.to_string() }),
    };
    if has_error(&profile) {
        return json!({ "error": profile["error"] });
    }
    for list in ["skins", "capes"] {
        if let Some(items) = profile.get_mut(list).and_then(Value::as_array_mut) {
            for item in items {
                let url = item.get("url").and_then(Value::as_str).map(str::to_owned);
                if let (Some(url), Some(fields)) = (url, item.as_object_mut()) {
                    if !url.is_empty() {
                        fields.insert("base64".into(), texture_data_url(client, &url).await.into());
                    }
                }
            }
        }
    }
    json!({
        "id": profile.get("id").cloned().unwrap_or(Value::Null),
        "name": profile.get("name").cloned().unwrap_or(Value::Null),
        "skins": profile.get("skins").filter(|v| v.is_array()).cloned().unwrap_or_else(|| json!([])),
        "capes": profile.get("capes").filter(|v| v.is_array()).cloned().unwrap_or_else(|| json!([])),
    })
}

/// De un token de Microsoft a la cuenta completa (`getAccount`).
async fn get_account(client: &reqwest::Client, oauth2: &Value) -> Result<Value, reqwest::Error> {
    let refresh_token = oauth2.get("refresh_token");
    let ms_token = oauth2.get("access_token").and_then(Value::as_str).unwrap_or_default();

    let xbl = post_json(client, "https://user.auth.xboxlive.com/user/authenticate", json!({
        "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_token}") },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT",
    })).await?;
    if has_error(&xbl) {
        return Ok(error_object(xbl["error"].clone(), "xbl", &xbl, refresh_token));
    }

    let xsts_request = |relying_party: &str| json!({
        "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl["Token"]] },
        "RelyingParty": relying_party,
        "TokenType": "JWT",
    });
    let xsts = post_json(client, "https://xsts.auth.xboxlive.com/xsts/authorize", xsts_request("rp://api.minecraftservices.com/")).await?;
    if has_error(&xsts) {
        return Ok(error_object(xsts["error"].clone(), "xsts", &xsts, refresh_token));
    }

    let user_hash = xbl.pointer("/DisplayClaims/xui/0/uhs").and_then(Value::as_str).unwrap_or_default();
    let xsts_token = xsts.get("Token").and_then(Value::as_str).unwrap_or_default();
    let mc_login = post_json(client, "https://api.minecraftservices.com/authentication/login_with_xbox", json!({
        "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}"),
    })).await?;
    if has_error(&mc_login) {
        return Ok(error_object(mc_login["error"].clone(), "mcLogin", &mc_login, refresh_token));
    }
    if mc_login.get("username").and_then(Value::as_str).unwrap_or_default().is_empty() {
        return Ok(error_object("NO_MINECRAFT_ACCOUNT".into(), "mcLogin", &mc_login, refresh_token));
    }
    let mc_token = mc_login.get("access_token").and_then(Value::as_str).unwrap_or_default();

    let store = get_json(client, "https://api.minecraftservices.com/entitlements/mcstore", mc_token).await?;
    if has_error(&store) {
        return Ok(error_object(store["error"].clone(), "mcStore", &store, refresh_token));
    }
    let owns_game = store.get("items").and_then(Value::as_array).is_some_and(|items| {
        items.iter().any(|item| matches!(item.get("name").and_then(Value::as_str), Some("game_minecraft" | "product_minecraft")))
    });
    if !owns_game {
        return Ok(error_object("NO_MINECRAFT_ENTITLEMENTS".into(), "mcStore", &store, refresh_token));
    }

    let profile = get_profile(client, mc_token).await;
    if profile.get("error").is_some() {
        return Ok(error_object(profile["error"].clone(), "mcProfile", &profile, refresh_token));
    }

    let xbox = post_json(client, "https://xsts.auth.xboxlive.com/xsts/authorize", xsts_request("http://xboxlive.com")).await?;
    if has_error(&xbox) {
        return Ok(error_object(xbox["error"].clone(), "xboxAccount", &xbox, refresh_token));
    }

    let expires_in = mc_login.get("expires_in").and_then(Value::as_f64).unwrap_or(0.0);
    let claim = |name: &str| xbox.pointer(&format!("/DisplayClaims/xui/0/{name}")).cloned().unwrap_or(Value::Null);
    Ok(json!({
        "access_token": mc_token,
        "client_token": Uuid::new_v4().to_string(),
        "uuid": profile["id"],
        "name": profile["name"],
        "refresh_token": refresh_token.cloned().unwrap_or(Value::Null),
        "user_properties": "{}",
        "meta": { "type": "Xbox", "access_token_expires_in": now_ms() + expires_in * 1000.0, "demo": false },
        "xboxAccount": { "xuid": claim("xid"), "gamertag": claim("gtg"), "ageGroup": claim("agg") },
        "profile": { "skins": profile["skins"], "capes": profile["capes"] },
    }))
}

/// Pide un token a Microsoft y arma la cuenta. Los fallos se devuelven como
/// objeto `{ error, errorType }`, igual que la librería.
async fn token_to_account(client: &reqwest::Client, form: &[(&str, &str)]) -> Value {
    let request = async {
        let oauth2: Value = client.post("https://login.live.com/oauth20_token.srf").form(form).send().await?.json().await?;
        if has_error(&oauth2) {
            return Ok(error_object(oauth2["error"].clone(), "oauth2", &oauth2, None));
        }
        get_account(client, &oauth2).await
    };
    let result: Result<Value, reqwest::Error> = request.await;
    result.unwrap_or_else(network_error_object)
}

/// Inicio de sesión con Microsoft. Devuelve la cuenta, o el texto `"cancel"`
/// si se cierra la ventana. A diferencia de Electron, un fallo se rechaza con
/// `{ code, message }` en vez de devolver un objeto de error, que login.js
/// habría guardado como si fuera una cuenta.
#[tauri::command]
pub async fn auth_microsoft_login(app: AppHandle, backend: State<'_, Backend>, secrets: State<'_, Secrets>) -> ApiResult<Value> {
    let client_id = client_id(&backend);
    let Some(code) = ask_for_code(&app, &client_id).await? else {
        return Ok(Value::String("cancel".into()));
    };
    let account = token_to_account(backend.client(), &[
        ("client_id", &client_id),
        ("code", &code),
        ("grant_type", "authorization_code"),
        ("redirect_uri", REDIRECT_URI),
    ])
    .await;
    if has_error(&account) {
        let kind = account.get("errorType").and_then(Value::as_str).unwrap_or("auth");
        let detail = account.get("error").map(|e| e.as_str().map(str::to_owned).unwrap_or_else(|| e.to_string())).unwrap_or_default();
        return Err(ApiError::new("AUTH", format!("No se pudo iniciar sesión ({kind}): {detail}")));
    }
    // La UI recibe la cuenta sin tokens; se le añaden al guardarla (db.rs).
    Ok(secrets.keep(account))
}

/// ¿Sigue valiendo el token de Minecraft? Misma comparación que la librería
/// (`Date.now() < access_token_expires_in - 7200`, ambos en milisegundos).
fn token_still_valid(account: &Value, now: f64) -> bool {
    account.pointer("/meta/access_token_expires_in").and_then(Value::as_f64).is_some_and(|expires| now < expires - 7200.0)
}

/// Refresco de una cuenta guardada (`Microsoft.refresh`): si el token sigue
/// vigente solo se actualiza el perfil; si no, se pide uno nuevo con el
/// refresh_token. Devuelve la cuenta, o `{ error, errorType, … }` como la
/// librería. launcher.js solo borra la cuenta si `errorType` es `oauth2`
/// (Microsoft rechazó la sesión); con `network` u otro la conserva.
#[tauri::command]
pub async fn auth_microsoft_refresh(
    app: AppHandle,
    backend: State<'_, Backend>,
    lock: State<'_, DbLock>,
    secrets: State<'_, Secrets>,
    account: Value,
) -> ApiResult<Value> {
    // La UI solo identifica la cuenta: los tokens se leen de la base de datos.
    let id = account.get("ID").cloned().ok_or_else(|| ApiError::invalid_argument("cuenta no válida"))?;
    let stored = db::read_row(&app, &lock, "accounts", &id)?.ok_or_else(|| ApiError::invalid_argument("la cuenta ya no existe"))?;
    if stored.get("uuid") != account.get("uuid") {
        return Err(ApiError::invalid_argument("la cuenta no coincide con la guardada"));
    }
    let refreshed = refresh_account(&backend, stored).await;
    Ok(if has_error(&refreshed) {
        // Los objetos de error de la librería arrastran el refresh_token.
        let mut error = refreshed;
        db::redact(&mut error);
        error
    } else {
        secrets.keep(refreshed)
    })
}

/// El refresco en sí, con la cuenta completa (tokens incluidos).
async fn refresh_account(backend: &Backend, account: Value) -> Value {
    let client = backend.client();
    if token_still_valid(&account, now_ms()) {
        let token = account.get("access_token").and_then(Value::as_str).unwrap_or_default();
        let profile = get_profile(client, token).await;
        if profile.get("error").is_some() {
            // Con el token aún vigente, un fallo al leer el perfil es un problema
            // del servicio, no de la sesión: se marca para que la UI no borre la cuenta.
            return error_object(profile["error"].clone(), "mcProfile", &profile, None);
        }
        let mut account = account;
        account["profile"] = json!({ "skins": profile["skins"], "capes": profile["capes"] });
        return account;
    }
    let refresh_token = account.get("refresh_token").and_then(Value::as_str).unwrap_or_default().to_owned();
    let client_id = client_id(backend);
    token_to_account(client, &[
        ("grant_type", "refresh_token"),
        ("client_id", &client_id),
        ("refresh_token", &refresh_token),
    ])
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direccion_de_autorizacion() {
        let url = authorize_url("abc-123");
        assert_eq!(url.host_str(), Some("login.live.com"));
        let get = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
        assert_eq!(get("client_id").as_deref(), Some("abc-123"));
        assert_eq!(get("redirect_uri").as_deref(), Some(REDIRECT_URI));
        assert_eq!(get("scope").as_deref(), Some("XboxLive.signin offline_access"));
        assert_eq!(get("prompt").as_deref(), Some("select_account"));
    }

    #[test]
    fn detecta_la_pagina_final() {
        let check = |raw: &str| inspect_redirect(&Url::parse(raw).unwrap());
        assert_eq!(check("https://login.live.com/oauth20_authorize.srf?client_id=x"), Redirect::NotYet);
        assert_eq!(check("https://login.live.com/oauth20_desktop.srf?code=M.C123_ABC&lc=1033"), Redirect::Code("M.C123_ABC".into()));
        assert_eq!(check("https://login.live.com/oauth20_desktop.srf?error=access_denied"), Redirect::Cancelled);
        // Otro sitio que imita la ruta no cuenta como página final.
        assert_eq!(check("https://evil.example/oauth20_desktop.srf?code=x"), Redirect::NotYet);
    }

    #[test]
    fn vigencia_del_token() {
        let account = json!({ "meta": { "access_token_expires_in": 1_000_000.0 } });
        assert!(token_still_valid(&account, 900_000.0));
        assert!(!token_still_valid(&account, 999_000.0));
        assert!(!token_still_valid(&json!({ "meta": {} }), 0.0));
    }

    #[test]
    fn objeto_de_error_como_el_de_la_libreria() {
        let response = json!({ "error": "invalid_grant", "error_description": "caducado" });
        let out = error_object(response["error"].clone(), "oauth2", &response, None);
        assert_eq!(out["error"], "invalid_grant");
        assert_eq!(out["errorType"], "oauth2");
        assert_eq!(out["error_description"], "caducado");
        assert!(has_error(&out));
        assert!(!has_error(&json!({ "name": "x" })));
    }
}
