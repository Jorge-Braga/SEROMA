use std::f32::consts::PI;

use crate::midi_explorer::model::{InternalInstrument, MidiDocument, MidiNote};

/// Calcula a quantidade de ticks de um ciclo de loop alinhado ao compasso completo.
pub fn compute_midi_loop_ticks(doc: &MidiDocument) -> u64 {
    let ppqn = u64::from(doc.ppqn.max(1));
    let beats_per_bar = u64::from(doc.time_sig_num.max(1));
    let bar_ticks = (ppqn * beats_per_bar).max(ppqn * 4);
    let raw_ticks = doc.total_ticks().max(ppqn);
    raw_ticks.div_ceil(bar_ticks) * bar_ticks
}

/// Renderiza um documento MIDI multipista em PCM estereo utilizando os 5 instrumentos
/// internos do SEROMA (Piano, Baixo, Guitarra, Bateria e Synth), respeitando Mute e Solo.
pub fn render_midi_document_to_stereo(doc: &MidiDocument, sample_rate: u32) -> Vec<f32> {
    render_midi_document_with_loop(doc, sample_rate, false)
}

/// Renderiza o documento MIDI com comprimento exato de compasso completo quando `loop_enabled`
/// estiver ativo (para o loop voltar cravado no tempo 1) ou com cauda natural de release em one-shot.
pub fn render_midi_document_with_loop(
    doc: &MidiDocument,
    sample_rate: u32,
    loop_enabled: bool,
) -> Vec<f32> {
    let audible = doc.audible_track_indices();
    if audible.is_empty() || doc.ppqn == 0 || doc.bpm <= 0.0 {
        return Vec::new();
    }

    let seconds_per_tick = 60.0 / (doc.bpm * doc.ppqn as f64);
    let total_seconds = if loop_enabled {
        compute_midi_loop_ticks(doc) as f64 * seconds_per_tick
    } else {
        doc.total_ticks() as f64 * seconds_per_tick + 0.6
    };
    let total_frames =
        ((total_seconds * sample_rate as f64).ceil() as usize).min(sample_rate as usize * 120);
    let mut stereo = vec![0.0f32; total_frames * 2];

    for track_idx in audible {
        let track = &doc.tracks[track_idx];
        let track_gain = 0.35f32;
        for note in &track.notes {
            render_note_into(
                &mut stereo,
                sample_rate,
                note,
                track.instrument,
                seconds_per_tick,
                track_gain,
            );
        }
    }

    // Soft-limiter suave (tanh) para evitar distorcao digital em acordes densos
    for s in &mut stereo {
        *s = (*s * 0.9).tanh();
    }

    stereo
}

/// Pre-escuta rapida de uma unica nota (ex.: clicar em uma tecla ou nota do Piano Roll).
pub fn render_single_note_preview(
    pitch: u8,
    velocity: u8,
    instrument: InternalInstrument,
    sample_rate: u32,
) -> Vec<f32> {
    let total_frames = (sample_rate as f32 * 0.65) as usize;
    let mut stereo = vec![0.0f32; total_frames * 2];
    let note = MidiNote {
        id: 0,
        pitch,
        start_tick: 0,
        duration_ticks: 240,
        velocity: velocity.clamp(1, 127),
        channel: if instrument == InternalInstrument::Drums { 9 } else { 0 },
    };
    render_note_into(&mut stereo, sample_rate, &note, instrument, 0.0012, 0.55);
    for s in &mut stereo {
        *s = (*s * 0.9).tanh();
    }
    stereo
}

fn midi_pitch_to_hz(pitch: u8) -> f32 {
    440.0 * 2.0_f32.powf((pitch as f32 - 69.0) / 12.0)
}

