//! Base de datos local (docs/api-contract.md, sección 3).
//!
//! Mismo esquema que `electron-store` en src/assets/js/utils/database.js:
//! archivo `<userData>/launcher-data.json`, una clave por tabla, cada tabla es
//! un arreglo de objetos con campo `ID`.
//!
//! Cifrado, igual que en Electron:
//! - Producción: cifrado con la clave de `<userData>/key.txt` (se crea si no
//!   existe). Formato en `store_crypto.rs`. Es el mismo archivo que usa el
//!   launcher Electron, así que las cuentas guardadas se conservan.
//! - Desarrollo (build de depuración): texto plano, como con `NODE_ENV=dev`.
//!   Para probar el cifrado en desarrollo: variable `MD_DB_ENCRYPTED=1`.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};
use tauri::{AppHandle, State};

use crate::error::{ApiError, ApiResult};
use crate::{paths, store_crypto};

const FILE_NAME: &str = "launcher-data.json";
const KEY_FILE_NAME: &str = "key.txt";

/// Serializa el ciclo leer → modificar → escribir: la UI lanza varias
/// operaciones sin esperar a que termine la anterior.
#[derive(Default)]
pub struct DbLock(Mutex<()>);

type Tables = Map<String, Value>;

fn validate_table(table: &str) -> ApiResult<()> {
    let valid = !table.is_empty()
        && table.len() <= 64
        && table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if valid {
        Ok(())
    } else {
        Err(ApiError::invalid_argument(format!("nombre de tabla no válido: {table:?}")))
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn random_bytes<const N: usize>() -> ApiResult<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|err| ApiError::io(format!("sin fuente de azar: {err}")))?;
    Ok(bytes)
}

/// El archivo de datos de una carpeta `userData`.
pub struct Store {
    dir: PathBuf,
    encrypted: bool,
}

impl Store {
    fn for_app(app: &AppHandle) -> ApiResult<Self> {
        let encrypted = !cfg!(debug_assertions) || std::env::var_os("MD_DB_ENCRYPTED").is_some();
        Ok(Self { dir: paths::user_data_dir(app)?, encrypted })
    }

    /// Contraseña de cifrado: el contenido de `key.txt` tal cual. Si no
    /// existe se crea con 32 bytes al azar en hexadecimal, como en Electron.
    fn key(&self) -> ApiResult<String> {
        let path = self.dir.join(KEY_FILE_NAME);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let key = hex(&random_bytes::<32>()?);
                std::fs::create_dir_all(&self.dir)?;
                std::fs::write(&path, &key)?;
                Ok(key)
            }
            Err(err) => Err(err.into()),
        }
    }

    fn load(&self) -> ApiResult<Tables> {
        let bytes = match std::fs::read(self.dir.join(FILE_NAME)) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Tables::new()),
            Err(err) => return Err(err.into()),
        };
        // Igual que conf: si no se puede descifrar, se intenta como texto plano.
        // A diferencia de conf, un archivo ilegible es un error y NO se trata
        // como base vacía: la siguiente escritura borraría las cuentas.
        let text = match self.encrypted.then(|| self.key()).transpose()? {
            Some(key) => store_crypto::decrypt(&key, &bytes).unwrap_or(bytes),
            None => bytes,
        };
        match serde_json::from_slice::<Value>(&text) {
            Ok(Value::Object(tables)) => Ok(tables),
            Ok(_) => Err(ApiError::io(format!("{FILE_NAME} no contiene un objeto JSON"))),
            Err(_) => Err(ApiError::io(format!(
                "{FILE_NAME} no se pudo leer: está dañado o {KEY_FILE_NAME} no corresponde"
            ))),
        }
    }

    /// Escritura atómica (archivo temporal + renombrado) con el mismo formato
    /// que electron-store: JSON indentado con tabuladores, cifrado si toca.
    fn save(&self, tables: &Tables) -> ApiResult<()> {
        let mut json = Vec::new();
        let mut serializer = Serializer::with_formatter(&mut json, PrettyFormatter::with_indent(b"\t"));
        tables.serialize(&mut serializer)?;

        let bytes = if self.encrypted {
            store_crypto::encrypt(&self.key()?, random_bytes::<16>()?, &json)
        } else {
            json
        };
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join(FILE_NAME);
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, bytes)?;
        std::fs::rename(&temp, &path)?;
        Ok(())
    }
}
/// Lectura de una fila para otros módulos de Rust (el lanzamiento necesita la
/// configuración y la cuenta activa sin que la UI se las pase).
pub fn read_row(app: &AppHandle, lock: &DbLock, table: &str, key: &Value) -> ApiResult<Option<Value>> {
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let tables = Store::for_app(app)?.load()?;
    Ok(rows(&tables, table).into_iter().find(|row| id_matches(row, key)))
}

