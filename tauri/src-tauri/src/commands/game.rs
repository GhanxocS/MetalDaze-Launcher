//! Lanzamiento del juego (docs/api-contract.md, sección 6).
//!
//! Reemplaza a `Launch` de minecraft-java-core y al parche de
//! `child_process.spawn` de home.js. La UI solo envía el nombre de la instancia
//! y dos banderas; todo lo demás (rutas, cuenta, memoria, Java, argumentos) se
//! arma acá a partir de `/instances`, `/config` y la base de datos local.
//!
//! Pasos de un lanzamiento:
//! 1. Sincronizar los archivos del modpack (`modpack.rs`).
//! 2. Instalar o comprobar el juego, Java y el cargador con `portablemc`.
//! 3. Lanzar Java. El proceso es propiedad de este módulo, así que "Forzar
//!    cierre" lo mata directamente, sin buscarlo.
//!
//! Eventos hacia la UI (`game://<nombre>`): `check` y `progress`
//! (`{ progress, size }`), `speed`, `estimated`, `extract`, `patch`, `data`,
//! `close`, `cancelled` y `error`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portablemc::{base, fabric, forge, moj};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::commands::backend::{self, Backend};
use crate::commands::db::{self, DbLock};
use crate::commands::instances::validate_instance_name;
use crate::error::{ApiError, ApiResult};
use crate::modpack::{self, ManifestFile};
use crate::{paths, windows};

// ── Estado ───────────────────────────────────────────────────────────────

#[derive(Default)]
struct Slot {
    /// Hay un lanzamiento en curso (descargando, instalando o jugando).
    busy: bool,
    child: Option<Child>,
    /// El jugador eligió "cerrar todo": al salir el launcher se cierra el juego.
    kill_on_exit: bool,
}

#[derive(Clone)]
pub struct GameState {
    slot: Arc<Mutex<Slot>>,
    /// Cliente para descargas grandes: sin límite de tiempo total, solo de
    /// conexión y de inactividad.
    downloads: reqwest::Client,
    /// El jugador pidió cancelar antes de que el juego arrancara.
    cancel: Arc<AtomicBool>,
}

/// Marca interna de un lanzamiento cancelado (no es un error que mostrar).
const CANCELLED: &str = "__cancelado__";