fn render_note_into(
    stereo: &mut [f32],
    sample_rate: u32,
    note: &MidiNote,
    instrument: InternalInstrument,
    seconds_per_tick: f64,
    gain: f32,
) {
    let total_frames = stereo.len() / 2;
    let start_frame = ((note.start_tick as f64 * seconds_per_tick) * sample_rate as f64).round() as usize;
    if start_frame >= total_frames {
        return;
    }

    let hold_sec = (note.duration_ticks as f64 * seconds_per_tick).max(0.04) as f32;
    let release_sec = match instrument {
        InternalInstrument::Piano => 0.32,
        InternalInstrument::Bass => 0.14,
        InternalInstrument::Guitar => 0.28,
        InternalInstrument::Drums => 0.25,
        InternalInstrument::Synth => 0.22,
    };
    let dur_frames = (((hold_sec + release_sec) * sample_rate as f32) as usize)
        .min(total_frames - start_frame);

    let vel_gain = (note.velocity as f32 / 127.0).powf(1.3) * gain;
    let freq = midi_pitch_to_hz(note.pitch);
    let sr = sample_rate as f32;

    // Leve panorama estereo baseado na altura para espacialidade agradavel
    let pan = ((note.pitch as f32 - 60.0) / 48.0).clamp(-0.35, 0.35);
    let pan_l = (0.5 - pan * 0.5).sqrt();
    let pan_r = (0.5 + pan * 0.5).sqrt();

    let mut noise_seed = (note.pitch as u32)
        .wrapping_mul(2654435761)
        .wrapping_add(note.start_tick as u32)
        | 1;

    for i in 0..dur_frames {
        let t = i as f32 / sr;
        let sample = match instrument {
            InternalInstrument::Piano => synth_piano(t, hold_sec, freq),
            InternalInstrument::Bass => synth_bass(t, hold_sec, freq),
            InternalInstrument::Guitar => synth_guitar(t, hold_sec, freq),
            InternalInstrument::Drums => synth_drums(t, note.pitch, &mut noise_seed),
            InternalInstrument::Synth => synth_lead_pad(t, hold_sec, freq),
        };
        let out = sample * vel_gain;
        let dst = (start_frame + i) * 2;
        stereo[dst] += out * pan_l;
        stereo[dst + 1] += out * pan_r;
    }
}

fn env_adsr(t: f32, hold: f32, attack: f32, decay: f32, sustain: f32, release: f32) -> f32 {
    if t < attack {
        t / attack.max(1e-4)
    } else if t < hold {
        let dt = t - attack;
        sustain + (1.0 - sustain) * (-dt / decay.max(1e-3)).exp()
    } else {
        let rt = t - hold;
        let level_at_release = sustain + (1.0 - sustain) * (-(hold - attack).max(0.0) / decay.max(1e-3)).exp();
        level_at_release * (-rt / (release * 0.35).max(1e-3)).exp()
    }
}

fn synth_piano(t: f32, hold: f32, freq: f32) -> f32 {
    let env = env_adsr(t, hold, 0.004, 0.45, 0.35, 0.32);
    let w = 2.0 * PI * freq * t;
    let h1 = w.sin();
    let h2 = 0.42 * (2.0 * w).sin() * (-t * 3.5).exp();
    let h3 = 0.20 * (3.0 * w).sin() * (-t * 6.0).exp();
    let h4 = 0.09 * (4.0 * w).sin() * (-t * 9.0).exp();
    (h1 + h2 + h3 + h4) * 0.65 * env
}

fn synth_bass(t: f32, hold: f32, freq: f32) -> f32 {
    let f = if freq > 260.0 { freq * 0.5 } else { freq };
    let env = env_adsr(t, hold, 0.005, 0.18, 0.65, 0.14);
    let w = 2.0 * PI * f * t;
    let sub = w.sin() * 0.8;
    let body = (2.0 * w).sin() * 0.35 * (0.4 + 0.6 * (-t * 8.0).exp());
    let grit = (3.0 * w).sin() * 0.12 * (-t * 12.0).exp();
    (sub + body + grit) * env
}

fn synth_guitar(t: f32, hold: f32, freq: f32) -> f32 {
    let env = env_adsr(t, hold, 0.003, 0.30, 0.25, 0.28);
    let w = 2.0 * PI * freq * t;
    let pluck = (w).sin() * 0.65
        + (2.0 * w).sin() * 0.38 * (-t * 4.0).exp()
        + (3.0 * w).sin() * 0.25 * (-t * 7.0).exp()
        + (5.0 * w).sin() * 0.12 * (-t * 14.0).exp();
    pluck * 0.7 * env
}