fn rows(tables: &Tables, table: &str) -> Vec<Value> {
    match tables.get(table) {
        Some(Value::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    }
}

/// Equivale a `item.ID === key` de JavaScript (los números se comparan por valor).
fn id_matches(row: &Value, key: &Value) -> bool {
    match (row.get("ID"), key) {
        (Some(Value::Number(a)), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Some(id), key) => id == key,
        (None, _) => false,
    }
}

fn require_object(data: Value) -> ApiResult<Map<String, Value>> {
    match data {
        Value::Object(map) => Ok(map),
        _ => Err(ApiError::invalid_argument("data debe ser un objeto")),
    }
}

/// Inserta una fila con `ID` = máximo actual + 1 y la devuelve.
#[tauri::command]
pub async fn db_create(app: AppHandle, lock: State<'_, DbLock>, table: String, data: Value) -> ApiResult<Value> {
    validate_table(&table)?;
    let mut row = require_object(data)?;

    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let mut tables = Store::for_app(&app)?.load()?;
    let mut table_rows = rows(&tables, &table);

    let max_id = table_rows
        .iter()
        .filter_map(|item| item.get("ID").and_then(Value::as_i64))
        .max()
        .unwrap_or(0);
    row.insert("ID".into(), Value::from(max_id + 1));

    let row = Value::Object(row);
    table_rows.push(row.clone());
    tables.insert(table, Value::Array(table_rows));
    Store::for_app(&app)?.save(&tables)?;
    Ok(row)
}

/// Devuelve la fila con ese `ID`, o `null` si no existe.
#[tauri::command]
pub async fn db_read(app: AppHandle, lock: State<'_, DbLock>, table: String, key: Value) -> ApiResult<Option<Value>> {
    validate_table(&table)?;
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let tables = Store::for_app(&app)?.load()?;
    Ok(rows(&tables, &table).into_iter().find(|row| id_matches(row, &key)))
}

#[tauri::command]
pub async fn db_read_all(app: AppHandle, lock: State<'_, DbLock>, table: String) -> ApiResult<Vec<Value>> {
    validate_table(&table)?;
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let tables = Store::for_app(&app)?.load()?;
    Ok(rows(&tables, &table))
}

/// Reemplaza la fila con ese `ID`; si no existe, la agrega.
#[tauri::command]
pub async fn db_update(app: AppHandle, lock: State<'_, DbLock>, table: String, data: Value, key: Value) -> ApiResult<()> {
    validate_table(&table)?;
    let mut row = require_object(data)?;
    row.insert("ID".into(), key.clone());
    let row = Value::Object(row);

    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let mut tables = Store::for_app(&app)?.load()?;
    let mut table_rows = rows(&tables, &table);
    match table_rows.iter().position(|item| id_matches(item, &key)) {
        Some(index) => table_rows[index] = row,
        None => table_rows.push(row),
    }
    tables.insert(table, Value::Array(table_rows));
    Store::for_app(&app)?.save(&tables)
}

#[tauri::command]
pub async fn db_delete(app: AppHandle, lock: State<'_, DbLock>, table: String, key: Value) -> ApiResult<()> {
    validate_table(&table)?;
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let mut tables = Store::for_app(&app)?.load()?;
    let mut table_rows = rows(&tables, &table);
    table_rows.retain(|item| !id_matches(item, &key));
    tables.insert(table, Value::Array(table_rows));
    Store::for_app(&app)?.save(&tables)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str, encrypted: bool) -> Store {
        let dir = std::env::temp_dir().join(format!("md-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Store { dir, encrypted }
    }

    fn sample() -> Tables {
        let value = serde_json::json!({
            "configClient": [{ "account_selected": 1, "ID": 1 }],
            "accounts": [{ "name": "Prueba", "nota": "ñandú", "ID": 1 }]
        });
        value.as_object().unwrap().clone()
    }

    #[test]
    fn texto_plano_en_desarrollo() {
        let store = temp_store("plano", false);
        assert!(store.load().unwrap().is_empty());
        store.save(&sample()).unwrap();
        let raw = std::fs::read_to_string(store.dir.join(FILE_NAME)).unwrap();
        assert!(raw.starts_with("{\n\t\"configClient\": ["));
        assert!(!store.dir.join(KEY_FILE_NAME).exists());
        assert_eq!(store.load().unwrap(), sample());
        std::fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn cifrado_en_produccion() {
        let store = temp_store("cifrado", true);
        store.save(&sample()).unwrap();
        let key = std::fs::read_to_string(store.dir.join(KEY_FILE_NAME)).unwrap();
        assert_eq!(key.len(), 64);
        let raw = std::fs::read(store.dir.join(FILE_NAME)).unwrap();
        assert_eq!(raw[16], b':');
        assert!(!String::from_utf8_lossy(&raw).contains("Prueba"));
        assert_eq!(store.load().unwrap(), sample());
        // Dos escrituras del mismo contenido no producen el mismo archivo (IV nuevo).
        store.save(&sample()).unwrap();
        assert_ne!(raw, std::fs::read(store.dir.join(FILE_NAME)).unwrap());
        std::fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn un_archivo_ilegible_es_error_y_no_base_vacia() {
        let store = temp_store("ilegible", true);
        store.save(&sample()).unwrap();
        std::fs::write(store.dir.join(KEY_FILE_NAME), "otra-clave").unwrap();
        assert!(store.load().is_err());
        std::fs::remove_dir_all(&store.dir).unwrap();
    }

    /// Un archivo sin cifrar en modo cifrado se lee igual (conf hace lo mismo).
    #[test]
    fn lee_texto_plano_aunque_espere_cifrado() {
        let plain = temp_store("mixto", false);
        plain.save(&sample()).unwrap();
        let store = Store { dir: plain.dir.clone(), encrypted: true };
        assert_eq!(store.load().unwrap(), sample());
        std::fs::remove_dir_all(&store.dir).unwrap();
    }

    /// Escribe una base cifrada en la carpeta indicada, para que la lea la
    /// librería de Electron (tools/cifrado/leer-con-conf.mjs).
    #[test]
    #[ignore = "solo para la verificación cruzada con Node"]
    fn escribir_para_conf() {
        let dir = PathBuf::from(std::env::var("MD_CONF_DIR").expect("definir MD_CONF_DIR"));
        Store { dir, encrypted: true }.save(&sample()).unwrap();
    }

    /// Lee una COPIA de datos reales y muestra solo su forma (tablas, número
    /// de filas y tipo de cada cuenta): nunca nombres, uuids ni tokens.
    #[test]
    #[ignore = "necesita MD_COPIA_DIR con una copia de launcher-data.json y key.txt"]
    fn resumen_de_una_copia() {
        let dir = PathBuf::from(std::env::var("MD_COPIA_DIR").expect("definir MD_COPIA_DIR"));
        let tables = Store { dir, encrypted: true }.load().expect("debe poder leerse");
        for (name, rows) in &tables {
            let rows = rows.as_array().map(Vec::len);
            println!("tabla {name}: {rows:?} filas");
        }
        for account in tables.get("accounts").and_then(Value::as_array).into_iter().flatten() {
            let kind = account.pointer("/meta/type").and_then(Value::as_str).unwrap_or("?");
            let fields: Vec<&String> = account.as_object().map(|o| o.keys().collect()).unwrap_or_default();
            println!("cuenta tipo {kind}, campos: {fields:?}");
        }
    }
}