impl GameState {
    pub fn new() -> Self {
        let downloads = reqwest::Client::builder()
            .user_agent(concat!("MetalDaze-Launcher/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()
            .expect("no se pudo crear el cliente de descargas");
        Self { slot: Arc::default(), downloads, cancel: Arc::default() }
    }

    /// Con el juego en marcha: lo mata junto a sus procesos hijos. Antes de
    /// eso (descargando o instalando): pide cancelar el lanzamiento, que se
    /// detiene en cuanto el paso en curso lo permite.
    pub fn kill(&self) {
        let Ok(mut slot) = self.slot.lock() else { return };
        let busy = slot.busy;
        match slot.child.as_mut() {
            Some(child) => kill_tree(child),
            None if busy => self.cancel.store(true, Ordering::Relaxed),
            None => {}
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn stop_if_cancelled(&self) -> Result<(), String> {
        if self.cancelled() { Err(CANCELLED.to_owned()) } else { Ok(()) }
    }

    /// Al cerrar el launcher: solo se cierra el juego si así está configurado.
    pub fn on_app_exit(&self) {
        let kill = self.slot.lock().map(|slot| slot.kill_on_exit && slot.child.is_some()).unwrap_or(false);
        if kill {
            self.kill();
        }
    }
}

/// `taskkill /T /F` cierra el árbol completo (Forge y NeoForge pueden abrir
/// procesos hijos); en otros sistemas basta con matar el proceso.
fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let done = Command::new("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if done.map(|status| status.success()).unwrap_or(false) {
            return;
        }
    }
    let _ = child.kill();
}

// ── Plan de lanzamiento ──────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum LoaderSpec {
    Vanilla { minecraft: String },
    /// Forge o NeoForge. `version`: nombre exacto, o `None` + `stable` para
    /// "recommended" (estable) y "latest" (la más nueva).
    Forge { neoforge: bool, minecraft: String, version: Option<String>, stable: bool },
    Fabric { kind: FabricKind, minecraft: String, version: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FabricKind {
    Fabric,
    Quilt,
    LegacyFabric,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Auth {
    pub name: String,
    pub uuid: Uuid,
    /// `(token de acceso, tipo de usuario, xuid)` si la cuenta es en línea.
    pub online: Option<(String, String, String)>,
}

#[derive(Debug, Clone)]
pub struct LaunchPlan {
    pub instance: String,
    pub root: PathBuf,
    pub instance_dir: PathBuf,
    pub loader: LoaderSpec,
    pub java_path: Option<PathBuf>,
    pub memory_mb: (u64, u64),
    pub resolution: Option<(u16, u16)>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub auth: Auth,
    pub manifest_url: Option<reqwest::Url>,
    pub ignored: Vec<String>,
    /// Borrar lo que sobra en la carpeta de la instancia y comprobar a fondo
    /// los archivos del juego.
    pub verify: bool,
    pub download_concurrency: usize,
    pub verify_only: bool,
    pub kill_on_exit: bool,
}

fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str).filter(|text| !text.is_empty())
}

/// Un número que la UI pudo guardar como número o como texto.
fn number(value: &Value, pointer: &str) -> Option<f64> {
    match value.pointer(pointer)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn string_list(value: &Value, pointer: &str) -> Vec<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

fn invalid(message: impl Into<String>) -> ApiError {
    ApiError::invalid_argument(message)
}

/// Qué cargador instalar, a partir del campo `loader` de la instancia.
pub fn loader_spec(instance: &Value) -> ApiResult<LoaderSpec> {
    let minecraft = text(instance, "/loader/minecraft_version").ok_or_else(|| invalid("la instancia no indica versión de Minecraft"))?.to_owned();
    let kind = text(instance, "/loader/loader_type").unwrap_or("none").to_ascii_lowercase();
    let build = text(instance, "/loader/loader_version").unwrap_or("latest");
    let exact = (!matches!(build, "latest" | "recommended")).then(|| build.to_owned());
    Ok(match kind.as_str() {
        "none" => LoaderSpec::Vanilla { minecraft },
        "forge" => {
            // Forge identifica sus builds como "<versión de MC>-<versión de Forge>".
            // Si en el panel se cargó solo la versión de Forge, se antepone el
            // prefijo (lo mismo que hacía normalizeLoaderBuild en home.js).
            let prefix = format!("{minecraft}-");
            let version = exact.map(|v| if v.starts_with(&prefix) { v } else { format!("{prefix}{v}") });
            LoaderSpec::Forge { neoforge: false, minecraft, version, stable: build == "recommended" }
        }
        "neoforge" => LoaderSpec::Forge { neoforge: true, minecraft, version: exact, stable: build == "recommended" },
        "fabric" => LoaderSpec::Fabric { kind: FabricKind::Fabric, minecraft, version: exact },
        "quilt" => LoaderSpec::Fabric { kind: FabricKind::Quilt, minecraft, version: exact },
        "legacyfabric" => LoaderSpec::Fabric { kind: FabricKind::LegacyFabric, minecraft, version: exact },
        other => return Err(invalid(format!("cargador no soportado: {other}"))),
    })
}

/// La cuenta con la que se lanza, a partir de la fila guardada en `accounts`.
pub fn auth_from_account(account: &Value) -> ApiResult<Auth> {
    let name = text(account, "/name").ok_or_else(|| invalid("la cuenta no tiene nombre"))?.to_owned();
    let uuid = text(account, "/uuid").and_then(|raw| Uuid::parse_str(raw).ok()).ok_or_else(|| invalid("la cuenta no tiene un uuid válido"))?;
    let kind = text(account, "/meta/type").unwrap_or_default();
    let offline = account.pointer("/meta/online") == Some(&Value::Bool(false));
    let online = if offline {
        None
    } else {
        let token = text(account, "/access_token").ok_or_else(|| invalid("la cuenta no tiene token de acceso"))?.to_owned();
        let user_type = if kind == "Xbox" { "msa" } else { "mojang" }.to_owned();
        Some((token, user_type, text(account, "/xboxAccount/xuid").unwrap_or_default().to_owned()))
    };
    Ok(Auth { name, uuid, online })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub instance: String,
    #[serde(default)]
    pub skip_verify: bool,
    #[serde(default)]
    pub verify_only: bool,
}

/// Arma el plan completo. No toca disco ni red: todo viene en los argumentos.
pub fn build_plan(request: &LaunchRequest, root: PathBuf, instance: &Value, config_client: &Value, account: &Value) -> ApiResult<LaunchPlan> {
    validate_instance_name(&request.instance)?;
    let manifest_url = match text(instance, "/url") {
        Some(raw) => Some(
            reqwest::Url::parse(raw)
                .ok()
                .filter(|url| matches!(url.scheme(), "http" | "https"))
                .ok_or_else(|| invalid("la dirección del manifiesto de la instancia no es válida"))?,
        ),
        None => None,
    };
    // Memoria en GB en la configuración; a Java se le pasa en MB.
    let memory = |pointer: &str, default: f64| (number(config_client, pointer).filter(|gb| *gb > 0.0).unwrap_or(default) * 1024.0).round() as u64;
    let (min, max) = (memory("/java_config/java_memory/min", 2.0), memory("/java_config/java_memory/max", 4.0));
    let dimension = |pointer: &str| number(config_client, pointer).filter(|v| (1.0..=u16::MAX as f64).contains(v)).map(|v| v as u16);
    let resolution = dimension("/game_config/screen_size/width").zip(dimension("/game_config/screen_size/height"));
    // verify: "Verificar archivos" lo fuerza; "Lanzamiento rápido" lo apaga.
    let instance_verify = instance.get("verify").and_then(Value::as_bool).unwrap_or(false);
    let verify = if request.verify_only { true } else if request.skip_verify { false } else { instance_verify };
    let concurrency = number(config_client, "/launcher_config/download_multi").unwrap_or(5.0).clamp(1.0, 30.0) as usize;

    // La ruta de Java la elige el jugador en Ajustes y queda en la base de
    // datos, que la UI puede escribir: solo se acepta un ejecutable de Java.
    let java_path = text(config_client, "/java_config/java_path").map(PathBuf::from);
    if let Some(path) = &java_path {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !matches!(name.as_str(), "java" | "java.exe" | "javaw" | "javaw.exe") || !path.is_absolute() {
            return Err(invalid("la ruta de Java configurada no apunta a java ni a javaw"));
        }
    }

    Ok(LaunchPlan {
        instance: request.instance.clone(),
        instance_dir: root.join("instances").join(&request.instance),
        root,
        loader: loader_spec(instance)?,
        java_path,
        memory_mb: (min.min(max), max),
        resolution,
        jvm_args: string_list(instance, "/jvm_args"),
        game_args: string_list(instance, "/game_args"),
        auth: auth_from_account(account)?,
        manifest_url,
        ignored: modpack::normalize_ignored(&string_list(instance, "/ignored")),
        verify,
        download_concurrency: concurrency,
        verify_only: request.verify_only,
        kill_on_exit: text(config_client, "/launcher_config/closeLauncher") == Some("close-all"),
    })
}

/// Sustituye el valor que sigue a una opción (`--accessToken <valor>`).
fn set_option(args: &mut [String], flag: &str, value: &str) {
    if let Some(index) = args.iter().position(|arg| arg == flag) {
        if let Some(slot) = args.get_mut(index + 1) {
            *slot = value.to_owned();
        }
    }
}

/// Ajusta la línea de comandos que entrega portablemc: memoria, argumentos de
/// la instancia y los datos de una cuenta en línea (portablemc solo sabe
/// rellenarlos con su propio tipo de cuenta, así que se ponen aquí).
pub fn finish_arguments(game: &mut base::Game, plan: &LaunchPlan) {
    let mut jvm = vec![format!("-Xms{}M", plan.memory_mb.0), format!("-Xmx{}M", plan.memory_mb.1)];
    jvm.extend(plan.jvm_args.iter().cloned());
    game.jvm_args.splice(0..0, jvm);
    // Sin la configuración de registro de Mojang el juego escribe texto
    // normal; con ella emite cada línea como un bloque XML pensado para el
    // launcher oficial, que aquí solo ensucia la consola.
    game.jvm_args.retain(|arg| !arg.starts_with("-Dlog4j.configurationFile="));
    if let Some((token, user_type, xuid)) = &plan.auth.online {
        set_option(&mut game.game_args, "--accessToken", token);
        set_option(&mut game.game_args, "--userType", user_type);
        set_option(&mut game.game_args, "--xuid", xuid);
        // Versiones antiguas del juego (anteriores a 1.6) usan un único "--session".
        let session = format!("token:{token}:{}", plan.auth.uuid.as_simple());
        set_option(&mut game.game_args, "--session", &session);
    }
    game.game_args.extend(plan.game_args.iter().cloned());
}

// ── Avisos a la UI ───────────────────────────────────────────────────────

#[derive(Clone)]
struct Reporter {
    app: AppHandle,
    last_progress: Instant,
    cancel: Arc<AtomicBool>,
}

impl Reporter {
    fn new(app: &AppHandle, cancel: Arc<AtomicBool>) -> Self {
        Self { app: app.clone(), last_progress: Instant::now() - Duration::from_secs(1), cancel }
    }

    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit_to(windows::MAIN, &format!("game://{event}"), payload);
    }

    /// `progress` y `check` se limitan a unos diez por segundo, salvo el último.
    fn amount(&mut self, event: &str, done: u64, total: u64) {
        // Sin total no hay porcentaje que mostrar (la UI calcularía 0/0).
        if total == 0 {
            return;
        }
        if done >= total || self.last_progress.elapsed() >= Duration::from_millis(100) {
            self.last_progress = Instant::now();
            self.emit(event, json!({ "progress": done, "size": total }));
        }
    }

    fn base_event(&mut self, event: base::Event) {
        match event {
            // portablemc pregunta antes de empezar a descargar: es el punto en
            // que se le puede decir que no siga.
            base::Event::DownloadResources { cancel } => {
                if self.cancel.load(Ordering::Relaxed) {
                    *cancel = true;
                }
            }
            base::Event::DownloadProgress { size, total_size, .. } => self.amount("progress", size as u64, total_size as u64),
            base::Event::ExtractedBinaries { dir } => self.emit("extract", json!(dir.display().to_string())),
            // portablemc comprueba librerías y recursos sin informar del avance
            // archivo a archivo: se avisa al empezar y al terminar, para que la
            // UI muestre "Verificando" en vez de quedarse en el texto anterior.
            base::Event::LoadLibraries | base::Event::LoadAssets { .. } => self.emit("check", json!({ "progress": 0, "size": 1 })),
            base::Event::VerifiedAssets { .. } => self.emit("check", json!({ "progress": 1, "size": 1 })),
            _ => {}
        }
    }

    fn mojang_event(&mut self, event: moj::Event) {
        if let moj::Event::Base(base) = event {
            self.base_event(base);
        }
    }
}

impl moj::Handler for Reporter {
    fn on_event(&mut self, event: moj::Event) {
        self.mojang_event(event);
    }
}

impl forge::Handler for Reporter {
    fn on_event(&mut self, event: forge::Event) {
        match event {
            forge::Event::Mojang(event) => self.mojang_event(event),
            forge::Event::RunInstallerProcessor { name, task } => self.emit("patch", json!(format!("{name:?} {}", task.unwrap_or_default()))),
            forge::Event::Installing { .. } | forge::Event::FetchInstaller { .. } => self.emit("patch", json!("Instalando el cargador")),
            _ => {}
        }
    }
}

impl fabric::Handler for Reporter {
    fn on_event(&mut self, event: fabric::Event) {
        if let fabric::Event::Mojang(event) = event {
            self.mojang_event(event);
        }
    }
}

// ── Pasos ────────────────────────────────────────────────────────────────

/// Descarga un archivo a un temporal y lo renombra al terminar.
async fn download_file(client: &reqwest::Client, file: &ManifestFile, destination: &Path, downloaded: &AtomicU64, cancel: &AtomicBool) -> Result<(), String> {
    if let Some(dir) = destination.parent() {
        std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    }
    let mut temp_name = destination.file_name().unwrap_or_default().to_os_string();
    temp_name.push(".descarga");
    let temp = destination.with_file_name(temp_name);

    let attempt = async {
        let mut response = client.get(file.url.clone()).send().await.map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            return Err(format!("el servidor respondió {}", response.status().as_u16()));
        }
        let mut out = std::fs::File::create(&temp).map_err(|err| err.to_string())?;
        let mut written = 0u64;
        while let Some(chunk) = response.chunk().await.map_err(|err| err.to_string())? {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.to_owned());
            }
            out.write_all(&chunk).map_err(|err| err.to_string())?;
            written += chunk.len() as u64;
            downloaded.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        }
        out.flush().map_err(|err| err.to_string())?;
        drop(out);
        std::fs::rename(&temp, destination).map_err(|err| err.to_string())?;
        Ok(written)
    };
    match attempt.await {
        Ok(_) => Ok(()),
        Err(err) => {
            let _ = std::fs::remove_file(&temp);
            Err(if err == CANCELLED { err } else { format!("{}: {err}", file.path) })
        }
    }
}

