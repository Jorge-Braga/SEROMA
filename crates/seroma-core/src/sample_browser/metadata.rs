use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtractedMetadata {
    pub bpm: Option<f64>,
    pub musical_key: Option<String>,
    pub genre: Option<String>,
    pub subgenre: Option<String>,
    pub instrument: Option<String>,
    pub sample_type: Option<String>,
}

/// Extrai metadados combinando leitura interna (chunks RIFF em WAV) e inferencia heuristica
/// por nome do arquivo e caminho da pasta, sem jamais modificar o arquivo original.
pub fn extract_sample_metadata(path: &Path) -> ExtractedMetadata {
    let mut meta = extract_embedded_wav_metadata(path).unwrap_or_default();
    let heuristic = infer_metadata_from_path(path);

    if meta.bpm.is_none() {
        meta.bpm = heuristic.bpm;
    }
    if meta.musical_key.is_none() {
        meta.musical_key = heuristic.musical_key;
    }
    if meta.genre.is_none() {
        meta.genre = heuristic.genre;
    }
    if meta.subgenre.is_none() {
        meta.subgenre = heuristic.subgenre;
    }
    if meta.instrument.is_none() {
        meta.instrument = heuristic.instrument;
    }
    if meta.sample_type.is_none() {
        meta.sample_type = heuristic.sample_type;
    }
    meta
}

fn extract_embedded_wav_metadata(path: &Path) -> Option<ExtractedMetadata> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "wav" && ext != "wave" {
        return None;
    }
    let mut file = File::open(path).ok()?;
    // Le no maximo 512KB de cabecalhos/chunks (evita ler WAV gigante inteiro para tags)
    let mut buf = Vec::new();
    file.by_ref().take(512 * 1024).read_to_end(&mut buf).ok()?;
    if buf.len() < 12 || &buf[0..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return None;
    }

    let mut meta = ExtractedMetadata::default();
    let mut pos = 12usize;
    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize;
        pos += 8;
        if pos + size > buf.len() {
            break;
        }
        let chunk = &buf[pos..pos + size];

        if id == b"acid" && chunk.len() >= 24 {
            let tempo = f32::from_le_bytes([chunk[20], chunk[21], chunk[22], chunk[23]]) as f64;
            if (40.0..=260.0).contains(&tempo) {
                meta.bpm = Some((tempo * 10.0).round() / 10.0);
            }
        } else if id == b"smpl" && chunk.len() >= 16 {
            let midi_unity = u32::from_le_bytes([chunk[12], chunk[13], chunk[14], chunk[15]]);
            if midi_unity <= 127 && midi_unity != 60 {
                meta.musical_key = Some(midi_note_to_key_name(midi_unity as u8).to_string());
            }
        } else if id == b"LIST" && chunk.len() >= 4 && &chunk[0..4] == b"INFO" {
            let mut sub = 4usize;
            while sub + 8 <= chunk.len() {
                let sid = &chunk[sub..sub + 4];
                let ssize = u32::from_le_bytes([
                    chunk[sub + 4],
                    chunk[sub + 5],
                    chunk[sub + 6],
                    chunk[sub + 7],
                ]) as usize;
                sub += 8;
                if sub + ssize > chunk.len() {
                    break;
                }
                if sid == b"IGNR" {
                    let raw = String::from_utf8_lossy(&chunk[sub..sub + ssize]);
                    let trimmed = raw.trim_matches('\0').trim();
                    if !trimmed.is_empty() {
                        meta.genre = Some(trimmed.to_string());
                    }
                }
                sub += ssize + (ssize % 2);
            }
        }

        pos += size + (size % 2);
    }

    Some(meta)
}

fn midi_note_to_key_name(note: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    NAMES[(note % 12) as usize]
}

