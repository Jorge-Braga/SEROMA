use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::shared::error::{AppError, AppResult};
use crate::shared::music_tags::infer_bpm_and_key_from_path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiVersionIdentity {
    pub root_name: String,
    pub extension: String,
    /// None = original; Some(0) = "Nome edit.mid"; Some(n) = "Nome edit {:02}.mid"
    pub version_order: Option<u32>,
    pub is_original: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MidiVersionItem {
    pub path: String,
    pub file_name: String,
    pub root_name: String,
    pub is_original: bool,
    pub version_label: String,
    pub version_order: Option<u32>,
    pub bpm: Option<f64>,
    pub musical_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MidiVersionGroup {
    pub folder: String,
    pub root_name: String,
    pub primary_path: String,
    pub total_versions: usize,
    pub items: Vec<MidiVersionItem>,
}

/// Identifica a raiz real de um arquivo MIDI seguindo rigorosamente a DEC-02:
/// - Progressao.mid          -> root="Progressao", version_order=None (original)
/// - Progressao edit.mid     -> root="Progressao", version_order=Some(0)
/// - Progressao edit 01.mid  -> root="Progressao", version_order=Some(1)
/// - Progressao edit 02.mid  -> root="Progressao", version_order=Some(2)
///
/// Nunca gera nomes concatenados como "Progressao edit 02 edit.mid".
pub fn parse_midi_version_identity(path: &Path) -> MidiVersionIdentity {
    static EDIT_SUFFIX_RE: OnceLock<Regex> = OnceLock::new();
    let re = EDIT_SUFFIX_RE.get_or_init(|| {
        Regex::new(r"(?i)^(?P<root>.+?)\s+edit(?:\s+(?P<num>\d+))?$").expect("midi version regex")
    });

    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .unwrap_or("mid")
        .to_string();

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("SemTitulo")
        .to_string();

    if let Some(caps) = re.captures(&stem) {
        let root = caps
            .name("root")
            .map(|m| m.as_str().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| stem.clone());

        let version_order = match caps.name("num").and_then(|m| m.as_str().parse::<u32>().ok()) {
            Some(n) => Some(n),
            None => Some(0),
        };

        MidiVersionIdentity {
            root_name: root,
            extension,
            version_order,
            is_original: false,
        }
    } else {
        MidiVersionIdentity {
            root_name: stem,
            extension,
            version_order: None,
            is_original: true,
        }
    }
}

/// Calcula o proximo caminho de versao na mesma pasta do original, sempre utilizando
/// "maior numero existente + 1" a partir da raiz e jamais sobrescrevendo existentes.
pub fn compute_next_version_path(source_path: &Path) -> AppResult<PathBuf> {
    let parent = source_path.parent().ok_or_else(|| {
        AppError::Validation(format!(
            "Arquivo MIDI sem pasta pai valida: {}",
            source_path.display()
        ))
    })?;

    let id = parse_midi_version_identity(source_path);
    let root_lower = id.root_name.to_ascii_lowercase();

    let mut has_base_edit = false;
    let mut max_number: Option<u32> = None;

    if let Ok(entries) = fs::read_dir(parent) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext_ok = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi"))
                .unwrap_or(false);
            if !ext_ok {
                continue;
            }
            let other = parse_midi_version_identity(&p);
            if other.root_name.to_ascii_lowercase() == root_lower {
                match other.version_order {
                    Some(0) => has_base_edit = true,
                    Some(n) => {
                        max_number = Some(max_number.map_or(n, |cur| cur.max(n)));
                    }
                    None => {}
                }
            }
        }
    }

    let next_name = match (has_base_edit, max_number) {
        (false, None) => format!("{} edit.{}", id.root_name, id.extension),
        (_, None) => format!("{} edit 01.{}", id.root_name, id.extension),
        (_, Some(max_n)) => format!("{} edit {:02}.{}", id.root_name, max_n + 1, id.extension),
    };

    Ok(parent.join(next_name))
}

/// Nome amigavel para exportacao temporaria via drag-and-drop (sem gravar na pasta original).
pub fn friendly_export_name(source_path: Option<&Path>) -> String {
    match source_path {
        Some(p) => {
            let id = parse_midi_version_identity(p);
            format!("{} edit.{}", id.root_name, id.extension)
        }
        None => "SEROMA edit.mid".to_string(),
    }
}

/// Salva uma nova versao MIDI junto ao arquivo original usando criacao exclusiva (`create_new`),
/// garantindo impossibilidade de sobrescrever o original ou versoes existentes.
pub fn save_versioned_midi(source_path: &Path, smf_bytes: &[u8]) -> AppResult<PathBuf> {
    for _attempt in 0..64 {
        let target = compute_next_version_path(source_path)?;
        match OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(mut file) => {
                file.write_all(smf_bytes)?;
                file.sync_all()?;
                return Ok(target);
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(err) if err.kind() == ErrorKind::PermissionDenied => {
                return Err(AppError::ReadOnlyTarget(format!(
                    "Sem permissao de escrita em {}. Escolha uma pasta alternativa para salvar.",
                    target.parent().unwrap_or(source_path).display()
                )));
            }
            Err(err) => return Err(AppError::Io(err)),
        }
    }
    Err(AppError::Midi(
        "Nao foi possivel alocar um nome de versao livre apos 64 tentativas".into(),
    ))
}

