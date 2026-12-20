//! Sincronización de los archivos de un modpack con su manifiesto.
//!
//! Reemplaza a `Minecraft-Bundle.js` y `GetAssetsOthers` de minecraft-java-core
//! 4.2.5, con las mismas reglas que venía aplicando el launcher Electron:
//!
//! - El manifiesto (campo `url` de la instancia) es una lista de
//!   `{ path, hash (SHA-1), size, url }`, con `path` relativo a la carpeta de
//!   la instancia.
//! - **Descarga:** se baja todo archivo del manifiesto que falte o cuyo SHA-1
//!   no coincida. Excepción: si la ruta exacta del archivo figura en
//!   `ignored` (por ejemplo `options.txt`) y ya existe, no se toca.
//! - **Limpieza** (solo si la instancia tiene `verify`): se borra de la
//!   carpeta de la instancia todo lo que no esté en el manifiesto ni dentro
//!   de una ruta de `ignored` (mundos, configuración, capturas…). Así no se
//!   acumulan mods retirados o de versiones anteriores.
//!
//! Diferencias deliberadas, todas para proteger los archivos del jugador:
//! - Una ruta del manifiesto que intente salir de la carpeta de la instancia
//!   (`..`, ruta absoluta, unidad) detiene el lanzamiento.
//! - Si el manifiesto llega vacío no se limpia nada (la versión Electron
//!   habría borrado todos los mods).
//! - **Archivos retirados:** la limpieza no entra en las carpetas de
//!   `ignored` (`config`, `resourcepacks`…), así que un archivo que el
//!   modpack dejó de traer se quedaba ahí para siempre. Con un resourcepack
//!   versionado en el nombre (`config/openloader/packs/Pack_1.2.zip` →
//!   `Pack_1.3.zip`) cada actualización sumaba una copia. Ahora el launcher
//!   anota en [`INSTALLED_RECORD`] qué instaló del manifiesto, y en la
//!   siguiente sincronización borra lo que el modpack retiró, también dentro
//!   de `ignored`, siempre que el jugador no lo haya modificado. Lo que el
//!   jugador puso por su cuenta nunca figura en esa lista, así que no se toca.
//!   Para las instalaciones que todavía no tienen la lista, una sola vez se
//!   borran las versiones anteriores de los `.zip` del modpack (mismo nombre
//!   con otro número de versión, en la misma carpeta).
//! - Las descargas (en `commands/game.rs`) se escriben en un archivo temporal
//!   y se renombran al terminar, para no dejar archivos a medias.

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::{Component, Path};

use serde_json::{json, Value};
use sha1::{Digest, Sha1};

/// Un archivo del manifiesto ya validado.
#[derive(Debug, Clone, PartialEq)]
pub struct ManifestFile {
    /// Ruta relativa a la carpeta de la instancia, con `/` como separador.
    pub path: String,
    pub sha1: Option<String>,
    pub size: u64,
    pub url: reqwest::Url,
}

#[derive(Debug, PartialEq)]
pub enum ManifestError {
    NotAList,
    UnsafePath(String),
    BadUrl(String),
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAList => write!(f, "el manifiesto del modpack no es una lista"),
            Self::UnsafePath(path) => write!(f, "el manifiesto contiene una ruta no permitida: {path}"),
            Self::BadUrl(path) => write!(f, "el manifiesto contiene una dirección no válida para {path}"),
        }
    }
}