pub fn infer_metadata_from_path(path: &Path) -> ExtractedMetadata {
    static BPM_EXPLICIT_RE: OnceLock<Regex> = OnceLock::new();
    static BPM_TOKEN_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_EXPLICIT_RE: OnceLock<Regex> = OnceLock::new();
    static KEY_TAIL_MAJOR_RE: OnceLock<Regex> = OnceLock::new();

    let bpm_explicit_re = BPM_EXPLICIT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:^|[\s_\-\(\[])(\d{2,3}(?:\.\d)?)\s*bpm(?:$|[\s_\-\)\]])|(?:^|[\s_\-])bpm[\s_\-]?(\d{2,3})(?:$|[\s_\-])")
            .expect("bpm explicit regex")
    });
    // Padrao comercial (Sample Magic, Splice, Loopmasters): ex. FF2_100_deep_bass..., SM_124_kick...
    let bpm_token_re = BPM_TOKEN_RE.get_or_init(|| {
        Regex::new(r"(?:^|[\s_\-])(\d{2,3})(?:$|[\s_\-])").expect("bpm token regex")
    });
    let key_explicit_re = KEY_EXPLICIT_RE.get_or_init(|| {
        Regex::new(r"(?:^|[\s_\-\(\[])([A-G][#b]?(?:maj|min|m))(?:$|[\s_\-\)\]])")
            .expect("key explicit regex")
    });
    // Tonalidade maior isolada no fim do nome (ex.: ..._eighty_G, ..._poker_A, ..._spread_C, ..._F#)
    let key_tail_major_re = KEY_TAIL_MAJOR_RE.get_or_init(|| {
        Regex::new(r"[\s_\-]([A-G][#b]?)$").expect("key tail regex")
    });

    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let full_lower = path.to_string_lossy().to_ascii_lowercase();

    let bpm = bpm_explicit_re
        .captures(&stem)
        .and_then(|caps| caps.get(1).or_else(|| caps.get(2)))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .filter(|&v| (45.0..=240.0).contains(&v))
        .or_else(|| {
            // Busca primeiro numero entre 60 e 190 (evitando 808, 909, 707, 101 etc. fora de faixa ou sufixos)
            for caps in bpm_token_re.captures_iter(&stem) {
                if let Some(m) = caps.get(1) {
                    if let Ok(v) = m.as_str().parse::<f64>() {
                        if (60.0..=190.0).contains(&v) && v != 101.0 {
                            return Some(v);
                        }
                    }
                }
            }
            None
        });

    let musical_key = key_explicit_re
        .captures(&stem)
        .and_then(|caps| caps.get(1))
        .map(|m| normalize_key(m.as_str()))
        .or_else(|| {
            key_tail_major_re
                .captures(&stem)
                .and_then(|caps| caps.get(1))
                .map(|m| m.as_str().to_string())
        });

    let genre = detect_keyword(
        &full_lower,
        &[
            ("nu-disco", "Nu-Disco"),
            ("nu disco", "Nu-Disco"),
            ("dub techno", "Dub Techno"),
            ("jazztronica", "Jazztronica"),
            ("latin", "Latin"),
            ("breaks", "Breaks"),
            ("soul", "Soul"),
            ("funk", "Funk"),
            ("mpb", "MPB"),
            ("samba", "Samba"),
            ("bossa", "Bossa Nova"),
            ("jazz", "Jazz"),
            ("hiphop", "Hip-Hop"),
            ("hip-hop", "Hip-Hop"),
            ("hip hop", "Hip-Hop"),
            ("boom bap", "Hip-Hop"),
            ("trap", "Trap"),
            ("house", "House"),
            ("techno", "Techno"),
            ("lofi", "Lo-Fi"),
            ("lo-fi", "Lo-Fi"),
            ("rock", "Rock"),
            ("pop", "Pop"),
            ("reggae", "Reggae"),
            ("rnb", "R&B"),
            ("r&b", "R&B"),
        ],
    );

    let subgenre = detect_keyword(
        &full_lower,
        &[
            ("deep house", "Deep House"),
            ("tech house", "Tech House"),
            ("neo soul", "Neo-Soul"),
            ("boombap", "Boom Bap"),
            ("boom bap", "Boom Bap"),
            ("acid", "Acid"),
            ("afrobeat", "Afrobeat"),
            ("disco", "Disco"),
        ],
    );

    let instrument = detect_keyword(
        &full_lower,
        &[
            ("kick", "Kick"),
            ("bd_", "Kick"),
            ("bumbo", "Kick"),
            ("snare", "Snare"),
            ("snr", "Snare"),
            ("caixa", "Snare"),
            ("rimshot", "Snare"),
            ("hihat", "Hi-Hat"),
            ("hi-hat", "Hi-Hat"),
            ("hi_hat", "Hi-Hat"),
            ("hat", "Hi-Hat"),
            ("hh_", "Hi-Hat"),
            ("clap", "Clap"),
            ("clp", "Clap"),
            ("perc", "Perc"),
            ("shaker", "Perc"),
            ("conga", "Perc"),
            ("bongo", "Perc"),
            ("tom", "Perc"),
            ("drum", "Drums"),
            ("bass", "Bass"),
            ("baixo", "Bass"),
            ("808", "Bass"),
            ("sub", "Bass"),
            ("violao", "Violão"),
            ("violão", "Violão"),
            ("nylon", "Violão"),
            ("acoustic_guitar", "Violão"),
            ("acoustic guitar", "Violão"),
            ("guitar", "Guitar"),
            ("gtr", "Guitar"),
            ("strings", "Strings"),
            ("violin", "Strings"),
            ("cello", "Strings"),
            ("piano", "Piano / Rhodes"),
            ("rhodes", "Piano / Rhodes"),
            ("keys", "Piano / Rhodes"),
            ("wurlitzer", "Piano / Rhodes"),
            ("organ", "Organ"),
            ("hammond", "Organ"),
            ("synth", "Synth"),
            ("pad", "Synth"),
            ("lead", "Synth"),
            ("arp", "Synth"),
            ("sax", "Sax / Flute"),
            ("flute", "Sax / Flute"),
            ("flauta", "Sax / Flute"),
            ("brass", "Brass / Horns"),
            ("horn", "Brass / Horns"),
            ("trumpet", "Brass / Horns"),
            ("trombone", "Brass / Horns"),
            ("vocal", "Vocals"),
            ("vox", "Vocals"),
            ("voice", "Vocals"),
        ],
    );

    let sample_type = detect_keyword(
        &full_lower,
        &[
            ("loop", "Loop"),
            ("oneshot", "One-Shot"),
            ("one-shot", "One-Shot"),
            ("one_shot", "One-Shot"),
            ("shot", "One-Shot"),
            ("chord", "Acorde"),
            ("prog", "Progressao"),
            ("fill", "Fill"),
            ("riser", "FX"),
            ("fx", "FX"),
            ("top", "Top Loop"),
        ],
    );

    ExtractedMetadata {
        bpm,
        musical_key,
        genre,
        subgenre,
        instrument,
        sample_type,
    }
}

