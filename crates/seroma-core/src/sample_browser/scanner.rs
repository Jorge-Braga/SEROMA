use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::sample_browser::metadata::{extract_sample_metadata, ExtractedMetadata};
use crate::shared::audio_engine::decoder::{decode_audio_file, AudioFormat};
use crate::shared::error::AppResult;
use crate::shared::storage::Storage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub root_path: String,
    pub total_found: usize,
    pub inserted: usize,
    pub updated: usize,
    pub skipped_unchanged: usize,
    pub relocated: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderNode {
    pub path: String,
    pub name: String,
    pub sample_count: usize,
}

#[derive(Debug, Clone)]
struct ScannedFile {
    path: String,
    folder: String,
    file_name: String,
    format: String,
    size_bytes: i64,
    mtime_secs: i64,
    fingerprint: String,
    duration_ms: i64,
    sample_rate: i64,
    channels: i64,
    meta: ExtractedMetadata,
}

/// Fingerprint rapido e nao destrutivo (tamanho + SHA-256 dos primeiros e ultimos 16 KB).
/// Permite reconciliar arquivos movidos externamente sem ler gigabytes inteiros.
pub fn compute_fast_fingerprint(path: &Path) -> AppResult<String> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let mut hasher = Sha256::new();
    hasher.update(len.to_le_bytes());

    const WINDOW: usize = 16 * 1024;
    let mut buf = vec![0u8; WINDOW];
    let n1 = file.read(&mut buf)?;
    hasher.update(&buf[..n1]);

    if len > WINDOW as u64 {
        let tail_start = len.saturating_sub(WINDOW as u64);
        file.seek(SeekFrom::Start(tail_start))?;
        let n2 = file.read(&mut buf)?;
        hasher.update(&buf[..n2]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// Adiciona uma pasta fisica a biblioteca (preservando integralmente os arquivos fisicos).
pub fn add_sample_root(storage: &Storage, root: &Path) -> AppResult<()> {
    let normalized = root.to_string_lossy().to_string();
    let conn = storage.lock_conn()?;
    conn.execute(
        "INSERT OR IGNORE INTO library_roots (env_type, path, added_at) VALUES ('sample_browser', ?1, datetime('now'))",
        params![normalized],
    )?;
    Ok(())
}

pub fn list_sample_roots(storage: &Storage) -> AppResult<Vec<String>> {
    let conn = storage.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT path FROM library_roots WHERE env_type = 'sample_browser' ORDER BY path ASC",
    )?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn remove_sample_root(storage: &Storage, root: &Path) -> AppResult<()> {
    let normalized = root.to_string_lossy().to_string();
    let conn = storage.lock_conn()?;
    conn.execute(
        "DELETE FROM library_roots WHERE env_type = 'sample_browser' AND path = ?1",
        params![normalized],
    )?;
    Ok(())
}

/// Indexa rapidamente apenas os arquivos diretos da pasta selecionada na arvore (depth = 1),
/// permitindo explorar qualquer pasta a partir da raiz instantaneamente sem bloquear na recursao.
pub fn scan_sample_folder_shallow(storage: &Storage, dir: &Path) -> AppResult<ScanReport> {
    scan_sample_folder_with_depth(storage, dir, Some(1), false)
}

/// Indexacao recursiva em paralelo (rayon) + gravacao transacional incremental no SQLite.
/// Arquivos corrompidos sao contabilizados em `errors` sem interromper a indexacao.
pub fn scan_sample_folder(storage: &Storage, root: &Path) -> AppResult<ScanReport> {
    scan_sample_folder_with_depth(storage, root, None, true)
}

fn scan_sample_folder_with_depth(
    storage: &Storage,
    root: &Path,
    max_depth: Option<usize>,
    register_root: bool,
) -> AppResult<ScanReport> {
    if register_root {
        add_sample_root(storage, root)?;
    }

    let walker = match max_depth {
        Some(d) => WalkDir::new(root).max_depth(d).follow_links(false),
        None => WalkDir::new(root).follow_links(false),
    };

    let audio_paths: Vec<PathBuf> = walker
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| AudioFormat::from_extension(p).is_some())
        .collect();

    let total_found = audio_paths.len();

    // Le estado existente para pular arquivos inalterados (mtime + size iguais)
    let existing_meta: std::collections::HashMap<String, (i64, i64)> = {
        let conn = storage.lock_conn()?;
        let mut stmt = conn.prepare("SELECT path, size_bytes, mtime_secs FROM samples")?;
        let mut map = std::collections::HashMap::new();
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows.flatten() {
            map.insert(row.0, (row.1, row.2));
        }
        map
    };

    enum PrepOutcome {
        Unchanged,
        Ready(Box<ScannedFile>),
        Failed,
    }

    let prepared: Vec<PrepOutcome> = audio_paths
        .par_iter()
        .map(|path| {
            let meta = match std::fs::metadata(path) {
                Ok(m) => m,
                Err(_) => return PrepOutcome::Failed,
            };
            let size_bytes = meta.len() as i64;
            let mtime_secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let path_str = path.to_string_lossy().to_string();
            if let Some(&(prev_size, prev_mtime)) = existing_meta.get(&path_str) {
                if prev_size == size_bytes && prev_mtime == mtime_secs {
                    return PrepOutcome::Unchanged;
                }
            }

            let fingerprint = match compute_fast_fingerprint(path) {
                Ok(fp) => fp,
                Err(_) => return PrepOutcome::Failed,
            };

            let format = AudioFormat::from_extension(path)
                .map(|f| f.label().to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());

            let (duration_ms, sample_rate, channels) = match decode_audio_file(path) {
                Ok(dec) => (
                    dec.duration_ms as i64,
                    dec.sample_rate as i64,
                    dec.channels as i64,
                ),
                // Formatos comprimidos ou cabecalhos nao decodificados ainda entram no indice com duracao 0
                Err(_) => (0, 0, 0),
            };

            let folder = path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let extracted = extract_sample_metadata(path);

            PrepOutcome::Ready(Box::new(ScannedFile {
                path: path_str,
                folder,
                file_name,
                format,
                size_bytes,
                mtime_secs,
                fingerprint,
                duration_ms,
                sample_rate,
                channels,
                meta: extracted,
            }))
        })
        .collect();

    let mut report = ScanReport {
        root_path: root.to_string_lossy().to_string(),
        total_found,
        inserted: 0,
        updated: 0,
        skipped_unchanged: 0,
        relocated: 0,
        errors: 0,
    };

    let mut conn = storage.lock_conn()?;
    let tx = conn.transaction()?;

    for outcome in prepared {
        match outcome {
            PrepOutcome::Unchanged => report.skipped_unchanged += 1,
            PrepOutcome::Failed => report.errors += 1,
            PrepOutcome::Ready(file) => {
                let exists_by_path: Option<i64> = tx
                    .query_row(
                        "SELECT id FROM samples WHERE path = ?1",
                        params![file.path],
                        |r| r.get(0),
                    )
                    .optional()?;

                if let Some(id) = exists_by_path {
                    tx.execute(
                        "
                        UPDATE samples
                        SET folder = ?2, file_name = ?3, format = ?4, size_bytes = ?5,
                            mtime_secs = ?6, fingerprint = ?7, duration_ms = ?8,
                            sample_rate = ?9, channels = ?10, indexed_at = datetime('now')
                        WHERE id = ?1
                        ",
                        params![
                            id,
                            file.folder,
                            file.file_name,
                            file.format,
                            file.size_bytes,
                            file.mtime_secs,
                            file.fingerprint,
                            file.duration_ms,
                            file.sample_rate,
                            file.channels
                        ],
                    )?;
                    report.updated += 1;
                    continue;
                }

                // Reconciliacao: arquivo movido externamente com mesmo fingerprint cujo caminho antigo sumiu
                let orphan_by_fp: Option<(i64, String)> = tx
                    .query_row(
                        "SELECT id, path FROM samples WHERE fingerprint = ?1 LIMIT 1",
                        params![file.fingerprint],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;

                if let Some((orphan_id, old_path)) = orphan_by_fp {
                    if !Path::new(&old_path).exists() {
                        tx.execute(
                            "
                            UPDATE samples
                            SET path = ?2, folder = ?3, file_name = ?4, size_bytes = ?5,
                                mtime_secs = ?6, indexed_at = datetime('now')
                            WHERE id = ?1
                            ",
                            params![
                                orphan_id,
                                file.path,
                                file.folder,
                                file.file_name,
                                file.size_bytes,
                                file.mtime_secs
                            ],
                        )?;
                        tx.execute(
                            "UPDATE favorites SET item_path = ?2 WHERE env_type = 'sample_browser' AND item_path = ?1",
                            params![old_path, file.path],
                        )?;
                        report.relocated += 1;
                        continue;
                    }
                }

                tx.execute(
                    "
                    INSERT INTO samples (
                        path, folder, file_name, format, size_bytes, mtime_secs,
                        fingerprint, duration_ms, sample_rate, channels,
                        bpm, musical_key, genre, subgenre, instrument, sample_type,
                        indexed_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, datetime('now'))
                    ",
                    params![
                        file.path,
                        file.folder,
                        file.file_name,
                        file.format,
                        file.size_bytes,
                        file.mtime_secs,
                        file.fingerprint,
                        file.duration_ms,
                        file.sample_rate,
                        file.channels,
                        file.meta.bpm,
                        file.meta.musical_key,
                        file.meta.genre,
                        file.meta.subgenre,
                        file.meta.instrument,
                        file.meta.sample_type
                    ],
                )?;
                report.inserted += 1;
            }
        }
    }

    tx.commit()?;
    Ok(report)
}

/// Retorna a lista de pastas fisicas indexadas com contagem de samples.
pub fn list_physical_folders(storage: &Storage) -> AppResult<Vec<FolderNode>> {
    let conn = storage.lock_conn()?;
    let mut stmt = conn.prepare(
        "SELECT folder, COUNT(*) FROM samples GROUP BY folder ORDER BY folder ASC",
    )?;
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    for row in rows {
        let (folder, count) = row?;
        if seen.insert(folder.clone()) {
            let name = Path::new(&folder)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| folder.clone());
            out.push(FolderNode {
                path: folder,
                name,
                sample_count: count as usize,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_browser::waveform::{get_or_compute_waveform, MINI_WAVEFORM_BUCKETS};
    use crate::shared::audio_engine::decoder::encode_wav_pcm16;
    use tempfile::tempdir;

    #[test]
    fn scans_subfolders_reuses_waveform_cache_and_reconciles_moved_files() {
        let dir = tempdir().expect("tempdir");
        let db = dir.path().join("seroma.db");
        let storage = Storage::open(&db).expect("storage");

        let lib = dir.path().join("Samples");
        let kicks = lib.join("Drums").join("Kicks");
        let bass = lib.join("Bass");
        std::fs::create_dir_all(&kicks).expect("kicks dir");
        std::fs::create_dir_all(&bass).expect("bass dir");

        let wav1 = encode_wav_pcm16(&vec![0.4f32; 4410], 44_100, 1);
        let wav2 = encode_wav_pcm16(&vec![-0.3f32; 8820], 44_100, 1);
        let p1 = kicks.join("Funk_Kick_120bpm.wav");
        let p2 = bass.join("Tim_Bass_Am_118bpm.wav");
        std::fs::write(&p1, &wav1).expect("write p1");
        std::fs::write(&p2, &wav2).expect("write p2");
        // Arquivo nao-audio deve ser ignorado
        std::fs::write(lib.join("readme.txt"), b"ignore").expect("write txt");

        let r1 = scan_sample_folder(&storage, &lib).expect("first scan");
        assert_eq!(r1.total_found, 2);
        assert_eq!(r1.inserted, 2);
        assert_eq!(r1.errors, 0);

        // Segunda varredura deve pular arquivos inalterados
        let r2 = scan_sample_folder(&storage, &lib).expect("second scan");
        assert_eq!(r2.skipped_unchanged, 2);
        assert_eq!(r2.inserted, 0);

        // Cache de waveform
        let (sid, fp): (i64, String) = {
            let conn = storage.lock_conn().expect("lock");
            conn.query_row(
                "SELECT id, fingerprint FROM samples WHERE file_name = 'Funk_Kick_120bpm.wav'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("query sample")
        };
        let wf1 = get_or_compute_waveform(&storage, sid, &p1, &fp, MINI_WAVEFORM_BUCKETS)
            .expect("wf1");
        assert!(!wf1.from_cache);
        let wf2 = get_or_compute_waveform(&storage, sid, &p1, &fp, MINI_WAVEFORM_BUCKETS)
            .expect("wf2");
        assert!(wf2.from_cache);
        assert_eq!(wf1.peaks, wf2.peaks);

        // Mover arquivo externamente e reescanear deve reconciliar mantendo o mesmo id
        let moved_p1 = bass.join("Funk_Kick_120bpm.wav");
        std::fs::rename(&p1, &moved_p1).expect("move externally");
        let r3 = scan_sample_folder(&storage, &lib).expect("third scan");
        assert_eq!(r3.relocated, 1);

        let new_id: i64 = {
            let conn = storage.lock_conn().expect("lock");
            conn.query_row(
                "SELECT id FROM samples WHERE path = ?1",
                params![moved_p1.to_string_lossy().to_string()],
                |r| r.get(0),
            )
            .expect("relocated id")
        };
        assert_eq!(new_id, sid);

        // Verifica que os bytes dos arquivos originais jamais foram modificados
        assert_eq!(std::fs::read(&moved_p1).expect("read p1"), wav1);
        assert_eq!(std::fs::read(&p2).expect("read p2"), wav2);
    }
}