/// Descarga los archivos que faltan, varios a la vez, avisando del avance,
/// la velocidad y el tiempo restante.
async fn download_missing(client: reqwest::Client, instance_dir: PathBuf, files: Vec<ManifestFile>, concurrency: usize, mut reporter: Reporter) -> Result<(), String> {
    let cancel = reporter.cancel.clone();
    let total: u64 = files.iter().map(|file| file.size).sum();
    let downloaded = Arc::new(AtomicU64::new(0));
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency.max(1)));
    let mut tasks = tokio::task::JoinSet::new();
    for file in files {
        let (client, downloaded, semaphore, cancel) = (client.clone(), downloaded.clone(), semaphore.clone(), cancel.clone());
        let destination = instance_dir.join(&file.path);
        tasks.spawn(async move {
            let _permit = semaphore.acquire_owned().await.map_err(|err| err.to_string())?;
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.to_owned());
            }
            // Un reintento: los cortes puntuales de red son habituales en descargas largas.
            match download_file(&client, &file, &destination, &downloaded, &cancel).await {
                Err(err) if err != CANCELLED && !cancel.load(Ordering::Relaxed) => download_file(&client, &file, &destination, &downloaded, &cancel).await,
                other => other,
            }
        });
    }

    let started = Instant::now();
    let mut failure = None;
    loop {
        let finished = tokio::time::timeout(Duration::from_millis(250), tasks.join_next()).await;
        let done = downloaded.load(Ordering::Relaxed);
        reporter.amount("progress", done.min(total.max(done)), total.max(done));
        let seconds = started.elapsed().as_secs_f64();
        if seconds > 0.5 {
            let speed = done as f64 / seconds;
            reporter.emit("speed", json!(speed));
            if speed > 0.0 && total > done {
                reporter.emit("estimated", json!((total - done) as f64 / speed));
            }
        }
        match finished {
            Ok(None) => break,
            Ok(Some(Ok(Ok(())))) | Err(_) => {}
            Ok(Some(Ok(Err(err)))) => {
                failure.get_or_insert(err);
            }
            Ok(Some(Err(err))) => {
                failure.get_or_insert(err.to_string());
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(CANCELLED.to_owned());
    }
    match failure {
        Some(err) => Err(format!("No se pudo descargar un archivo del modpack ({err})")),
        None => Ok(()),
    }
}

/// Paso 1: deja la carpeta de la instancia igual que el manifiesto.
fn sync_modpack(plan: &LaunchPlan, state: &GameState, reporter: &mut Reporter) -> Result<(), String> {
    let client = &state.downloads;
    std::fs::create_dir_all(&plan.instance_dir).map_err(|err| format!("No se pudo crear la carpeta de la instancia: {err}"))?;
    let Some(url) = plan.manifest_url.clone() else { return Ok(()) };

    let manifest: Value = tauri::async_runtime::block_on(async {
        let response = client.get(url).send().await.map_err(|err| err.to_string())?;
        if !response.status().is_success() {
            return Err(format!("el servidor respondió {}", response.status().as_u16()));
        }
        response.json().await.map_err(|err| err.to_string())
    })
    .map_err(|err| format!("No se pudo leer el manifiesto del modpack ({err})"))?;
    let files = modpack::parse_manifest(&manifest).map_err(|err| err.to_string())?;
    state.stop_if_cancelled()?;

    let missing: Vec<ManifestFile> = {
        let mut check = reporter.clone();
        modpack::files_to_download(&plan.instance_dir, &files, &plan.ignored, |done, total| {
            check.amount("check", done as u64, total as u64);
            !state.cancelled()
        })
            .into_iter()
            .cloned()
            .collect()
    };
    state.stop_if_cancelled()?;
    if !missing.is_empty() {
        tauri::async_runtime::block_on(download_missing(client.clone(), plan.instance_dir.clone(), missing, plan.download_concurrency, reporter.clone()))?;
    }
    state.stop_if_cancelled()?;
    if plan.verify {
        modpack::cleanup(&plan.instance_dir, &files, &plan.ignored);
    }
    Ok(())
}

fn configure(mojang: &mut moj::Installer, plan: &LaunchPlan) {
    mojang.set_auth_offline(plan.auth.uuid, plan.auth.name.clone());
    if let Some((width, height)) = plan.resolution {
        mojang.set_resolution(width, height);
    }
    let base = mojang.base_mut();
    base.set_main_dir(&plan.root);
    base.set_mc_dir(&plan.instance_dir);
    base.set_launcher_name("MetalDaze Launcher");
    base.set_launcher_version(env!("CARGO_PKG_VERSION"));
    base.set_jvm_policy(match &plan.java_path {
        Some(path) => base::JvmPolicy::Static(path.clone()),
        None => base::JvmPolicy::MojangThenSystem,
    });
    base.set_strict_assets_check(plan.verify);
    base.set_strict_libraries_check(plan.verify);
    base.set_strict_jvm_check(plan.verify);
}

/// Paso 2: juego, Java y cargador. Devuelve la línea de comandos lista.
fn install<H>(plan: &LaunchPlan, reporter: H) -> Result<base::Game, String>
where
    H: moj::Handler + forge::Handler + fabric::Handler,
{
    let game = match &plan.loader {
        LoaderSpec::Vanilla { minecraft } => {
            let mut installer = moj::Installer::new(minecraft.as_str());
            configure(&mut installer, plan);
            installer.install(reporter).map_err(|err| err.to_string())
        }
        LoaderSpec::Forge { neoforge, minecraft, version, stable } => {
            let loader = if *neoforge { forge::Loader::NeoForge } else { forge::Loader::Forge };
            let version = match version {
                Some(name) => forge::Version::Name(name.clone()),
                None if *stable => forge::Version::Stable(minecraft.clone()),
                None => forge::Version::Unstable(minecraft.clone()),
            };
            let mut installer = forge::Installer::new(loader, version);
            configure(installer.mojang_mut(), plan);
            installer.install(reporter).map_err(|err| err.to_string())
        }
        LoaderSpec::Fabric { kind, minecraft, version } => {
            let loader = match kind {
                FabricKind::Fabric => fabric::Loader::Fabric,
                FabricKind::Quilt => fabric::Loader::Quilt,
                FabricKind::LegacyFabric => fabric::Loader::LegacyFabric,
            };
            let version = match version {
                Some(name) => fabric::LoaderVersion::Name(name.clone()),
                None => fabric::LoaderVersion::Stable,
            };
            let mut installer = fabric::Installer::new(loader, fabric::GameVersion::Name(minecraft.clone()), version);
            configure(installer.mojang_mut(), plan);
            installer.install(reporter).map_err(|err| err.to_string())
        }
    };
    game.map_err(|err| format!("No se pudo preparar el juego: {err}"))
}

/// Envía a la UI cada línea que escribe el juego.
fn forward_output(stream: impl std::io::Read + Send + 'static, reporter: Reporter) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line).map(|read| read > 0).unwrap_or(false) {
            let text = String::from_utf8_lossy(&line);
            reporter.emit("data", json!(text.trim_end_matches(['\r', '\n'])));
            line.clear();
        }
    });
}

