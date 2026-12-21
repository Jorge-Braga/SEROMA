use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::midi_explorer::model::{InternalInstrument, MidiDocument, MidiNote, MidiTrack};
use crate::shared::error::{AppError, AppResult};

pub fn load_midi_file(path: &Path) -> AppResult<MidiDocument> {
    let bytes = fs::read(path)?;
    let mut doc = parse_smf(&bytes)?;
    doc.source_path = Some(path.to_string_lossy().to_string());
    Ok(doc)
}

pub fn parse_smf(bytes: &[u8]) -> AppResult<MidiDocument> {
    if bytes.len() < 14 || &bytes[0..4] != b"MThd" {
        return Err(AppError::Midi("Cabecalho MThd ausente ou invalido".into()));
    }
    let hdr_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if hdr_len < 6 || 8 + hdr_len > bytes.len() {
        return Err(AppError::Midi("Comprimento de cabecalho MIDI invalido".into()));
    }

    let _format = u16::from_be_bytes([bytes[8], bytes[9]]);
    let num_tracks = u16::from_be_bytes([bytes[10], bytes[11]]) as usize;
    let division = u16::from_be_bytes([bytes[12], bytes[13]]);
    if division & 0x8000 != 0 || division == 0 {
        return Err(AppError::Midi(
            "Divisao temporal SMPTE nao suportada; esperado PPQN".into(),
        ));
    }

    let mut pos = 8 + hdr_len;
    let mut bpm = 120.0f64;
    let mut time_sig_num = 4u8;
    let mut time_sig_den = 4u8;
    let mut next_id = 1u64;
    let mut tracks = Vec::new();

    for t_idx in 0..num_tracks {
        if pos + 8 > bytes.len() || &bytes[pos..pos + 4] != b"MTrk" {
            break;
        }
        let trk_len =
            u32::from_be_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]])
                as usize;
        pos += 8;
        let end = (pos + trk_len).min(bytes.len());
        let trk_bytes = &bytes[pos..end];
        pos = end;

        let mut cursor = 0usize;
        let mut abs_tick = 0u64;
        let mut running_status: u8 = 0;
        let mut track_name: Option<String> = None;
        let mut primary_channel: Option<u8> = None;
        let mut program: Option<u8> = None;

        // (channel, pitch) -> Vec<(start_tick, velocity)>
        let mut active_notes: HashMap<(u8, u8), Vec<(u64, u8)>> = HashMap::new();
        let mut notes: Vec<MidiNote> = Vec::new();

        while cursor < trk_bytes.len() {
            let delta = read_vlq(trk_bytes, &mut cursor)?;
            abs_tick = abs_tick.saturating_add(delta);
            if cursor >= trk_bytes.len() {
                break;
            }

            let status_byte = if trk_bytes[cursor] & 0x80 != 0 {
                let s = trk_bytes[cursor];
                cursor += 1;
                if s < 0xF0 {
                    running_status = s;
                }
                s
            } else {
                running_status
            };

            if status_byte == 0xFF {
                // Meta event
                if cursor >= trk_bytes.len() {
                    break;
                }
                let meta_type = trk_bytes[cursor];
                cursor += 1;
                let len = read_vlq(trk_bytes, &mut cursor)? as usize;
                let data_end = (cursor + len).min(trk_bytes.len());
                let data = &trk_bytes[cursor..data_end];
                cursor = data_end;

                match meta_type {
                    0x03 => {
                        let name = String::from_utf8_lossy(data).trim().to_string();
                        if !name.is_empty() {
                            track_name = Some(name);
                        }
                    }
                    0x51 if data.len() == 3 => {
                        let us_per_quarter =
                            ((data[0] as u32) << 16) | ((data[1] as u32) << 8) | (data[2] as u32);
                        if us_per_quarter > 0 {
                            bpm = (60_000_000.0 / us_per_quarter as f64 * 100.0).round() / 100.0;
                        }
                    }
                    0x58 if data.len() >= 2 => {
                        time_sig_num = data[0].max(1);
                        time_sig_den = 1u8.checked_shl(data[1] as u32).unwrap_or(4);
                    }
                    0x2F => break,
                    _ => {}
                }
            } else if status_byte == 0xF0 || status_byte == 0xF7 {
                // SysEx
                let len = read_vlq(trk_bytes, &mut cursor)? as usize;
                cursor = (cursor + len).min(trk_bytes.len());
            } else {
                let kind = status_byte & 0xF0;
                let ch = status_byte & 0x0F;
                match kind {
                    0x80 => {
                        if cursor + 2 > trk_bytes.len() {
                            break;
                        }
                        let pitch = trk_bytes[cursor] & 0x7F;
                        cursor += 2;
                        close_note(&mut active_notes, &mut notes, &mut next_id, ch, pitch, abs_tick);
                    }
                    0x90 => {
                        if cursor + 2 > trk_bytes.len() {
                            break;
                        }
                        let pitch = trk_bytes[cursor] & 0x7F;
                        let vel = trk_bytes[cursor + 1] & 0x7F;
                        cursor += 2;
                        primary_channel.get_or_insert(ch);
                        if vel == 0 {
                            close_note(
                                &mut active_notes,
                                &mut notes,
                                &mut next_id,
                                ch,
                                pitch,
                                abs_tick,
                            );
                        } else {
                            active_notes.entry((ch, pitch)).or_default().push((abs_tick, vel));
                        }
                    }
                    0xC0 => {
                        if cursor + 1 > trk_bytes.len() {
                            break;
                        }
                        program = Some(trk_bytes[cursor] & 0x7F);
                        primary_channel.get_or_insert(ch);
                        cursor += 1;
                    }
                    0xD0 => {
                        cursor = (cursor + 1).min(trk_bytes.len());
                    }
                    0xA0 | 0xB0 | 0xE0 => {
                        cursor = (cursor + 2).min(trk_bytes.len());
                    }
                    _ => break,
                }
            }
        }

        // Fecha quaisquer notas pendentes ao final da pista
        for ((ch, pitch), pending) in active_notes {
            for (start_tick, vel) in pending {
                let dur = abs_tick.saturating_sub(start_tick).max((division / 4) as u64);
                notes.push(MidiNote {
                    id: next_id,
                    pitch,
                    start_tick,
                    duration_ticks: dur,
                    velocity: vel,
                    channel: ch,
                });
                next_id += 1;
            }
        }

        if !notes.is_empty() {
            notes.sort_by_key(|n| (n.start_tick, n.pitch));
            let ch = primary_channel.unwrap_or(0);
            let instrument = InternalInstrument::from_gm_program(program.unwrap_or(0), ch);
            let name = track_name.unwrap_or_else(|| format!("Pista {}", tracks.len() + 1));
            tracks.push(MidiTrack {
                index: tracks.len(),
                name,
                channel: ch,
                instrument,
                muted: false,
                solo: false,
                notes,
            });
        } else if t_idx == 0 && num_tracks == 1 {
            tracks.push(MidiTrack {
                index: 0,
                name: track_name.unwrap_or_else(|| "Pista 1".to_string()),
                channel: 0,
                instrument: InternalInstrument::Piano,
                muted: false,
                solo: false,
                notes: Vec::new(),
            });
        }
    }

    if tracks.is_empty() {
        tracks.push(MidiTrack {
            index: 0,
            name: "Pista 1".to_string(),
            channel: 0,
            instrument: InternalInstrument::Piano,
            muted: false,
            solo: false,
            notes: Vec::new(),
        });
    }

    Ok(MidiDocument {
        source_path: None,
        ppqn: division,
        bpm,
        time_sig_num,
        time_sig_den,
        tracks,
    })
}

