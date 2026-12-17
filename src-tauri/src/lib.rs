mod db;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Manager, State};

struct Db(Mutex<rusqlite::Connection>);
struct Paths {
    db: PathBuf,
    backups: PathBuf,
}

#[tauri::command]
fn db_load(state: State<Db>) -> Result<Value, String> {
    let c = state.0.lock().map_err(|e| e.to_string())?;
    db::load(&c).map_err(|e| e.to_string())
}

#[tauri::command]
fn db_save(state: State<Db>, data: Value) -> Result<(), String> {
    let mut c = state.0.lock().map_err(|e| e.to_string())?;
    db::save(&mut c, &data).map_err(|e| e.to_string())
}

#[tauri::command]
fn db_info(paths: State<Paths>) -> Value {
    json!({
        "db": paths.db.to_string_lossy(),
        "backups": paths.backups.to_string_lossy()
    })
}

/// خروجی JSON در پوشه‌ی Documents (برای انتقال یا بایگانی)
#[tauri::command]
fn db_export(app: tauri::AppHandle, data: Value) -> Result<String, String> {
    let dir = app.path().document_dir().map_err(|e| e.to_string())?;
    let name = format!("hive-export-{}.json", chrono::Local::now().format("%Y-%m-%d_%H%M"));
    let p = dir.join(name);
    let text = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db_path = dir.join("hive.db");
            let backups = dir.join("backups");
            let conn = db::open(&db_path)?;
            let _ = db::backup_daily(&conn, &backups);
            app.manage(Db(Mutex::new(conn)));
            app.manage(Paths { db: db_path, backups });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![db_load, db_save, db_info, db_export])
        .run(tauri::generate_context!())
        .expect("error while running Hive Workstation");
}