/// Los tres pasos. Bloquea hasta que el juego se cierra.
fn run(plan: LaunchPlan, state: &GameState, mut reporter: Reporter) -> Result<i32, String> {
    sync_modpack(&plan, state, &mut reporter)?;
    state.stop_if_cancelled()?;
    // Si se cancela durante la instalación, portablemc devuelve un error
    // propio: lo que cuenta es que el jugador lo pidió.
    let installed = install(&plan, reporter.clone());
    state.stop_if_cancelled()?;
    let mut game = installed?;
    finish_arguments(&mut game, &plan);

    if plan.verify_only {
        // "Verificar archivos": todo está comprobado y no hace falta abrir el juego.
        reporter.emit("data", json!("Verificación de archivos completada"));
        return Ok(0);
    }

    let mut command = game.command();
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Sin ventana de consola aunque el Java elegido sea java.exe.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|err| format!("No se pudo iniciar Java ({}): {err}", game.jvm_file.display()))?;
    reporter.emit("data", json!(format!("Minecraft iniciado: {} (PID {})", plan.instance, child.id())));
    if let Some(stdout) = child.stdout.take() {
        forward_output(stdout, reporter.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        forward_output(stderr, reporter.clone());
    }
    if let Ok(mut slot) = state.slot.lock() {
        slot.child = Some(child);
        slot.kill_on_exit = plan.kill_on_exit;
    }

    // Se consulta el estado sin retener el cerrojo, para que "Forzar cierre"
    // pueda entrar en cualquier momento.
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let mut slot = state.slot.lock().map_err(|_| "estado del juego bloqueado".to_owned())?;
        let Some(child) = slot.child.as_mut() else { return Ok(0) };
        match child.try_wait() {
            Ok(Some(status)) => {
                slot.child = None;
                return Ok(status.code().unwrap_or(-1));
            }
            Ok(None) => {}
            Err(err) => {
                slot.child = None;
                return Err(format!("Se perdió el seguimiento del juego: {err}"));
            }
        }
    }
}