fn close_note(
    active: &mut HashMap<(u8, u8), Vec<(u64, u8)>>,
    out: &mut Vec<MidiNote>,
    next_id: &mut u64,
    channel: u8,
    pitch: u8,
    end_tick: u64,
) {
    if let Some(stack) = active.get_mut(&(channel, pitch)) {
        if let Some((start_tick, velocity)) = stack.pop() {
            let duration_ticks = end_tick.saturating_sub(start_tick).max(1);
            out.push(MidiNote {
                id: *next_id,
                pitch,
                start_tick,
                duration_ticks,
                velocity,
                channel,
            });
            *next_id += 1;
        }
    }
}

/// Serializa o documento como Standard MIDI File (SMF tipo 1 multipista),
/// transferindo os dados MIDI independentemente do instrumento interno usado na pre-escuta.
pub fn write_smf(doc: &MidiDocument) -> Vec<u8> {
    let mut out = Vec::new();
    let num_tracks = (doc.tracks.len() + 1) as u16; // Track 0 = tempo/assinatura + N pistas musicais

    // Header MThd
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes()); // Formato 1 (multipista)
    out.extend_from_slice(&num_tracks.to_be_bytes());
    out.extend_from_slice(&doc.ppqn.max(24).to_be_bytes());

    // Track 0: Meta tempo + Time Signature
    let mut meta_trk = Vec::new();
    let us_per_quarter = (60_000_000.0 / doc.bpm.clamp(30.0, 300.0)).round() as u32;
    write_vlq(&mut meta_trk, 0);
    meta_trk.extend_from_slice(&[
        0xFF,
        0x51,
        0x03,
        ((us_per_quarter >> 16) & 0xFF) as u8,
        ((us_per_quarter >> 8) & 0xFF) as u8,
        (us_per_quarter & 0xFF) as u8,
    ]);

    let den_pow = (doc.time_sig_den.max(1) as f32).log2().round() as u8;
    write_vlq(&mut meta_trk, 0);
    meta_trk.extend_from_slice(&[0xFF, 0x58, 0x04, doc.time_sig_num.max(1), den_pow, 24, 8]);
    write_vlq(&mut meta_trk, 0);
    meta_trk.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    push_track_chunk(&mut out, &meta_trk);

    // Pistas musicais
    for track in &doc.tracks {
        let mut trk = Vec::new();
        // Track Name
        let name_bytes = track.name.as_bytes();
        write_vlq(&mut trk, 0);
        trk.push(0xFF);
        trk.push(0x03);
        write_vlq(&mut trk, name_bytes.len() as u64);
        trk.extend_from_slice(name_bytes);

        // Ordena NoteOff antes de NoteOn no mesmo tick para evitar notas presas em DAWs
        let mut events: Vec<(u64, u8, u8, u8, u8)> = Vec::with_capacity(track.notes.len() * 2);
        for note in &track.notes {
            let ch = note.channel & 0x0F;
            let pitch = note.pitch.min(127);
            let vel = note.velocity.clamp(1, 127);
            events.push((note.start_tick, 1, 0x90 | ch, pitch, vel));
            events.push((
                note.start_tick + note.duration_ticks.max(1),
                0,
                0x80 | ch,
                pitch,
                0,
            ));
        }
        events.sort_by_key(|e| (e.0, e.1, e.3));

        let mut last_tick = 0u64;
        for (tick, _, status, d1, d2) in events {
            let delta = tick.saturating_sub(last_tick);
            last_tick = tick;
            write_vlq(&mut trk, delta);
            trk.push(status);
            trk.push(d1);
            trk.push(d2);
        }

        write_vlq(&mut trk, 0);
        trk.extend_from_slice(&[0xFF, 0x2F, 0x00]);
        push_track_chunk(&mut out, &trk);
    }

    out
}