/// Normaliza una ruta del manifiesto. `None` si no es una ruta relativa
/// simple que quede dentro de la carpeta de la instancia.
pub fn safe_relative_path(raw: &str) -> Option<String> {
    let unified = raw.replace('\\', "/");
    if unified.is_empty() || unified.starts_with('/') || unified.contains(':') || unified.contains('\0') {
        return None;
    }
    let mut parts = Vec::new();
    for component in Path::new(&unified).components() {
        match component {
            Component::Normal(part) => {
                let part = part.to_str()?;
                // Nombres que Windows no admite o reinterpreta.
                if part.ends_with('.') || part.ends_with(' ') || part.chars().any(|c| c.is_control() || matches!(c, '*' | '?' | '"' | '<' | '>' | '|')) {
                    return None;
                }
                parts.push(part);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Valida el manifiesto completo. Las entradas sin `path` se omiten, como en
/// la librería original; cualquier ruta o dirección insegura es un error.
pub fn parse_manifest(manifest: &Value) -> Result<Vec<ManifestFile>, ManifestError> {
    let entries = manifest.as_array().ok_or(ManifestError::NotAList)?;
    let mut files = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(raw_path) = entry.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()) else { continue };
        let path = safe_relative_path(raw_path).ok_or_else(|| ManifestError::UnsafePath(raw_path.to_owned()))?;
        let url = entry
            .get("url")
            .and_then(Value::as_str)
            .and_then(|raw| reqwest::Url::parse(raw).ok())
            .filter(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
            .ok_or_else(|| ManifestError::BadUrl(path.clone()))?;
        let sha1 = entry.get("hash").and_then(Value::as_str).filter(|h| !h.is_empty()).map(str::to_ascii_lowercase);
        let size = entry.get("size").and_then(Value::as_u64).unwrap_or(0);
        files.push(ManifestFile { path, sha1, size, url });
    }
    Ok(files)
}

/// Las rutas de `ignored`, normalizadas. Las que no son rutas relativas
/// válidas se descartan.
pub fn normalize_ignored(ignored: &[String]) -> Vec<String> {
    ignored.iter().filter_map(|raw| safe_relative_path(raw)).collect()
}

/// En Windows los nombres de archivo no distinguen mayúsculas.
fn key(path: &str) -> String {
    if cfg!(windows) { path.to_lowercase() } else { path.to_owned() }
}

pub fn file_sha1(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Qué archivos del manifiesto hay que descargar (`checkBundle`).
/// `on_check(revisados, total)` informa del avance de la verificación y
/// devuelve `false` para interrumpirla (cancelación).
pub fn files_to_download<'a>(
    instance_dir: &Path,
    files: &'a [ManifestFile],
    ignored: &[String],
    mut on_check: impl FnMut(usize, usize) -> bool,
) -> Vec<&'a ManifestFile> {
    let ignored: HashSet<String> = ignored.iter().map(|path| key(path)).collect();
    let mut missing = Vec::new();
    for (index, file) in files.iter().enumerate() {
        let local = instance_dir.join(&file.path);
        if !local.is_file() {
            missing.push(file);
        } else if !ignored.contains(&key(&file.path)) {
            if let Some(expected) = &file.sha1 {
                if file_sha1(&local).map(|hash| &hash != expected).unwrap_or(true) {
                    missing.push(file);
                }
            }
        }
        if !on_check(index + 1, files.len()) {
            break;
        }
    }
    missing
}

fn is_inside(path: &str, roots: &[String]) -> bool {
    let path = key(path);
    roots.iter().any(|root| {
        let root = key(root);
        path == root || path.starts_with(&format!("{root}/"))
    })
}

/// Recorre la carpeta sin seguir enlaces simbólicos. Devuelve rutas relativas
/// de archivos y de carpetas vacías (como `getFiles` de la librería).
fn walk(base: &Path, relative: &str, out: &mut Vec<(String, bool)>) {
    let dir = if relative.is_empty() { base.to_path_buf() } else { base.join(relative) };
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let mut empty = true;
    for entry in entries.flatten() {
        empty = false;
        let Ok(name) = entry.file_name().into_string() else { continue };
        let child = if relative.is_empty() { name } else { format!("{relative}/{name}") };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(base, &child, out),
            Ok(_) => out.push((child, false)),
            Err(_) => {}
        }
    }
    if empty && !relative.is_empty() {
        out.push((relative.to_owned(), true));
    }
}

/// Lo que la limpieza borraría, sin tocar el disco.
pub fn files_to_delete(instance_dir: &Path, files: &[ManifestFile], ignored: &[String]) -> Vec<(String, bool)> {
    let in_manifest: HashSet<String> = files.iter().map(|file| key(&file.path)).collect();
    let mut found = Vec::new();
    walk(instance_dir, "", &mut found);
    found
        .into_iter()
        .filter(|(path, _)| !in_manifest.contains(&key(path)) && !is_inside(path, ignored) && !is_record_file(path))
        .collect()
}

/// Borra lo que sobra en la carpeta de la instancia (`checkFiles`) y las
/// carpetas que queden vacías. Devuelve cuántos elementos se borraron.
/// Con un manifiesto vacío no borra nada.
pub fn cleanup(instance_dir: &Path, files: &[ManifestFile], ignored: &[String]) -> usize {
    if files.is_empty() {
        return 0;
    }
    let mut removed = 0;
    for (relative, is_dir) in files_to_delete(instance_dir, files, ignored) {
        let target = instance_dir.join(&relative);
        let done = if is_dir { std::fs::remove_dir(&target) } else { std::fs::remove_file(&target) };
        if done.is_err() {
            // Archivo bloqueado o ya inexistente: se salta, como en la librería.
            continue;
        }
        removed += 1;
        // Carpetas que quedaron vacías, hacia arriba, sin salir de la instancia.
        let mut parent = target.parent().map(Path::to_path_buf);
        while let Some(dir) = parent {
            if dir == instance_dir || !dir.starts_with(instance_dir) || std::fs::remove_dir(&dir).is_err() {
                break;
            }
            parent = dir.parent().map(Path::to_path_buf);
        }
    }
    removed
}

// ── Archivos que instaló el launcher ────────────────────────────────────

/// Lista de lo que el launcher bajó del manifiesto, en la raíz de la
/// instancia: `{ "version": 1, "files": { "<ruta>": "<sha1>" } }`.
pub const INSTALLED_RECORD: &str = ".metaldaze-installed.json";

fn is_record_file(path: &str) -> bool {
    let path = key(path);
    path == key(INSTALLED_RECORD) || path == key(&format!("{INSTALLED_RECORD}.tmp"))
}

/// Ruta → SHA-1 de cada archivo que el launcher dejó en la instancia.
pub type InstalledRecord = BTreeMap<String, String>;

/// La lista guardada. `None` si la instancia todavía no tiene (la instaló una
/// versión anterior del launcher) o si no se puede leer.
pub fn read_record(instance_dir: &Path) -> Option<InstalledRecord> {
    let text = std::fs::read_to_string(instance_dir.join(INSTALLED_RECORD)).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let files = value.get("files")?.as_object()?;
    Some(
        files
            .iter()
            .filter_map(|(path, hash)| Some((safe_relative_path(path)?, hash.as_str()?.to_ascii_lowercase())))
            .collect(),
    )
}

/// Guarda la lista con un temporal y un renombrado, para no dejarla a medias.
pub fn write_record(instance_dir: &Path, record: &InstalledRecord) -> std::io::Result<()> {
    let temp = instance_dir.join(format!("{INSTALLED_RECORD}.tmp"));
    let body = serde_json::to_vec_pretty(&json!({ "version": 1, "files": record }))?;
    std::fs::write(&temp, body)?;
    std::fs::rename(&temp, instance_dir.join(INSTALLED_RECORD))
}

/// La lista nueva: lo que trae el manifiesto (con hash; sin hash no se
/// podría comprobar después que el archivo sigue intacto) más lo retirado que
/// no se pudo borrar, para reintentarlo la próxima vez.
pub fn new_record(files: &[ManifestFile], pending: InstalledRecord) -> InstalledRecord {
    let mut record = pending;
    for file in files {
        if let Some(sha1) = &file.sha1 {
            record.insert(file.path.clone(), sha1.clone());
        }
    }
    record
}

/// Separa `Pack_1.3.zip` en (`pack`, `zip`): el nombre sin el número de
/// versión final y la extensión, en minúsculas. `None` si el nombre no
/// termina en una versión separada por `_`, `-`, `+`, `.` o un espacio
/// (`Pack_1.3`, `pack-v2`, `Pack 1.21.1`), para no confundir nombres como
/// `texturas32.zip`.
fn version_family(file_name: &str) -> Option<(String, String)> {
    let (stem, extension) = file_name.rsplit_once('.')?;
    let without_number = stem.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if !stem[without_number.len()..].chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let without_v = without_number.strip_suffix(['v', 'V']).unwrap_or(without_number);
    let base = without_v.strip_suffix(['_', '-', '+', ' ', '.'])?;
    let base = base.trim_end_matches(['_', '-', '+', ' ', '.']);
    (!base.is_empty()).then(|| (base.to_lowercase(), extension.to_lowercase()))
}

/// Para instalaciones sin lista: los `.zip` que están junto a un `.zip` del
/// manifiesto con el mismo nombre y otra versión (las copias que dejaron las
/// actualizaciones anteriores). Solo `.zip`, solo en la misma carpeta y solo
/// archivos que el manifiesto ya no trae.
fn superseded_versions(instance_dir: &Path, files: &[ManifestFile]) -> Vec<String> {
    let in_manifest: HashSet<String> = files.iter().map(|file| key(&file.path)).collect();
    let mut families: BTreeMap<String, HashSet<(String, String)>> = BTreeMap::new();
    for file in files {
        let (dir, name) = file.path.rsplit_once('/').unwrap_or(("", file.path.as_str()));
        if let Some(family) = version_family(name).filter(|(_, extension)| extension == "zip") {
            families.entry(dir.to_owned()).or_default().insert(family);
        }
    }
    let mut stale = Vec::new();
    for (dir, wanted) in families {
        let folder = if dir.is_empty() { instance_dir.to_path_buf() } else { instance_dir.join(&dir) };
        let Ok(entries) = std::fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            if !entry.file_type().map(|kind| kind.is_file()).unwrap_or(false) {
                continue;
            }
            let Ok(name) = entry.file_name().into_string() else { continue };
            let relative = if dir.is_empty() { name.clone() } else { format!("{dir}/{name}") };
            if in_manifest.contains(&key(&relative)) {
                continue;
            }
            if version_family(&name).is_some_and(|family| wanted.contains(&family)) {
                stale.push(relative);
            }
        }
    }
    stale.sort();
    stale
}