// ── Comandos ─────────────────────────────────────────────────────────────

/// Empieza un lanzamiento y vuelve enseguida: el avance y el final llegan por
/// eventos. Rechaza si los datos no son válidos o ya hay uno en curso.
#[tauri::command]
pub async fn game_launch(
    app: AppHandle,
    backend: State<'_, Backend>,
    lock: State<'_, DbLock>,
    game: State<'_, GameState>,
    options: LaunchRequest,
) -> ApiResult<()> {
    validate_instance_name(&options.instance)?;
    let config_client = db::read_row(&app, &lock, "configClient", &json!(1))?.ok_or_else(|| invalid("no hay configuración guardada"))?;
    let selected = config_client.get("account_selected").cloned().unwrap_or(Value::Null);
    let account = db::read_row(&app, &lock, "accounts", &selected)?.ok_or_else(|| invalid("no hay ninguna cuenta seleccionada"))?;

    let config = backend.config().await?;
    let data_directory = text(&config, "/dataDirectory").ok_or_else(|| invalid("el backend no indica dataDirectory"))?;
    let root = paths::game_root(&app, data_directory)?;

    // La lista se pide con el uuid de la cuenta para incluir las instancias privadas.
    let instances = backend::fetch_instances(&app, &backend, text(&account, "/uuid").map(str::to_owned)).await?;
    let instance = instances
        .iter()
        .find(|candidate| candidate.get("name").and_then(Value::as_str) == Some(options.instance.as_str()))
        .ok_or_else(|| ApiError::new("NOT_FOUND", "la instancia no existe o esta cuenta no tiene acceso"))?;
    let plan = build_plan(&options, root, instance, &config_client, &account)?;

    {
        let mut slot = game.slot.lock().map_err(|_| ApiError::io("estado del juego bloqueado"))?;
        if slot.busy {
            return Err(ApiError::new("BUSY", "ya hay un lanzamiento en curso"));
        }
        slot.busy = true;
        game.cancel.store(false, Ordering::Relaxed);
    }

    let state = game.inner().clone();
    let reporter = Reporter::new(&app, state.cancel.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = run(plan, &state, reporter.clone());
        if let Ok(mut slot) = state.slot.lock() {
            *slot = Slot::default();
        }
        match outcome {
            Ok(code) => reporter.emit("close", json!(code)),
            Err(message) if message == CANCELLED => reporter.emit("cancelled", Value::Null),
            Err(message) => reporter.emit("error", json!({ "error": message })),
        }
    });
    Ok(())
}

