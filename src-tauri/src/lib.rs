use std::path::PathBuf;

use seroma_core::shared::contracts::{BootstrapInfo, ModuleStatus, SessionState};
use seroma_core::shared::error::AppResult;
use seroma_core::shared::storage::Storage;
use tauri::{Manager, State};

pub struct AppState {
    pub storage: Storage,
}

#[tauri::command]
fn app_get_bootstrap_info(state: State<'_, AppState>) -> BootstrapInfo {
    seroma_core::build_bootstrap_info(state.storage.schema_version())
}

#[tauri::command]
fn session_get_state(state: State<'_, AppState>) -> AppResult<SessionState> {
    state.storage.load_session()
}

#[tauri::command]
fn session_save_state(state: State<'_, AppState>, session: SessionState) -> AppResult<()> {
    state.storage.save_session(&session)
}

#[tauri::command]
fn sample_browser_get_status() -> ModuleStatus {
    seroma_core::sample_browser::build_status()
}

#[tauri::command]
fn midi_explorer_get_status() -> ModuleStatus {
    seroma_core::midi_explorer::build_status()
}

fn resolve_db_path(app: &tauri::AppHandle) -> PathBuf {
    match app.path().app_data_dir() {
        Ok(dir) => dir.join("seroma.db"),
        Err(_) => PathBuf::from(".seroma-dev").join("seroma.db"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let db_path = resolve_db_path(app.handle());
            let storage = Storage::open(&db_path)?;
            app.manage(AppState { storage });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_get_bootstrap_info,
            session_get_state,
            session_save_state,
            sample_browser_get_status,
            midi_explorer_get_status,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar aplicacao SEROMA");
}
