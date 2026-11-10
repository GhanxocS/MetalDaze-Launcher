//! Base de datos local (docs/api-contract.md, sección 3).
//!
//! Mismo esquema que `electron-store` en src/assets/js/utils/database.js:
//! archivo `<userData>/launcher-data.json`, una clave por tabla, cada tabla es
//! un arreglo de objetos con campo `ID`.
//!
//! SOLO DESARROLLO por ahora: sin cifrado, igual que Electron con
//! `NODE_ENV=dev`. En builds de producción todos los comandos responden
//! NOT_IMPLEMENTED hasta que la Fase 2 replique el cifrado de electron-store
//! (clave en `key.txt`); así una build de prueba no puede leer mal ni pisar
//! los datos reales de un jugador.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};
use tauri::{AppHandle, State};

use crate::error::{ApiError, ApiResult};
use crate::paths;

const FILE_NAME: &str = "launcher-data.json";

/// Serializa el ciclo leer → modificar → escribir: la UI lanza varias
/// operaciones sin esperar a que termine la anterior.
#[derive(Default)]
pub struct DbLock(Mutex<()>);

type Tables = Map<String, Value>;

fn ensure_available() -> ApiResult<()> {
    if cfg!(debug_assertions) {
        Ok(())
    } else {
        Err(ApiError::not_implemented(
            "api.db",
            "Fase 2: falta replicar el cifrado de electron-store",
        ))
    }
}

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

fn file_path(app: &AppHandle) -> ApiResult<PathBuf> {
    Ok(paths::user_data_dir(app)?.join(FILE_NAME))
}

fn load(app: &AppHandle) -> ApiResult<Tables> {
    let path = file_path(app)?;
    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Value>(&text)? {
            Value::Object(tables) => Ok(tables),
            _ => Err(ApiError::io(format!("{FILE_NAME} no contiene un objeto JSON"))),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Tables::new()),
        Err(err) => Err(err.into()),
    }
}

/// Escritura atómica (archivo temporal + renombrado) con el mismo formato que
/// electron-store: JSON indentado con tabuladores.
fn save(app: &AppHandle, tables: &Tables) -> ApiResult<()> {
    let path = file_path(app)?;
    let mut bytes = Vec::new();
    let mut serializer = Serializer::with_formatter(&mut bytes, PrettyFormatter::with_indent(b"\t"));
    tables.serialize(&mut serializer)?;

    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(&temp, &path)?;
    Ok(())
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
    ensure_available()?;
    validate_table(&table)?;
    let mut row = require_object(data)?;

    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let mut tables = load(&app)?;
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
    save(&app, &tables)?;
    Ok(row)
}

/// Devuelve la fila con ese `ID`, o `null` si no existe.
#[tauri::command]
pub async fn db_read(app: AppHandle, lock: State<'_, DbLock>, table: String, key: Value) -> ApiResult<Option<Value>> {
    ensure_available()?;
    validate_table(&table)?;
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let tables = load(&app)?;
    Ok(rows(&tables, &table).into_iter().find(|row| id_matches(row, &key)))
}

#[tauri::command]
pub async fn db_read_all(app: AppHandle, lock: State<'_, DbLock>, table: String) -> ApiResult<Vec<Value>> {
    ensure_available()?;
    validate_table(&table)?;
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let tables = load(&app)?;
    Ok(rows(&tables, &table))
}

/// Reemplaza la fila con ese `ID`; si no existe, la agrega.
#[tauri::command]
pub async fn db_update(app: AppHandle, lock: State<'_, DbLock>, table: String, data: Value, key: Value) -> ApiResult<()> {
    ensure_available()?;
    validate_table(&table)?;
    let mut row = require_object(data)?;
    row.insert("ID".into(), key.clone());
    let row = Value::Object(row);

    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let mut tables = load(&app)?;
    let mut table_rows = rows(&tables, &table);
    match table_rows.iter().position(|item| id_matches(item, &key)) {
        Some(index) => table_rows[index] = row,
        None => table_rows.push(row),
    }
    tables.insert(table, Value::Array(table_rows));
    save(&app, &tables)
}

#[tauri::command]
pub async fn db_delete(app: AppHandle, lock: State<'_, DbLock>, table: String, key: Value) -> ApiResult<()> {
    ensure_available()?;
    validate_table(&table)?;
    let _guard = lock.0.lock().map_err(|_| ApiError::io("base de datos bloqueada"))?;
    let mut tables = load(&app)?;
    let mut table_rows = rows(&tables, &table);
    table_rows.retain(|item| !id_matches(item, &key));
    tables.insert(table, Value::Array(table_rows));
    save(&app, &tables)
}