/// Lo que el modpack retiró y el launcher puede borrar, sin tocar el disco:
/// - con lista: lo anotado que ya no está en el manifiesto y sigue con el
///   mismo SHA-1 (si el jugador lo cambió, pasa a ser suyo y se deja);
/// - sin lista: las versiones anteriores de los `.zip` del manifiesto.
///
/// Con un manifiesto vacío no devuelve nada.
pub fn retired_files(instance_dir: &Path, files: &[ManifestFile], record: Option<&InstalledRecord>) -> Vec<(String, Option<String>)> {
    if files.is_empty() {
        return Vec::new();
    }
    let Some(record) = record else {
        return superseded_versions(instance_dir, files).into_iter().map(|path| (path, None)).collect();
    };
    let in_manifest: HashSet<String> = files.iter().map(|file| key(&file.path)).collect();
    record
        .iter()
        .filter(|(path, _)| !in_manifest.contains(&key(path)) && !is_record_file(path))
        .filter(|(path, sha1)| {
            let local = instance_dir.join(path);
            local.is_file() && file_sha1(&local).map(|hash| &hash == *sha1).unwrap_or(false)
        })
        .map(|(path, sha1)| (path.clone(), Some(sha1.clone())))
        .collect()
}

/// Borra lo que devuelve [`retired_files`] y las carpetas que queden vacías.
/// Devuelve cuántos se borraron y lo que no se pudo borrar (archivo en uso,
/// por ejemplo), para dejarlo en la lista y reintentarlo.
pub fn remove_retired(instance_dir: &Path, files: &[ManifestFile], record: Option<&InstalledRecord>) -> (usize, InstalledRecord) {
    let mut removed = 0;
    let mut pending = InstalledRecord::new();
    for (relative, sha1) in retired_files(instance_dir, files, record) {
        let target = instance_dir.join(&relative);
        if std::fs::remove_file(&target).is_err() {
            if let Some(sha1) = sha1 {
                pending.insert(relative, sha1);
            }
            continue;
        }
        removed += 1;
        let mut parent = target.parent().map(Path::to_path_buf);
        while let Some(dir) = parent {
            if dir == instance_dir || !dir.starts_with(instance_dir) || std::fs::remove_dir(&dir).is_err() {
                break;
            }
            parent = dir.parent().map(Path::to_path_buf);
        }
    }
    (removed, pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn temp_instance(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("md-modpack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, relative: &str, content: &str) {
        let path = dir.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn sha1_of(content: &str) -> String {
        Sha1::digest(content.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn entry(path: &str, content: &str) -> Value {
        json!({ "path": path, "hash": sha1_of(content), "size": content.len(), "url": format!("https://cdn.example/{path}") })
    }

    #[test]
    fn rutas_seguras() {
        assert_eq!(safe_relative_path("mods/create-1.21.1.jar").as_deref(), Some("mods/create-1.21.1.jar"));
        assert_eq!(safe_relative_path("config\\sub\\a.toml").as_deref(), Some("config/sub/a.toml"));
        assert_eq!(safe_relative_path("./mods/a.jar").as_deref(), Some("mods/a.jar"));
        for bad in ["", "../fuera.jar", "mods/../../fuera.jar", "/etc/passwd", "C:/Windows/x", "C:\\Windows\\x", "\\\\servidor\\x", "mods/a.jar.", "mods/a?.jar", "mods/con\0nulo"] {
            assert_eq!(safe_relative_path(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn manifiesto_valido_e_invalido() {
        let ok = parse_manifest(&json!([entry("mods/a.jar", "A"), { "hash": "x" }, { "path": "mods/b.jar", "url": "https://cdn.example/b", "hash": "ABCDEF" }])).unwrap();
        assert_eq!(ok.len(), 2);
        assert_eq!(ok[0].path, "mods/a.jar");
        assert_eq!(ok[1].sha1.as_deref(), Some("abcdef"));
        assert_eq!(parse_manifest(&json!({ "a": 1 })), Err(ManifestError::NotAList));
        assert!(matches!(parse_manifest(&json!([{ "path": "../x", "url": "https://a/b" }])), Err(ManifestError::UnsafePath(_))));
        assert!(matches!(parse_manifest(&json!([{ "path": "mods/x.jar", "url": "file:///C:/x" }])), Err(ManifestError::BadUrl(_))));
        assert!(matches!(parse_manifest(&json!([{ "path": "mods/x.jar" }])), Err(ManifestError::BadUrl(_))));
    }

    #[test]
    fn decide_que_descargar() {
        let dir = temp_instance("descargar");
        put(&dir, "mods/igual.jar", "IGUAL");
        put(&dir, "mods/cambiado.jar", "VIEJO");
        put(&dir, "options.txt", "fov:1.0");
        put(&dir, "config/mod.toml", "editado por el jugador");
        let files = parse_manifest(&json!([
            entry("mods/igual.jar", "IGUAL"),
            entry("mods/cambiado.jar", "NUEVO"),
            entry("mods/falta.jar", "FALTA"),
            entry("options.txt", "fov:0.0"),
            entry("config/mod.toml", "valor del modpack"),
            entry("options-nuevo.txt", "x"),
        ]))
        .unwrap();
        // "options.txt" (ruta exacta) y "config" (carpeta) están en ignored.
        let ignored = normalize_ignored(&["options.txt".into(), "config".into(), "options-nuevo.txt".into()]);
        let mut checked = 0;
        let missing: Vec<&str> = files_to_download(&dir, &files, &ignored, |done, _| { checked = done; true }).iter().map(|f| f.path.as_str()).collect();
        // - options.txt existe y está ignorado por ruta exacta: no se toca.
        // - config/mod.toml NO se protege (solo se ignora la carpeta para la
        //   limpieza): se vuelve a bajar, igual que en Electron.
        // - options-nuevo.txt está ignorado pero no existe: se baja.
        assert_eq!(missing, ["mods/cambiado.jar", "mods/falta.jar", "config/mod.toml", "options-nuevo.txt"]);
        assert_eq!(checked, files.len());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn limpia_lo_sobrante_y_respeta_lo_ignorado() {
        let dir = temp_instance("limpiar");
        put(&dir, "mods/actual.jar", "A");
        put(&dir, "mods/retirado-1.0.jar", "viejo");
        put(&dir, "mods/sub/otro.jar", "viejo");
        put(&dir, "saves/Mundo/level.dat", "mundo");
        put(&dir, "config/mod.toml", "cfg");
        put(&dir, "options.txt", "fov");
        put(&dir, "screenshots/a.png", "png");
        put(&dir, "servers.dat", "servidores");
        std::fs::create_dir_all(dir.join("carpeta-vacia")).unwrap();
        let files = parse_manifest(&json!([entry("mods/actual.jar", "A")])).unwrap();
        let ignored = normalize_ignored(&["options.txt".into(), "config".into(), "saves".into(), "screenshots".into(), "logs".into()]);

        let mut plan: Vec<String> = files_to_delete(&dir, &files, &ignored).into_iter().map(|(p, _)| p).collect();
        plan.sort();
        assert_eq!(plan, ["carpeta-vacia", "mods/retirado-1.0.jar", "mods/sub/otro.jar", "servers.dat"]);

        assert_eq!(cleanup(&dir, &files, &ignored), 4);
        assert!(dir.join("mods/actual.jar").is_file());
        assert!(!dir.join("mods/retirado-1.0.jar").exists());
        assert!(!dir.join("mods/sub").exists(), "la carpeta vacía resultante también se borra");
        assert!(!dir.join("carpeta-vacia").exists());
        for kept in ["saves/Mundo/level.dat", "config/mod.toml", "options.txt", "screenshots/a.png"] {
            assert!(dir.join(kept).is_file(), "{kept}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn manifiesto_vacio_no_borra_nada() {
        let dir = temp_instance("vacio");
        put(&dir, "mods/a.jar", "A");
        assert_eq!(cleanup(&dir, &[], &[]), 0);
        assert!(dir.join("mods/a.jar").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mayusculas_en_windows_no_provocan_borrados() {
        if !cfg!(windows) {
            return;
        }
        let dir = temp_instance("mayus");
        put(&dir, "Mods/Create.JAR", "A");
        put(&dir, "Saves/Mundo/level.dat", "m");
        let files = parse_manifest(&json!([entry("mods/create.jar", "A")])).unwrap();
        assert!(files_to_delete(&dir, &files, &normalize_ignored(&["saves".into()])).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn familia_de_versiones() {
        assert_eq!(version_family("Velgrave_Resourcepack_1.3.zip"), Some(("velgrave_resourcepack".into(), "zip".into())));
        assert_eq!(version_family("Velgrave_Resourcepack_1.2.zip"), version_family("Velgrave_Resourcepack_1.3.zip"));
        assert_eq!(version_family("pack-v2.zip"), Some(("pack".into(), "zip".into())));
        assert_eq!(version_family("Mi Pack 1.21.1.zip"), Some(("mi pack".into(), "zip".into())));
        // Sin versión separada al final: no se agrupa con nada.
        for name in ["texturas32.zip", "Velgrave_Resourcepack_1.2_mio.zip", "pack.zip", "1.3.zip", "sin-extension"] {
            assert_eq!(version_family(name), None, "{name}");
        }
    }

    #[test]
    fn una_actualizacion_reemplaza_el_resourcepack_de_openloader() {
        let dir = temp_instance("openloader");
        let packs = "config/openloader/packs";
        let ignored = normalize_ignored(&["options.txt".into(), "config".into(), "resourcepacks".into()]);

        // Primera sincronización con este launcher: la instancia ya traía
        // copias de actualizaciones anteriores y packs del propio jugador.
        put(&dir, &format!("{packs}/Velgrave_Resourcepack_1.1.zip"), "v1.1");
        put(&dir, &format!("{packs}/Velgrave_Resourcepack_1.2.zip"), "v1.2");
        put(&dir, &format!("{packs}/Velgrave_Resourcepack_1.3.zip"), "v1.3");
        put(&dir, &format!("{packs}/PackDelJugador.zip"), "suyo");
        put(&dir, &format!("{packs}/Velgrave_Resourcepack_1.2_mio.zip"), "suyo");
        put(&dir, "resourcepacks/Faithful 32x.zip", "suyo");
        put(&dir, "config/mod.toml", "cfg");
        let v13 = parse_manifest(&json!([entry("mods/a.jar", "A"), entry(&format!("{packs}/Velgrave_Resourcepack_1.3.zip"), "v1.3"), entry("config/mod.toml", "cfg")])).unwrap();
        assert!(read_record(&dir).is_none());
        let (removed, pending) = remove_retired(&dir, &v13, None);
        assert_eq!(removed, 2, "se van las dos copias viejas");
        assert!(pending.is_empty());
        cleanup(&dir, &v13, &ignored);
        write_record(&dir, &new_record(&v13, pending)).unwrap();
        for kept in [
            format!("{packs}/Velgrave_Resourcepack_1.3.zip"),
            format!("{packs}/PackDelJugador.zip"),
            format!("{packs}/Velgrave_Resourcepack_1.2_mio.zip"),
            "resourcepacks/Faithful 32x.zip".to_owned(),
        ] {
            assert!(dir.join(&kept).is_file(), "{kept}");
        }
        assert!(!dir.join(format!("{packs}/Velgrave_Resourcepack_1.2.zip")).exists());
        assert!(dir.join(INSTALLED_RECORD).is_file(), "la limpieza no borra la lista");

        // Segunda actualización: el pack cambia de nombre por completo y un
        // archivo de config deja de venir; el jugador editó otro que también
        // se retira.
        put(&dir, &format!("{packs}/Velgrave_Pack_Nuevo.zip"), "nuevo");
        put(&dir, "config/editado.toml", "del modpack");
        let mut record = read_record(&dir).unwrap();
        record.insert("config/editado.toml".into(), sha1_of("del modpack"));
        write_record(&dir, &record).unwrap();
        put(&dir, "config/editado.toml", "cambiado por el jugador");
        let v14 = parse_manifest(&json!([entry("mods/a.jar", "A"), entry(&format!("{packs}/Velgrave_Pack_Nuevo.zip"), "nuevo")])).unwrap();
        let record = read_record(&dir);
        let mut plan: Vec<String> = retired_files(&dir, &v14, record.as_ref()).into_iter().map(|(p, _)| p).collect();
        plan.sort();
        assert_eq!(plan, ["config/mod.toml", format!("{packs}/Velgrave_Resourcepack_1.3.zip").as_str()]);
        assert_eq!(remove_retired(&dir, &v14, record.as_ref()).0, 2);
        assert!(dir.join("config/editado.toml").is_file(), "lo que el jugador cambió se queda");
        assert!(dir.join(format!("{packs}/PackDelJugador.zip")).is_file());
        assert!(dir.join("resourcepacks/Faithful 32x.zip").is_file());

        // Con un manifiesto vacío no se borra nada.
        assert!(retired_files(&dir, &[], record.as_ref()).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
