use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{params, types::Value};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::midi_explorer::versioning::{
    group_midi_versions, parse_midi_version_identity, MidiVersionGroup,
};
use crate::shared::error::AppResult;
use crate::shared::music_tags::{infer_bpm_and_key_from_path, key_match_variants};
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MidiQueryFilter {
    pub search: Option<String>,
    pub folder_prefix: Option<String>,
    pub bpm_min: Option<f64>,
    pub bpm_max: Option<f64>,
    pub musical_key: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MidiIndexReport {
    pub root_path: String,
    pub total_found: usize,
    pub indexed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MidiQueryResult {
    pub total_matched: usize,
    pub total_indexed: usize,
    pub groups: Vec<MidiVersionGroup>,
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

pub fn scan_midi_paths_shallow(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = WalkDir::new(dir)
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

pub fn scan_midi_paths(root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = WalkDir::new(root)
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

/// Indexa um unico arquivo MIDI no banco SQLite (ex.: apos salvar nova versao editada).
pub fn upsert_single_midi_file(storage: &Storage, path: &Path) -> AppResult<()> {
    if !is_midi_file(path) {
        return Ok(());
    }
    let path_str = path.to_string_lossy().to_string();
    let folder = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let id = parse_midi_version_identity(path);
    let (bpm, musical_key) = infer_bpm_and_key_from_path(path);
    let mtime_secs = path
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let conn = storage.lock_conn()?;
    conn.execute(
        "
        INSERT INTO midi_files (path, folder, file_name, root_name, bpm, musical_key, mtime_secs, indexed_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))
        ON CONFLICT(path) DO UPDATE SET
            folder = excluded.folder,
            file_name = excluded.file_name,
            root_name = excluded.root_name,
            bpm = excluded.bpm,
            musical_key = excluded.musical_key,
            mtime_secs = excluded.mtime_secs,
            indexed_at = excluded.indexed_at
        ",
        params![
            path_str,
            folder,
            file_name,
            id.root_name,
            bpm,
            musical_key,
            mtime_secs
        ],
    )?;
    Ok(())
}

/// Indexa arquivos MIDI de uma pasta (rasa ou recursiva) no SQLite em lotes transacionais,
/// preservando integralmente os arquivos fisicos e permitindo suporte a multiplos HDs/raizes.
pub fn index_midi_folder(
    storage: &Storage,
    root: &Path,
    recursive: bool,
) -> AppResult<MidiIndexReport> {
    if recursive {
        add_midi_root(storage, root)?;
    }

    let walker = if recursive {
        WalkDir::new(root).follow_links(false)
    } else {
        WalkDir::new(root).max_depth(1).follow_links(false)
    };

    let mut total_found = 0usize;
    let mut indexed = 0usize;

    struct MidiIndexRow {
        path: String,
        folder: String,
        file_name: String,
        root_name: String,
        bpm: Option<f64>,
        musical_key: Option<String>,
        mtime_secs: i64,
    }

    // Coleta em memoria apenas os metadados de caminho (sem abrir o binario do .mid),
    // depois grava em lotes transacionais no SQLite para altissima velocidade.
    const BATCH_SIZE: usize = 2000;
    let mut batch: Vec<MidiIndexRow> = Vec::with_capacity(BATCH_SIZE);

    let flush_batch = |storage: &Storage, rows: &mut Vec<MidiIndexRow>| -> AppResult<usize> {
        if rows.is_empty() {
            return Ok(0);
        }
        let mut conn = storage.lock_conn()?;
        let tx = conn.transaction()?;
        let mut count = 0usize;
        {
            let mut stmt = tx.prepare_cached(
                "
                INSERT INTO midi_files (path, folder, file_name, root_name, bpm, musical_key, mtime_secs, indexed_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))
                ON CONFLICT(path) DO UPDATE SET
                    folder = excluded.folder,
                    file_name = excluded.file_name,
                    root_name = excluded.root_name,
                    bpm = excluded.bpm,
                    musical_key = excluded.musical_key,
                    mtime_secs = excluded.mtime_secs,
                    indexed_at = excluded.indexed_at
                WHERE midi_files.mtime_secs != excluded.mtime_secs
                   OR midi_files.bpm IS NOT excluded.bpm
                   OR midi_files.musical_key IS NOT excluded.musical_key
                ",
            )?;
            for row in rows.drain(..) {
                let changed = stmt.execute(params![
                    row.path,
                    row.folder,
                    row.file_name,
                    row.root_name,
                    row.bpm,
                    row.musical_key,
                    row.mtime_secs
                ])?;
                count += changed;
            }
        }
        tx.commit()?;
        Ok(count)
    };

    for entry in walker.into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path();
        if !is_midi_file(p) {
            continue;
        }
        total_found += 1;

        let path_str = p.to_string_lossy().to_string();
        let folder = p
            .parent()
            .map(|parent| parent.to_string_lossy().to_string())
            .unwrap_or_default();
        let file_name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = parse_midi_version_identity(p);
        let (bpm, musical_key) = infer_bpm_and_key_from_path(p);
        let mtime_secs = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        batch.push(MidiIndexRow {
            path: path_str,
            folder,
            file_name,
            root_name: id.root_name,
            bpm,
            musical_key,
            mtime_secs,
        });

        if batch.len() >= BATCH_SIZE {
            indexed += flush_batch(storage, &mut batch)?;
        }
    }

    if !batch.is_empty() {
        indexed += flush_batch(storage, &mut batch)?;
    }

    Ok(MidiIndexReport {
        root_path: root.to_string_lossy().to_string(),
        total_found,
        indexed,
    })
}

/// Consulta ultrarrapida na biblioteca MIDI indexada no SQLite (FTS5 + BPM + Grade de 24 Tons + pasta).
pub fn query_indexed_midis(
    storage: &Storage,
    filter: &MidiQueryFilter,
) -> AppResult<MidiQueryResult> {
    let conn = storage.lock_conn()?;
    let total_indexed: usize = conn
        .query_row("SELECT COUNT(*) FROM midi_files", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as usize;

    let mut conditions: Vec<String> = Vec::new();
    let mut values: Vec<Value> = Vec::new();

    if let Some(q) = filter.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(fts_query) = build_midi_fts_query(q) {
            conditions.push(
                "m.id IN (SELECT rowid FROM midi_files_fts WHERE midi_files_fts MATCH ?)".into(),
            );
            values.push(Value::Text(fts_query));
        } else {
            conditions.push("LOWER(m.file_name) LIKE LOWER(?)".into());
            values.push(Value::Text(format!("%{q}%")));
        }
    }

    if let Some(folder) = filter.folder_prefix.as_deref().filter(|s| !s.is_empty()) {
        let clean = folder.trim_end_matches(['\\', '/']);
        conditions.push("(m.folder = ? OR m.folder LIKE ?)".into());
        values.push(Value::Text(clean.to_string()));
        let sep = if folder.contains('/') && !folder.contains('\\') {
            "/"
        } else {
            "\\"
        };
        values.push(Value::Text(format!("{clean}{sep}%")));
    }

    if let Some(min_bpm) = filter.bpm_min {
        conditions.push("m.bpm >= ?".into());
        values.push(Value::Real(min_bpm));
    }

    if let Some(max_bpm) = filter.bpm_max {
        conditions.push("m.bpm <= ?".into());
        values.push(Value::Real(max_bpm));
    }

    if let Some(key) = filter.musical_key.as_deref().filter(|s| !s.is_empty()) {
        let variants = key_match_variants(key);
        let placeholders = vec!["?"; variants.len()].join(", ");
        conditions.push(format!(
            "REPLACE(LOWER(COALESCE(m.musical_key, '')), ' ', '') IN ({placeholders})"
        ));
        for v in variants {
            values.push(Value::Text(v));
        }
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", conditions.join(" AND "))
    };

    let count_sql = format!("SELECT COUNT(*) FROM midi_files m{where_clause}");
    let total_matched: usize = conn
        .query_row(
            &count_sql,
            rusqlite::params_from_iter(values.iter()),
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        .max(0) as usize;

    let limit = filter.limit.unwrap_or(200).clamp(1, 2000) as i64;
    let offset = filter.offset.unwrap_or(0) as i64;

    let mut page_values = values;
    page_values.push(Value::Integer(limit));
    page_values.push(Value::Integer(offset));

    let select_sql = format!(
        "SELECT m.path FROM midi_files m{where_clause} ORDER BY m.file_name COLLATE NOCASE ASC LIMIT ? OFFSET ?"
    );

    let mut stmt = conn.prepare(&select_sql)?;
    let paths: Vec<PathBuf> = stmt
        .query_map(rusqlite::params_from_iter(page_values.iter()), |row| {
            let p: String = row.get(0)?;
            Ok(PathBuf::from(p))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let groups = group_midi_versions(&paths);

    Ok(MidiQueryResult {
        total_matched,
        total_indexed,
        groups,
    })
}

fn build_midi_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|tok| {
            tok.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '#')
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn indexes_midi_folders_into_sqlite_and_queries_by_fts_bpm_and_key() {
        let dir = tempdir().expect("tempdir");
        let storage = Storage::open(&dir.path().join("seroma.db")).expect("db");

        let hd1 = dir.path().join("HD_B").join("Drums");
        let hd2 = dir.path().join("HD_D").join("Chords");
        fs::create_dir_all(&hd1).expect("hd1");
        fs::create_dir_all(&hd2).expect("hd2");

        fs::write(hd1.join("Funk_Groove_118_Fm.mid"), b"MThd").expect("m1");
        fs::write(hd1.join("House_Beat_126_C#min.mid"), b"MThd").expect("m2");
        fs::write(hd2.join("Soul_Chords_96_Dbm.mid"), b"MThd").expect("m3");
        fs::write(hd2.join("Jazz_Loop_120_C.mid"), b"MThd").expect("m4");

        let r1 = index_midi_folder(&storage, &hd1, true).expect("idx hd1");
        let r2 = index_midi_folder(&storage, &hd2, true).expect("idx hd2");
        assert_eq!(r1.total_found, 2);
        assert_eq!(r2.total_found, 2);

        // Segunda indexacao nao duplica nada
        let r1_again = index_midi_folder(&storage, &hd1, true).expect("reidx hd1");
        assert_eq!(r1_again.indexed, 0);

        // Consulta global em multiplos HDs por tonalidade C#m (deve casar C#min e enarmonico Dbm!)
        let csharp_minor = query_indexed_midis(
            &storage,
            &MidiQueryFilter {
                musical_key: Some("C#m".into()),
                ..Default::default()
            },
        )
        .expect("query c#m");
        assert_eq!(csharp_minor.total_indexed, 4);
        assert_eq!(csharp_minor.total_matched, 2);

        // Consulta combinada BPM + busca FTS5 + pasta especifica
        let funk = query_indexed_midis(
            &storage,
            &MidiQueryFilter {
                search: Some("Funk".into()),
                folder_prefix: Some(hd1.to_string_lossy().to_string()),
                bpm_min: Some(110.0),
                bpm_max: Some(122.0),
                ..Default::default()
            },
        )
        .expect("query funk");
        assert_eq!(funk.total_matched, 1);
        assert_eq!(funk.groups[0].items[0].file_name, "Funk_Groove_118_Fm.mid");
    }
}
