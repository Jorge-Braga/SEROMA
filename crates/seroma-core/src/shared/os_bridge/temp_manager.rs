use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::shared::error::AppResult;

const SESSION_PREFIX: &str = "seroma-session-";

/// Gerencia arquivos temporarios de exportacao (ex.: MIDI arrastado antes de salvar - DEC-02).
/// Arquivos gerados permanecem vivos durante toda a sessao para compatibilidade com DAWs
/// que leem o drop com leve atraso, e sao higienizados apenas no encerramento controlado.
pub struct SessionTempManager {
    session_dir: PathBuf,
}

impl SessionTempManager {
    pub fn new_in(base_temp: &Path) -> AppResult<Self> {
        let session_dir = base_temp.join(format!("{SESSION_PREFIX}{}", Uuid::new_v4()));
        fs::create_dir_all(&session_dir)?;
        Ok(Self { session_dir })
    }

    pub fn new_system() -> AppResult<Self> {
        let base = std::env::temp_dir();
        Self::new_in(&base)
    }

    pub fn session_dir(&self) -> &Path {
        &self.session_dir
    }

    /// Cria um arquivo temporario com nome amigavel (ex.: "Progressao edit.mid")
    /// dentro de um subdiretorio unico para evitar colisoes sem poluir o nome visivel na DAW.
    pub fn stage_export_file(&self, friendly_file_name: &str, bytes: &[u8]) -> AppResult<PathBuf> {
        let clean_name = sanitize_filename(friendly_file_name);
        let slot_dir = self.session_dir.join(Uuid::new_v4().to_string());
        fs::create_dir_all(&slot_dir)?;
        let path = slot_dir.join(clean_name);
        fs::write(&path, bytes)?;
        Ok(path)
    }

    /// Limpa o diretorio da sessao atual (chamar no encerramento limpo do aplicativo).
    pub fn cleanup(&self) -> AppResult<()> {
        if self.session_dir.exists() {
            fs::remove_dir_all(&self.session_dir)?;
        }
        Ok(())
    }

    /// Remove diretorios temporarios orfaos de sessoes anteriores.
    pub fn cleanup_stale_sessions(base_temp: &Path, keep_dir: Option<&Path>) -> usize {
        let mut removed = 0usize;
        if let Ok(entries) = fs::read_dir(base_temp) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(keep) = keep_dir {
                    if path == keep {
                        continue;
                    }
                }
                let name_matches = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(SESSION_PREFIX))
                    .unwrap_or(false);
                if name_matches && path.is_dir() && fs::remove_dir_all(&path).is_ok() {
                    removed += 1;
                }
            }
        }
        removed
    }
}

fn sanitize_filename(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "seroma_export.mid".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn stages_friendly_midi_export_and_cleans_stale_sessions() {
        let root = tempdir().expect("tempdir");
        let old_session = SessionTempManager::new_in(root.path()).expect("old");
        let stale_file = old_session
            .stage_export_file("Progressao edit.mid", b"MThd")
            .expect("stage");
        assert!(stale_file.exists());
        assert_eq!(
            stale_file.file_name().and_then(|n| n.to_str()),
            Some("Progressao edit.mid")
        );

        let current = SessionTempManager::new_in(root.path()).expect("current");
        let active_file = current
            .stage_export_file("TimMaiaGroove.mid", b"MThd")
            .expect("stage current");

        let removed =
            SessionTempManager::cleanup_stale_sessions(root.path(), Some(current.session_dir()));
        assert_eq!(removed, 1);
        assert!(!stale_file.exists());
        assert!(active_file.exists());

        current.cleanup().expect("cleanup current");
        assert!(!active_file.exists());
    }
}