fn synth_lead_pad(t: f32, hold: f32, freq: f32) -> f32 {
    let env = env_adsr(t, hold, 0.015, 0.25, 0.72, 0.22);
    // Dois osciladores levemente desafinados (rich analog synth)
    let p1 = (t * freq).fract() * 2.0 - 1.0;
    let p2 = (t * freq * 1.005).fract() * 2.0 - 1.0;
    let warm = (2.0 * PI * freq * t).sin() * 0.45;
    ((p1 + p2) * 0.28 + warm) * env
}

fn next_noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed >> 9) as f32 / (1u32 << 23) as f32) * 2.0 - 1.0
}

fn synth_drums(t: f32, pitch: u8, seed: &mut u32) -> f32 {
    match pitch {
        // Kick (GM 35, 36)
        35 | 36 => {
            let env = (-t * 18.0).exp();
            let sweep_freq = 48.0 + 115.0 * (-t * 36.0).exp();
            (2.0 * PI * sweep_freq * t).sin() * env * 1.1
        }
        // Snare / Rim / Clap (GM 37..=40)
        37..=40 => {
            let body = (2.0 * PI * 195.0 * t).sin() * (-t * 24.0).exp() * 0.55;
            let snap = next_noise(seed) * (-t * 28.0).exp() * 0.65;
            body + snap
        }
        // Hi-Hat (GM 42, 44, 46)
        42 | 44 | 46 => {
            let decay = if pitch == 46 { 10.0 } else { 42.0 };
            let metallic = (2.0 * PI * 6800.0 * t).sin() * 0.25 + next_noise(seed) * 0.75;
            metallic * (-t * decay).exp() * 0.55
        }
        // Toms & percussao geral
        _ => {
            let base_f = 95.0 + ((pitch % 12) as f32) * 14.0;
            let env = (-t * 16.0).exp();
            (2.0 * PI * base_f * t).sin() * env * 0.8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_explorer::model::MidiTrack;

    #[test]
    fn renders_all_five_internal_instruments_and_respects_mute_and_solo() {
        let instruments = [
            InternalInstrument::Piano,
            InternalInstrument::Bass,
            InternalInstrument::Guitar,
            InternalInstrument::Drums,
            InternalInstrument::Synth,
        ];

        for inst in instruments {
            let pcm = render_single_note_preview(60, 100, inst, 44_100);
            let peak = pcm.iter().fold(0.0f32, |acc, &v| acc.max(v.abs()));
            assert!(peak > 0.05, "Instrumento {:?} nao gerou audio", inst);
        }

        // Mute / Solo em multipista
        let doc = MidiDocument {
            source_path: None,
            ppqn: 480,
            bpm: 120.0,
            time_sig_num: 4,
            time_sig_den: 4,
            tracks: vec![
                MidiTrack {
                    index: 0,
                    name: "Piano".into(),
                    channel: 0,
                    instrument: InternalInstrument::Piano,
                    muted: true,
                    solo: false,
                    notes: vec![MidiNote {
                        id: 1,
                        pitch: 60,
                        start_tick: 0,
                        duration_ticks: 480,
                        velocity: 100,
                        channel: 0,
                    }],
                },
                MidiTrack {
                    index: 1,
                    name: "Bass".into(),
                    channel: 1,
                    instrument: InternalInstrument::Bass,
                    muted: false,
                    solo: true,
                    notes: vec![MidiNote {
                        id: 2,
                        pitch: 40,
                        start_tick: 0,
                        duration_ticks: 480,
                        velocity: 100,
                        channel: 1,
                    }],
                },
            ],
        };

        assert_eq!(doc.audible_track_indices(), vec![1]);
        let rendered = render_midi_document_to_stereo(&doc, 44_100);
        assert!(rendered.iter().any(|&s| s.abs() > 0.05));
    }
}
