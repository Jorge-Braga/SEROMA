use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FsEntryKind {
    Drive,
    QuickAccess,
    PinnedRoot,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FsEntry {
    pub path: String,
    pub name: String,
    pub kind: FsEntryKind,
    pub has_children: bool,
}

/// Lista as raizes fisicas do sistema (unidades de disco no Windows como C:\, D:\...)
/// e pastas rapidas do usuario (Musicas, Documentos, Desktop, Downloads).
pub fn list_system_roots() -> Vec<FsEntry> {
    let mut entries = Vec::new();

    #[cfg(windows)]
    {
        for letter in b'A'..=b'Z' {
            let root = format!("{}:\\", letter as char);
            let p = Path::new(&root);
            if p.exists() && p.is_dir() {
                entries.push(FsEntry {
                    path: root.clone(),
                    name: format!("Disco ({}:)", letter as char),
                    kind: FsEntryKind::Drive,
                    has_children: true,
                });
            }
        }
    }

    #[cfg(not(windows))]
    {
        entries.push(FsEntry {
            path: "/".to_string(),
            name: "Raiz (/)".to_string(),
            kind: FsEntryKind::Drive,
            has_children: true,
        });
    }

    if let Some(home) = user_home_dir() {
        let quick = [
            ("Música", "Music"),
            ("Documentos", "Documents"),
            ("Área de Trabalho", "Desktop"),
            ("Downloads", "Downloads"),
        ];
        for (label, sub) in quick {
            let candidate = home.join(sub);
            if candidate.exists() && candidate.is_dir() {
                entries.push(FsEntry {
                    path: candidate.to_string_lossy().to_string(),
                    name: label.to_string(),
                    kind: FsEntryKind::QuickAccess,
                    has_children: has_subdirectories(&candidate),
                });
            }
        }
    }

    entries
}

/// Lista as subpastas diretas de um diretorio fisico (somente leitura, ordenado alfabeticamente).
pub fn list_directory_children(dir_path: &Path) -> AppResult<Vec<FsEntry>> {
    if !dir_path.exists() || !dir_path.is_dir() {
        return Err(AppError::Validation(format!(
            "Pasta nao encontrada ou inacessivel: {}",
            dir_path.display()
        )));
    }

    let mut out = Vec::new();
    let read_dir = fs::read_dir(dir_path)?;
    for entry in read_dir.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = match entry.file_name().into_string() {
            Ok(n) => n,
            Err(os) => os.to_string_lossy().to_string(),
        };
        if should_skip_system_folder(&name) {
            continue;
        }
        let has_children = has_subdirectories(&path);
        out.push(FsEntry {
            path: path.to_string_lossy().to_string(),
            name,
            kind: FsEntryKind::Directory,
            has_children,
        });
    }

    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    Ok(out)
}

/// Abre a pasta (ou seleciona o arquivo) no explorador nativo do sistema operacional
/// sem mover, copiar ou alterar o arquivo original.
pub fn reveal_in_explorer(path: &Path) -> AppResult<()> {
    if !path.exists() {
        return Err(AppError::Validation(format!(
            "Caminho nao encontrado para abrir no Explorer: {}",
            path.display()
        )));
    }

    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        if path.is_file() {
            cmd.arg(format!("/select,{}", path.display()));
        } else {
            cmd.arg(path);
        }
        cmd.spawn()?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(())
    }
}

fn has_subdirectories(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    for entry in rd.flatten().take(64) {
        if let Ok(ft) = entry.file_type() {
            if ft.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !should_skip_system_folder(&name) {
                    return true;
                }
            }
        }
    }
    false
}

fn should_skip_system_folder(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper == "$RECYCLE.BIN"
        || upper == "SYSTEM VOLUME INFORMATION"
        || upper == "RECOVERY"
        || upper == "CONFIG.MSI"
        || name == ".git"
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn lists_system_roots_and_directory_hierarchy() {
        let roots = list_system_roots();
        assert!(!roots.is_empty(), "Deve expor ao menos uma raiz do sistema");

        let dir = tempdir().expect("tempdir");
        let a = dir.path().join("Bass");
        let b = dir.path().join("Drums");
        let sub = b.join("Kicks");
        fs::create_dir_all(&a).expect("a");
        fs::create_dir_all(&sub).expect("sub");
        fs::write(dir.path().join("kick.wav"), b"x").expect("file");

        let children = list_directory_children(dir.path()).expect("children");
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].name, "Bass");
        assert!(!children[0].has_children);
        assert_eq!(children[1].name, "Drums");
        assert!(children[1].has_children);
    }
}
