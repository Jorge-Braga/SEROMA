use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

/// Extrai BPM e tonalidade a partir do nome do arquivo (e pasta pai quando necessario),
/// sem ler o conteudo binario do arquivo. Compartilhado entre Sample Browser e MIDI Explorer.
pub fn infer_bpm_and_key_from_path(path: &Path) -> (Option<f64>, Option<String>) {
    static BPM_EXPLICIT_RE: OnceLock<Regex> = OnceLock::new();
    static BPM_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_EXPLICIT_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_SPACED_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_LEAD_DASH_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_TAIL_MAJOR_RE: OnceLock<Regex> = OnceLock::new();

    let bpm_explicit_re = BPM_EXPLICIT_RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:^|[\s_\-\(\[])(\d{2,3}(?:\.\d)?)\s*bpm(?:$|[\s_\-\)\]])|(?:^|[\s_\-\(\[])bpm[\s_\-]?(\d{2,3})(?:$|[\s_\-\)\]])",
        )
        .expect("bpm explicit regex")
    });
    let bpm_token_re = BPM_TOKEN_RE.get_or_init(|| {
        Regex::new(r"(?:^|[\s_\-\(\[])(\d{2,3})(?:$|[\s_\-\)\]])").expect("bpm token regex")
    });
    let key_explicit_re = KEY_EXPLICIT_RE.get_or_init(|| {
        Regex::new(r"(?:^|[\s_\-\(\[])([A-G][#b]?(?:maj|min|major|minor|m))(?:$|[\s_\-\)\]])")
            .expect("key explicit regex")
    });
    let key_spaced_re = KEY_SPACED_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[\s_\-\(\[])([A-G][#b]?)\s+(maj|major|min|minor)(?:$|[\s_\-\)\]])")
            .expect("key spaced regex")
    });
    // Ex.: "A - bIII V7 I.mid" em pastas "...\Major\" ou "...\Minor\"
    let key_lead_dash_re = KEY_LEAD_DASH_RE.get_or_init(|| {
        Regex::new(r"^([A-G][#b]?)\s*[-–]\s*").expect("key lead dash regex")
    });
    let key_tail_major_re = KEY_TAIL_MAJOR_RE.get_or_init(|| {
        Regex::new(r"[\s_\-\(\[]([A-G][#b]?)[)\]]?$").expect("key tail regex")
    });

    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let parent_name = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let parent_lower = parent_name.to_ascii_lowercase();
    let parent_is_minor = parent_lower == "minor"
        || parent_lower.ends_with(" minor")
        || parent_lower.ends_with("_minor")
        || parent_lower == "min";

    let extract_bpm = |text: &str| -> Option<f64> {
        bpm_explicit_re
            .captures(text)
            .and_then(|caps| caps.get(1).or_else(|| caps.get(2)))
            .and_then(|m| m.as_str().parse::<f64>().ok())
            .filter(|&v| (45.0..=240.0).contains(&v))
            .or_else(|| {
                for caps in bpm_token_re.captures_iter(text) {
                    if let Some(m) = caps.get(1) {
                        if let Ok(v) = m.as_str().parse::<f64>() {
                            if (60.0..=190.0).contains(&v) && v != 101.0 {
                                return Some(v);
                            }
                        }
                    }
                }
                None
            })
    };

    let extract_key = |text: &str| -> Option<String> {
        key_explicit_re
            .captures(text)
            .and_then(|caps| caps.get(1))
            .map(|m| normalize_key_label(m.as_str()))
            .or_else(|| {
                key_spaced_re.captures(text).and_then(|caps| {
                    let note = caps.get(1)?.as_str();
                    let qual = caps.get(2)?.as_str().to_ascii_lowercase();
                    let combined = if qual.starts_with("min") {
                        format!("{note}m")
                    } else {
                        note.to_string()
                    };
                    Some(normalize_key_label(&combined))
                })
            })
            .or_else(|| {
                key_lead_dash_re.captures(text).and_then(|caps| {
                    let note = caps.get(1)?.as_str();
                    let combined = if parent_is_minor {
                        format!("{note}m")
                    } else {
                        note.to_string()
                    };
                    Some(normalize_key_label(&combined))
                })
            })
            .or_else(|| {
                key_tail_major_re
                    .captures(text)
                    .and_then(|caps| caps.get(1))
                    .map(|m| {
                        let note = m.as_str();
                        if parent_is_minor {
                            normalize_key_label(&format!("{note}m"))
                        } else {
                            normalize_key_label(note)
                        }
                    })
            })
    };

    let bpm = extract_bpm(&stem).or_else(|| {
        // Na pasta pai, exige marcador explicito "bpm" para evitar confundir numeros de colecao
        bpm_explicit_re
            .captures(&parent_name)
            .and_then(|caps| caps.get(1).or_else(|| caps.get(2)))
            .and_then(|m| m.as_str().parse::<f64>().ok())
            .filter(|&v| (45.0..=240.0).contains(&v))
    });

    let musical_key = extract_key(&stem).or_else(|| {
        key_explicit_re
            .captures(&parent_name)
            .and_then(|caps| caps.get(1))
            .map(|m| normalize_key_label(m.as_str()))
            .or_else(|| {
                key_spaced_re.captures(&parent_name).and_then(|caps| {
                    let note = caps.get(1)?.as_str();
                    let qual = caps.get(2)?.as_str().to_ascii_lowercase();
                    let combined = if qual.starts_with("min") {
                        format!("{note}m")
                    } else {
                        note.to_string()
                    };
                    Some(normalize_key_label(&combined))
                })
            })
    });

    (bpm, musical_key)
}