/// "Forzar cierre": mata el juego y sus procesos hijos.
#[tauri::command]
pub async fn game_kill(game: State<'_, GameState>) -> ApiResult<()> {
    game.kill();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(instance: &str) -> LaunchRequest {
        LaunchRequest { instance: instance.into(), skip_verify: false, verify_only: false }
    }

    fn instance(loader_type: &str, loader_version: &str) -> Value {
        json!({
            "name": "Velgrave Classic",
            "url": "https://cdn.example/instances/velgrave/files.json",
            "verify": true,
            "ignored": ["options.txt", "saves", "config", "../fuera"],
            "jvm_args": ["-XX:+UseG1GC"],
            "game_args": null,
            "loader": { "minecraft_version": "1.20.1", "loader_type": loader_type, "loader_version": loader_version }
        })
    }

    fn config_client() -> Value {
        json!({
            "account_selected": 1,
            "java_config": { "java_path": null, "java_memory": { "min": 2, "max": 4 } },
            "game_config": { "screen_size": { "width": "854", "height": 480 } },
            "launcher_config": { "download_multi": 5, "closeLauncher": "close-launcher" }
        })
    }

    fn xbox_account() -> Value {
        json!({ "access_token": "TOKEN", "uuid": "0123456789abcdef0123456789abcdef", "name": "Jugador", "meta": { "type": "Xbox" }, "xboxAccount": { "xuid": "2535" } })
    }

    #[test]
    fn cargadores() {
        let spec = |kind: &str, version: &str| loader_spec(&instance(kind, version)).unwrap();
        assert_eq!(spec("none", ""), LoaderSpec::Vanilla { minecraft: "1.20.1".into() });
        // Forge: se acepta con y sin el prefijo de la versión de Minecraft.
        let forge = LoaderSpec::Forge { neoforge: false, minecraft: "1.20.1".into(), version: Some("1.20.1-47.4.2".into()), stable: false };
        assert_eq!(spec("forge", "1.20.1-47.4.2"), forge);
        assert_eq!(spec("forge", "47.4.2"), forge);
        assert_eq!(spec("forge", "recommended"), LoaderSpec::Forge { neoforge: false, minecraft: "1.20.1".into(), version: None, stable: true });
        assert_eq!(spec("neoforge", "21.1.228"), LoaderSpec::Forge { neoforge: true, minecraft: "1.20.1".into(), version: Some("21.1.228".into()), stable: false });
        assert_eq!(spec("neoforge", "latest"), LoaderSpec::Forge { neoforge: true, minecraft: "1.20.1".into(), version: None, stable: false });
        assert_eq!(spec("fabric", "0.16.9"), LoaderSpec::Fabric { kind: FabricKind::Fabric, minecraft: "1.20.1".into(), version: Some("0.16.9".into()) });
        assert_eq!(spec("Quilt", "latest"), LoaderSpec::Fabric { kind: FabricKind::Quilt, minecraft: "1.20.1".into(), version: None });
        assert!(loader_spec(&instance("optifine", "x")).is_err());
    }

    #[test]
    fn cuentas() {
        let xbox = auth_from_account(&xbox_account()).unwrap();
        assert_eq!(xbox.online, Some(("TOKEN".into(), "msa".into(), "2535".into())));
        assert_eq!(xbox.uuid.as_simple().to_string(), "0123456789abcdef0123456789abcdef");
        let offline = auth_from_account(&json!({ "access_token": "x", "uuid": "0123456789abcdef0123456789abcdef", "name": "Local", "meta": { "type": "Mojang", "online": false } })).unwrap();
        assert_eq!(offline.online, None);
        assert!(auth_from_account(&json!({ "name": "x", "uuid": "no-es-uuid" })).is_err());
    }

    #[test]
    fn plan_completo() {
        let root = PathBuf::from("C:/datos/.MetalDaze");
        let plan = build_plan(&request("Velgrave Classic"), root.clone(), &instance("forge", "47.4.2"), &config_client(), &xbox_account()).unwrap();
        assert_eq!(plan.instance_dir, root.join("instances").join("Velgrave Classic"));
        assert_eq!(plan.memory_mb, (2048, 4096));
        assert_eq!(plan.resolution, Some((854, 480)), "el ancho guardado como texto también vale");
        assert_eq!(plan.ignored, ["options.txt", "saves", "config"], "una ruta de ignored que sale de la instancia se descarta");
        assert_eq!(plan.jvm_args, ["-XX:+UseG1GC"]);
        assert!(plan.game_args.is_empty());
        assert!(plan.verify && !plan.verify_only && !plan.kill_on_exit);
        assert_eq!(plan.download_concurrency, 5);
        assert_eq!(plan.java_path, None);

        let fast = LaunchRequest { instance: "Velgrave Classic".into(), skip_verify: true, verify_only: false };
        assert!(!build_plan(&fast, root.clone(), &instance("forge", "47.4.2"), &config_client(), &xbox_account()).unwrap().verify);
        assert!(build_plan(&request("../fuera"), root.clone(), &instance("forge", "47.4.2"), &config_client(), &xbox_account()).is_err());
        let with_java = |path: &str| {
            let mut config = config_client();
            config["java_config"]["java_path"] = json!(path);
            build_plan(&request("Velgrave Classic"), root.clone(), &instance("forge", "47.4.2"), &config, &xbox_account())
        };
        assert!(with_java("C:/Program Files/Java/jdk-21/bin/javaw.exe").is_ok());
        assert!(with_java("C:/Windows/System32/cmd.exe").is_err());
        assert!(with_java("javaw.exe").is_err(), "una ruta relativa no se acepta");
        let mut bad_url = instance("forge", "47.4.2");
        bad_url["url"] = json!("file:///C:/manifiesto.json");
        assert!(build_plan(&request("Velgrave Classic"), root, &bad_url, &config_client(), &xbox_account()).is_err());
    }

    #[test]
    fn argumentos_finales() {
        let root = PathBuf::from("C:/datos/.MetalDaze");
        let plan = build_plan(&request("Velgrave Classic"), root, &instance("forge", "47.4.2"), &config_client(), &xbox_account()).unwrap();
        let mut game = base::Game {
            jvm_file: PathBuf::from("javaw.exe"),
            mc_dir: plan.instance_dir.clone(),
            main_class: "Main".into(),
            jvm_args: vec!["-Dlog4j.configurationFile=C:/x/client-1.12.xml".into(), "-cp".into(), "a.jar".into()],
            game_args: ["--username", "Jugador", "--accessToken", "", "--userType", "", "--xuid", ""].map(String::from).to_vec(),
        };
        finish_arguments(&mut game, &plan);
        assert_eq!(game.jvm_args, ["-Xms2048M", "-Xmx4096M", "-XX:+UseG1GC", "-cp", "a.jar"]);
        assert_eq!(game.game_args, ["--username", "Jugador", "--accessToken", "TOKEN", "--userType", "msa", "--xuid", "2535"]);
    }

    /// Prueba real (descarga y abre Minecraft): instala el cargador indicado
    /// y comprueba que el juego llega al menú principal. Para los tipos de
    /// instancia que el backend no tiene (vanilla, Fabric, Quilt).
    ///
    /// Variables: MD_PRUEBA_ROOT (carpeta de juego de pruebas),
    /// MD_PRUEBA_LOADER (none, fabric, quilt, forge, neoforge),
    /// MD_PRUEBA_MC y, opcional, MD_PRUEBA_BUILD.
    #[test]
    #[ignore = "abre Minecraft; necesita MD_PRUEBA_ROOT, MD_PRUEBA_LOADER y MD_PRUEBA_MC"]
    fn lanza_hasta_el_menu() {
        use std::io::{BufRead, BufReader};
        let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("definir {name}"));
        let (root, loader, minecraft) = (PathBuf::from(var("MD_PRUEBA_ROOT")), var("MD_PRUEBA_LOADER"), var("MD_PRUEBA_MC"));
        let build = std::env::var("MD_PRUEBA_BUILD").unwrap_or_else(|_| "latest".into());
        let name = format!("prueba-{loader}-{minecraft}");
        let instance = json!({ "name": name, "loader": { "minecraft_version": minecraft, "loader_type": loader, "loader_version": build } });
        let account = json!({ "access_token": "0", "uuid": "00000000000040008000000000000001", "name": "PruebaMD", "meta": { "type": "Mojang", "online": false } });
        let plan = build_plan(&request(&name), root, &instance, &config_client(), &account).unwrap();
        std::fs::create_dir_all(&plan.instance_dir).unwrap();

        let started = Instant::now();
        let mut game = install(&plan, ()).expect("instalación");
        finish_arguments(&mut game, &plan);
        println!("instalado en {:.0}s; clase principal {}", started.elapsed().as_secs_f32(), game.main_class);

        let mut child = game.command().stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("lanzar Java");
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        for stream in [Box::new(child.stdout.take().unwrap()) as Box<dyn std::io::Read + Send>, Box::new(child.stderr.take().unwrap())] {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let _ = tx.send(line);
                }
            });
        }
        drop(tx);
        let deadline = Instant::now() + Duration::from_secs(300);
        let mut reached = false;
        let mut lines = 0;
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(line) => {
                    lines += 1;
                    if line.contains("Sound engine started") {
                        reached = true;
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => {}
            }
        }
        std::thread::sleep(Duration::from_secs(if reached { 6 } else { 0 }));
        let alive = child.try_wait().ok().flatten().is_none();
        kill_tree(&mut child);
        let _ = child.wait();
        println!("RESULTADO {loader} {minecraft}: menú={reached} vivo_tras_6s={alive} líneas={lines} total={:.0}s", started.elapsed().as_secs_f32());
        assert!(reached && alive, "el juego no llegó al menú principal");
    }
}