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
//! - Las descargas (en `commands/game.rs`) se escriben en un archivo temporal
//!   y se renombran al terminar, para no dejar archivos a medias.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Component, Path};

use serde_json::Value;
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
        .filter(|(path, _)| !in_manifest.contains(&key(path)) && !is_inside(path, ignored))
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
}