/// Salva em uma pasta alternativa quando a pasta original e somente leitura (fallback seguro).
pub fn save_versioned_midi_in_folder(
    source_path: &Path,
    target_folder: &Path,
    smf_bytes: &[u8],
) -> AppResult<PathBuf> {
    let file_name = source_path
        .file_name()
        .ok_or_else(|| AppError::Validation("Nome de arquivo MIDI invalido".into()))?;
    let virtual_source = target_folder.join(file_name);
    save_versioned_midi(&virtual_source, smf_bytes)
}

/// Agrupamento visual 100% virtual por (pasta_pai, nome_raiz) conforme DEC-02.
/// Nao move, renomeia ou modifica nenhum arquivo fisico.
pub fn group_midi_versions(paths: &[PathBuf]) -> Vec<MidiVersionGroup> {
    let mut map: BTreeMap<(String, String), Vec<MidiVersionItem>> = BTreeMap::new();

    for path in paths {
        let folder = path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = parse_midi_version_identity(path);
        let version_label = match id.version_order {
            None => "Original".to_string(),
            Some(0) => "edit".to_string(),
            Some(n) => format!("edit {:02}", n),
        };

        let (bpm, musical_key) = infer_bpm_and_key_from_path(path);
        let key = (folder.clone(), id.root_name.to_ascii_lowercase());
        map.entry(key).or_default().push(MidiVersionItem {
            path: path.to_string_lossy().to_string(),
            file_name,
            root_name: id.root_name,
            is_original: id.is_original,
            version_label,
            version_order: id.version_order,
            bpm,
            musical_key,
        });
    }

    let mut groups = Vec::with_capacity(map.len());
    for ((folder, _), mut items) in map {
        items.sort_by_key(|item| match item.version_order {
            None => (0u8, 0u32),
            Some(n) => (1u8, n),
        });
        let root_name = items
            .first()
            .map(|i| i.root_name.clone())
            .unwrap_or_default();
        let primary_path = items.first().map(|i| i.path.clone()).unwrap_or_default();
        let total_versions = items.len();

        groups.push(MidiVersionGroup {
            folder,
            root_name,
            primary_path,
            total_versions,
            items,
        });
    }

    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn follows_exact_dec02_sequence_without_concatenation_and_uses_max_plus_one() {
        let dir = tempdir().expect("tempdir");
        let orig = dir.path().join("Progressao.mid");
        let orig_bytes = b"ORIGINAL_MIDI_DATA";
        fs::write(&orig, orig_bytes).expect("write original");

        // 1a edicao -> Progressao edit.mid
        let v0 = save_versioned_midi(&orig, b"EDIT_0").expect("save edit");
        assert_eq!(v0.file_name().and_then(|n| n.to_str()), Some("Progressao edit.mid"));

        // 2a edicao a partir de "Progressao edit.mid" -> Progressao edit 01.mid (sem concatenar!)
        let v1 = save_versioned_midi(&v0, b"EDIT_1").expect("save edit 01");
        assert_eq!(v1.file_name().and_then(|n| n.to_str()), Some("Progressao edit 01.mid"));

        // 3a edicao a partir de "Progressao edit 01.mid" -> Progressao edit 02.mid
        let v2 = save_versioned_midi(&v1, b"EDIT_2").expect("save edit 02");
        assert_eq!(v2.file_name().and_then(|n| n.to_str()), Some("Progressao edit 02.mid"));

        // 4a edicao -> Progressao edit 03.mid
        let v3 = save_versioned_midi(&v2, b"EDIT_3").expect("save edit 03");
        assert_eq!(v3.file_name().and_then(|n| n.to_str()), Some("Progressao edit 03.mid"));

        // Apagar manualmente edit 02 cria lacuna: proxima deve ser edit 04 (max + 1)
        fs::remove_file(&v2).expect("remove v2");
        let v4 = save_versioned_midi(&v1, b"EDIT_4").expect("save edit 04");
        assert_eq!(v4.file_name().and_then(|n| n.to_str()), Some("Progressao edit 04.mid"));

        // Original jamais modificado
        assert_eq!(fs::read(&orig).expect("read orig"), orig_bytes);

        // Agrupamento visual virtual sem alterar arquivos fisicos
        let groups = group_midi_versions(&[v4.clone(), v1.clone(), orig.clone(), v0.clone(), v3.clone()]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].root_name, "Progressao");
        assert_eq!(groups[0].total_versions, 5);
        assert!(groups[0].items[0].is_original);
        assert_eq!(groups[0].items[1].version_label, "edit");
        assert_eq!(groups[0].items[2].version_label, "edit 01");
        assert_eq!(groups[0].items[3].version_label, "edit 03");
        assert_eq!(groups[0].items[4].version_label, "edit 04");
    }
}
