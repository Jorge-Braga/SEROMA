pub mod migrations;
pub mod session_repo;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use crate::shared::contracts::SessionState;
use crate::shared::error::{AppError, AppResult};

pub struct Storage {
    conn: Mutex<Connection>,
    db_path: PathBuf,
    schema_version: i64,
}

impl Storage {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;

        let schema_version = migrations::run_migrations(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            db_path: db_path.to_path_buf(),
            schema_version,
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn schema_version(&self) -> i64 {
        self.schema_version
    }

    pub fn lock_conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Internal("Falha ao adquirir lock do SQLite".into()))
    }

    pub fn journal_mode(&self) -> AppResult<String> {
        let conn = self.lock_conn()?;
        let mode: String = conn.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
        Ok(mode)
    }

    pub fn load_session(&self) -> AppResult<SessionState> {
        let conn = self.lock_conn()?;
        session_repo::load_session(&conn)
    }

    pub fn save_session(&self, state: &SessionState) -> AppResult<()> {
        let conn = self.lock_conn()?;
        session_repo::save_session(&conn, state)
    }

    /// Cria um backup consistente do SQLite (compativel com WAL via VACUUM INTO)
    /// mantendo no maximo `max_keep` copias recentes (protecao contra perda de dados).
    pub fn create_safe_backup(&self, backup_dir: &Path, max_keep: usize) -> AppResult<PathBuf> {
        std::fs::create_dir_all(backup_dir)?;
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S_%3f");
        let target = backup_dir.join(format!("seroma_backup_{stamp}.db"));
        let escaped = target.to_string_lossy().replace('\'', "''");

        {
            let conn = self.lock_conn()?;
            conn.execute_batch(&format!("VACUUM INTO '{escaped}';"))?;
        }

        if max_keep > 0 {
            let mut backups: Vec<PathBuf> = std::fs::read_dir(backup_dir)?
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("seroma_backup_") && n.ends_with(".db"))
                        .unwrap_or(false)
                })
                .collect();
            backups.sort();
            while backups.len() > max_keep {
                if let Some(oldest) = backups.first().cloned() {
                    let _ = std::fs::remove_file(oldest);
                    backups.remove(0);
                }
            }
        }

        Ok(target)
    }

    /// Backup inteligente de inicializacao:
    /// - Nunca duplica bancos gigantes (> 32 MB, ex.: 1M de MIDIs indexados) para nao travar o boot nem lotar o SSD;
    /// - Roda no maximo 1 vez a cada 24h;
    /// - Deve ser chamado em thread de segundo plano apos abrir a janela.
    pub fn create_smart_boot_backup(
        &self,
        backup_dir: &Path,
        max_keep: usize,
    ) -> AppResult<Option<PathBuf>> {
        const MAX_AUTO_BACKUP_BYTES: u64 = 32 * 1024 * 1024;
        if let Ok(meta) = std::fs::metadata(&self.db_path) {
            if meta.len() > MAX_AUTO_BACKUP_BYTES {
                return Ok(None);
            }
        }

        if let Ok(rd) = std::fs::read_dir(backup_dir) {
            let now = std::time::SystemTime::now();
            for entry in rd.flatten() {
                let p = entry.path();
                let is_bkp = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("seroma_backup_") && n.ends_with(".db"))
                    .unwrap_or(false);
                if !is_bkp {
                    continue;
                }
                if let Ok(Ok(age)) = entry.metadata().and_then(|m| m.modified()).map(|t| now.duration_since(t)) {
                    if age.as_secs() < 24 * 60 * 60 {
                        return Ok(None);
                    }
                }
            }
        }

        self.create_safe_backup(backup_dir, max_keep).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::contracts::EnvironmentId;
    use tempfile::tempdir;

    #[test]
    fn migration_v001_is_idempotent_and_enables_wal() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("seroma.db");

        let storage = Storage::open(&db_path).expect("open storage");
        assert_eq!(storage.schema_version(), migrations::LATEST_SCHEMA_VERSION);
        assert_eq!(
            storage.journal_mode().expect("journal mode").to_lowercase(),
            "wal"
        );
        drop(storage);

        let reopened = Storage::open(&db_path).expect("reopen storage");
        assert_eq!(reopened.schema_version(), migrations::LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn session_loads_default_and_persists_sanitized_state() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("seroma.db");
        let storage = Storage::open(&db_path).expect("open storage");

        let initial = storage.load_session().expect("load default session");
        assert_eq!(initial, SessionState::default());

        let updated = SessionState {
            active_environment: EnvironmentId::MidiExplorer,
            sample_sidebar_width: 340,
            sample_inspector_height: 240,
            midi_sidebar_width: 999,
            last_sample_folder: Some("C:\\Samples".to_string()),
            last_midi_folder: Some("C:\\MIDI".to_string()),
            midi_group_versions: true,
            language: "en".to_string(),
        };
        storage.save_session(&updated).expect("save session");

        let reloaded = storage.load_session().expect("reload session");
        assert_eq!(reloaded.active_environment, EnvironmentId::MidiExplorer);
        assert_eq!(reloaded.sample_sidebar_width, 340);
        assert_eq!(reloaded.sample_inspector_height, 240);
        assert_eq!(reloaded.midi_sidebar_width, 520);
        assert!(reloaded.midi_group_versions);
        assert_eq!(reloaded.language, "en");
    }
}