pub fn normalize_key_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    let (root_raw, is_minor) = if let Some(r) = lower.strip_suffix("minor") {
        (r, true)
    } else if let Some(r) = lower.strip_suffix("min") {
        (r, true)
    } else if let Some(r) = lower.strip_suffix('m') {
        (r, true)
    } else if let Some(r) = lower.strip_suffix("major") {
        (r, false)
    } else if let Some(r) = lower.strip_suffix("maj") {
        (r, false)
    } else {
        (lower.as_str(), false)
    };

    let mut chars = root_raw.trim().chars();
    let Some(first) = chars.next() else {
        return trimmed.to_string();
    };
    let mut root = first.to_ascii_uppercase().to_string();
    for c in chars {
        if c == '#' || c == 'b' {
            root.push(c);
        }
    }

    if is_minor {
        format!("{root}m")
    } else {
        root
    }
}

/// Retorna todas as variantes equivalentes de uma tonalidade (incluindo enarmonicos),
/// em minusculas sem espacos, para matching exato no SQLite.
pub fn key_match_variants(raw: &str) -> Vec<String> {
    let cleaned = raw.trim().replace(' ', "").to_ascii_lowercase();
    let (root, is_minor) = if let Some(r) = cleaned.strip_suffix("min") {
        (r.to_string(), true)
    } else if let Some(r) = cleaned.strip_suffix("minor") {
        (r.to_string(), true)
    } else if let Some(r) = cleaned.strip_suffix('m') {
        (r.to_string(), true)
    } else if let Some(r) = cleaned.strip_suffix("maj") {
        (r.to_string(), false)
    } else if let Some(r) = cleaned.strip_suffix("major") {
        (r.to_string(), false)
    } else {
        (cleaned.clone(), false)
    };

    let enharmonic = match root.as_str() {
        "c#" => Some("db"),
        "db" => Some("c#"),
        "d#" => Some("eb"),
        "eb" => Some("d#"),
        "f#" => Some("gb"),
        "gb" => Some("f#"),
        "g#" => Some("ab"),
        "ab" => Some("g#"),
        "a#" => Some("bb"),
        "bb" => Some("a#"),
        _ => None,
    };

    let mut out = Vec::new();
    let mut push_root = |r: &str| {
        if is_minor {
            out.push(format!("{r}m"));
            out.push(format!("{r}min"));
            out.push(format!("{r}minor"));
        } else {
            out.push(r.to_string());
            out.push(format!("{r}maj"));
            out.push(format!("{r}major"));
        }
    };

    push_root(&root);
    if let Some(alt) = enharmonic {
        push_root(alt);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_bpm_and_key_for_midi_and_sample_naming_patterns() {
        let (b1, k1) =
            infer_bpm_and_key_from_path(Path::new(r"B:\Midi\Chords\Retro_104_F#min_Prog.mid"));
        assert_eq!(b1, Some(104.0));
        assert_eq!(k1.as_deref(), Some("F#m"));

        let (b2, k2) =
            infer_bpm_and_key_from_path(Path::new(r"B:\Midi\128bpm\Soul_Keys_(Am).mid"));
        assert_eq!(b2, Some(128.0));
        assert_eq!(k2.as_deref(), Some("Am"));

        let (b3, k3) =
            infer_bpm_and_key_from_path(Path::new(r"B:\Midi\Drums\Groove [96 bpm] G min.mid"));
        assert_eq!(b3, Some(96.0));
        assert_eq!(k3.as_deref(), Some("Gm"));

        // Padroes reais encontrados em B:\Midi (Cymatics, free-midi-progressions, Diginoiz)
        let (_, k4) = infer_bpm_and_key_from_path(Path::new(
            r"B:\Midi\Cymatics - Essential MIDI Collection\Vol 1\Cymatics - Essential MIDI 14 - D# Min.mid",
        ));
        assert_eq!(k4.as_deref(), Some("D#m"));

        let (_, k5) = infer_bpm_and_key_from_path(Path::new(
            r"B:\Midi\free-midi-progressions-20230106\Major\A - bIII V7 I.mid",
        ));
        assert_eq!(k5.as_deref(), Some("A"));

        let (_, k6) = infer_bpm_and_key_from_path(Path::new(
            r"B:\Midi\free-midi-progressions-20230106\Minor\F# - i iv v.mid",
        ));
        assert_eq!(k6.as_deref(), Some("F#m"));

        let (b7, k7) = infer_bpm_and_key_from_path(Path::new(
            r"B:\Midi\Diginoiz - Pop Midi Chords\MIDI_Files\10_chl_130_D.mid",
        ));
        assert_eq!(b7, Some(130.0));
        assert_eq!(k7.as_deref(), Some("D"));
    }
}