fn detect_keyword(haystack: &str, map: &[(&str, &str)]) -> Option<String> {
    for &(needle, label) in map {
        if haystack.contains(needle) {
            return Some(label.to_string());
        }
    }
    None
}

fn normalize_key(raw: &str) -> String {
    if let Some(root) = raw.strip_suffix("min") {
        format!("{root}m")
    } else if let Some(root) = raw.strip_suffix("maj") {
        root.to_string()
    } else {
        raw.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_bpm_key_genre_instrument_and_type_from_filename_and_folders() {
        let p = Path::new(r"C:\Samples\Soul\Bass\TimGroove_118bpm_Fm_Bass_Loop.wav");
        let meta = infer_metadata_from_path(p);
        assert_eq!(meta.bpm, Some(118.0));
        assert_eq!(meta.musical_key.as_deref(), Some("Fm"));
        assert_eq!(meta.genre.as_deref(), Some("Soul"));
        assert_eq!(meta.instrument.as_deref(), Some("Bass"));
        assert_eq!(meta.sample_type.as_deref(), Some("Loop"));
    }

    #[test]
    fn infers_sample_magic_naming_conventions_without_bpm_suffix() {
        let p1 = Path::new(
            r"B:\Samples\Sample Magic\Sample Magic Flipped Funk 2\loops\bass_loops\FF2_100_slap_bass_tape_vinyl_disco_F#min.wav",
        );
        let m1 = infer_metadata_from_path(p1);
        assert_eq!(m1.bpm, Some(100.0));
        assert_eq!(m1.musical_key.as_deref(), Some("F#m"));
        assert_eq!(m1.genre.as_deref(), Some("Funk"));
        assert_eq!(m1.instrument.as_deref(), Some("Bass"));
        assert_eq!(m1.sample_type.as_deref(), Some("Loop"));

        let p2 = Path::new(
            r"B:\Samples\Sample Magic\Sample Magic Flipped Funk 2\loops\bass_loops\FF2_100_deep_bass_tape_vinyl_eighty_G.wav",
        );
        let m2 = infer_metadata_from_path(p2);
        assert_eq!(m2.bpm, Some(100.0));
        assert_eq!(m2.musical_key.as_deref(), Some("G"));

        let p3 = Path::new(
            r"B:\Samples\Sample Magic\Sample Magic Flipped Funk 2\loops\bass_loops\FF2_100_deep_bass_tape_vinyl_phonky_Emaj.wav",
        );
        let m3 = infer_metadata_from_path(p3);
        assert_eq!(m3.bpm, Some(100.0));
        assert_eq!(m3.musical_key.as_deref(), Some("E"));
    }
}