fn push_track_chunk(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
}

fn read_vlq(bytes: &[u8], cursor: &mut usize) -> AppResult<u64> {
    let mut val = 0u64;
    for _ in 0..4 {
        if *cursor >= bytes.len() {
            return Err(AppError::Midi("VLQ truncado no arquivo MIDI".into()));
        }
        let b = bytes[*cursor];
        *cursor += 1;
        val = (val << 7) | (b & 0x7F) as u64;
        if b & 0x80 == 0 {
            return Ok(val);
        }
    }
    Ok(val)
}

fn write_vlq(out: &mut Vec<u8>, mut value: u64) {
    let mut buf = [0u8; 5];
    let mut len = 0usize;
    buf[len] = (value & 0x7F) as u8;
    len += 1;
    value >>= 7;
    while value > 0 {
        buf[len] = ((value & 0x7F) as u8) | 0x80;
        len += 1;
        value >>= 7;
    }
    for i in (0..len).rev() {
        out.push(buf[i]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_multitrack_smf_preserving_tempo_tracks_and_notes() {
        let doc = MidiDocument {
            source_path: None,
            ppqn: 480,
            bpm: 112.0,
            time_sig_num: 4,
            time_sig_den: 4,
            tracks: vec![
                MidiTrack {
                    index: 0,
                    name: "Rhodes Chords".into(),
                    channel: 0,
                    instrument: InternalInstrument::Piano,
                    muted: false,
                    solo: false,
                    notes: vec![
                        MidiNote {
                            id: 1,
                            pitch: 60,
                            start_tick: 0,
                            duration_ticks: 960,
                            velocity: 95,
                            channel: 0,
                        },
                        MidiNote {
                            id: 2,
                            pitch: 64,
                            start_tick: 0,
                            duration_ticks: 960,
                            velocity: 90,
                            channel: 0,
                        },
                    ],
                },
                MidiTrack {
                    index: 1,
                    name: "Groove Drums".into(),
                    channel: 9,
                    instrument: InternalInstrument::Drums,
                    muted: false,
                    solo: false,
                    notes: vec![MidiNote {
                        id: 3,
                        pitch: 36,
                        start_tick: 0,
                        duration_ticks: 240,
                        velocity: 110,
                        channel: 9,
                    }],
                },
            ],
        };

        let bytes = write_smf(&doc);
        let parsed = parse_smf(&bytes).expect("parse roundtrip");

        assert_eq!(parsed.ppqn, 480);
        assert!((parsed.bpm - 112.0).abs() < 0.2);
        assert_eq!(parsed.tracks.len(), 2);
        assert_eq!(parsed.tracks[0].name, "Rhodes Chords");
        assert_eq!(parsed.tracks[0].notes.len(), 2);
        assert_eq!(parsed.tracks[1].channel, 9);
        assert_eq!(parsed.tracks[1].instrument, InternalInstrument::Drums);
    }
}
