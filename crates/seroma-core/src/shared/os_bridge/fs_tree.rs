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

    #[cfg(target_os = "macos")]
    {
        // No macOS, HDs externos e SSDs de samples sao montados em /Volumes
        let volumes_dir = Path::new("/Volumes");
        if let Ok(rd) = fs::read_dir(volumes_dir) {
            let mut vols: Vec<FsEntry> = rd
                .flatten()
                .filter_map(|entry| {
                    let p = entry.path();
                    if !p.is_dir() {
                        return None;
                    }
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        return None;
                    }
                    Some(FsEntry {
                        path: p.to_string_lossy().to_string(),
                        name,
                        kind: FsEntryKind::Drive,
                        has_children: true,
                    })
                })
                .collect();
            vols.sort_by_key(|a| a.name.to_ascii_lowercase());
            entries.extend(vols);
        }
        if entries.is_empty() {
            entries.push(FsEntry {
                path: "/".to_string(),
                name: "Macintosh HD (/)".to_string(),
                kind: FsEntryKind::Drive,
                has_children: true,
            });
        }
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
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

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if path.is_file() {
            cmd.arg("-R").arg(path);
        } else {
            cmd.arg(path);
        }
        cmd.spawn()?;
        Ok(())
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
        Ok(())
    }
}

/// Copia arquivos fisicos para uma pasta de destino (ex.: de um HD externo para o HD principal)
/// preservando integralmente os arquivos originais e sem jamais sobrescrever existentes no destino.
pub fn copy_files_to_folder(sources: &[PathBuf], dest_dir: &Path) -> AppResult<Vec<PathBuf>> {
    if !dest_dir.exists() || !dest_dir.is_dir() {
        return Err(AppError::Validation(format!(
            "Pasta de destino invalida: {}",
            dest_dir.display()
        )));
    }

    let mut copied = Vec::with_capacity(sources.len());
    for src in sources {
        if !src.exists() || !src.is_file() {
            continue;
        }
        let file_name = src
            .file_name()
            .ok_or_else(|| AppError::Validation("Arquivo de origem sem nome valido".into()))?;
        let target = allocate_non_colliding_copy_path(dest_dir, Path::new(file_name));
        fs::copy(src, &target)?;
        copied.push(target);
    }

    Ok(copied)
}

fn allocate_non_colliding_copy_path(dest_dir: &Path, file_name: &Path) -> PathBuf {
    let direct = dest_dir.join(file_name);
    if !direct.exists() {
        return direct;
    }

    let stem = file_name
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sample");
    let ext = file_name.extension().and_then(|e| e.to_str());

    for n in 1..=9999u32 {
        let candidate_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} (copia {n}).{e}"),
            _ => format!("{stem} (copia {n})"),
        };
        let candidate = dest_dir.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    direct
}

fn has_subdirectories(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    for entry in rd.flatten().take(512) {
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

    #[test]
    fn copies_samples_between_folders_preserving_originals_and_avoiding_overwrite() {
        let dir = tempdir().expect("tempdir");
        let src_hd = dir.path().join("HD_Externo");
        let dst_hd = dir.path().join("HD_Principal");
        fs::create_dir_all(&src_hd).expect("src");
        fs::create_dir_all(&dst_hd).expect("dst");

        let orig = src_hd.join("Tim_Bass_118.wav");
        fs::write(&orig, b"AUDIO_ORIG").expect("write orig");

        let first = copy_files_to_folder(std::slice::from_ref(&orig), &dst_hd).expect("copy 1");
        assert_eq!(first.len(), 1);
        assert_eq!(
            first[0].file_name().and_then(|n| n.to_str()),
            Some("Tim_Bass_118.wav")
        );

        // Segunda copia na mesma pasta nao sobrescreve a primeira
        let second = copy_files_to_folder(std::slice::from_ref(&orig), &dst_hd).expect("copy 2");
        assert_eq!(
            second[0].file_name().and_then(|n| n.to_str()),
            Some("Tim_Bass_118 (copia 1).wav")
        );
        // Original intacto no HD de origem
        assert_eq!(fs::read(&orig).expect("orig intact"), b"AUDIO_ORIG");
    }
}
