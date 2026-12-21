use std::path::Path;

use rusqlite::params;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::shared::error::AppResult;
use crate::shared::storage::Storage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MidiLibraryEntry {
    pub path: String,
    pub folder: String,
    pub file_name: String,
    pub root_name: String,
    pub version_number: Option<u32>,
    pub is_original: bool,
}

pub fn add_midi_root(storage: &Storage, root: &Path) -> AppResult<()> {
    let normalized = root.to_string_lossy().to_string();
    let conn = storage.lock_conn()?;
    conn.execute(
        "INSERT OR IGNORE INTO library_roots (env_type, path, added_at) VALUES ('midi_explorer', ?1, datetime('now'))",
        params![normalized],
    )?;
    Ok(())
}

pub fn list_midi_roots(storage: &Storage) -> AppResult<Vec<String>> {
    let conn = storage.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT path FROM library_roots WHERE env_type = 'midi_explorer' ORDER BY path ASC",
    )?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn is_midi_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            let l = e.to_ascii_lowercase();
            l == "mid" || l == "midi"
        })
        .unwrap_or(false)
}

pub fn remove_midi_root(storage: &Storage, root: &Path) -> AppResult<()> {
    let normalized = root.to_string_lossy().to_string();
    let conn = storage.lock_conn()?;
    conn.execute(
        "DELETE FROM library_roots WHERE env_type = 'midi_explorer' AND path = ?1",
        params![normalized],
    )?;
    Ok(())
}

pub fn scan_midi_paths_shallow(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<std::path::PathBuf> = WalkDir::new(dir)
        .max_depth(1)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| is_midi_file(p))
        .collect();
    paths.sort();
    paths
}

pub fn scan_midi_paths(root: &Path) -> Vec<std::path::PathBuf> {
    let mut paths: Vec<std::path::PathBuf> = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| is_midi_file(p))
        .collect();
    paths.sort();
    paths
}
