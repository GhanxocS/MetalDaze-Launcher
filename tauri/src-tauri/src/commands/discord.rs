//! Discord Rich Presence (docs/api-contract.md, sección 8).
//! Reemplaza a src/assets/js/utils/discordRPC.js: misma aplicación de Discord
//! y misma actividad ("En el launcher").
//!
//! Que Discord no esté abierto no es un error para el launcher: se registra
//! en la consola y se sigue, igual que en la versión Electron.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use discord_rich_presence::activity::{Activity, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use tauri::State;

use crate::error::{ApiError, ApiResult};

const CLIENT_ID: &str = "1501998193662234886";

#[derive(Default, Clone)]
pub struct Discord(Arc<Mutex<Option<DiscordIpcClient>>>);

impl Discord {
    /// Conecta y publica la actividad. No hace nada si ya está conectado.
    pub fn init(&self) {
        let Ok(mut slot) = self.0.lock() else { return };
        if slot.is_some() {
            return;
        }
        let mut client = DiscordIpcClient::new(CLIENT_ID);
        if let Err(err) = client.connect() {
            eprintln!("[RPC] Discord no disponible: {err}");
            return;
        }
        let started = SystemTime::now().duration_since(UNIX_EPOCH).map(|t| t.as_secs() as i64).unwrap_or(0);
        let activity = Activity::new()
            .details("En el launcher")
            .state("MetalDaze Estudio")
            .timestamps(Timestamps::new().start(started))
            .assets(Assets::new().large_image("logo").large_text("MetalDaze Launcher"));
        match client.set_activity(activity) {
            Ok(()) => *slot = Some(client),
            Err(err) => eprintln!("[RPC] No se pudo publicar la actividad: {err}"),
        }
    }

    /// Borra la actividad y cierra la conexión.
    pub fn destroy(&self) {
        let Ok(mut slot) = self.0.lock() else { return };
        if let Some(mut client) = slot.take() {
            let _ = client.clear_activity();
            let _ = client.close();
        }
    }
}

async fn run_blocking(task: impl FnOnce() + Send + 'static) -> ApiResult<()> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|err| ApiError::io(format!("Discord RPC: {err}")))
}

#[tauri::command]
pub async fn discord_init(discord: State<'_, Discord>) -> ApiResult<()> {
    let discord = discord.inner().clone();
    run_blocking(move || discord.init()).await
}

#[tauri::command]
pub async fn discord_destroy(discord: State<'_, Discord>) -> ApiResult<()> {
    let discord = discord.inner().clone();
    run_blocking(move || discord.destroy()).await
}
