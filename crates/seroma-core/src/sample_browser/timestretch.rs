use std::f32::consts::PI;

/// Motor WSOLA (Waveform Similarity Overlap-Add) em Rust puro para ajuste manual de BPM
/// preservando a tonalidade original (pitch-preserving time-stretching, zero dependencia GPL).
///
/// `original_bpm` e `target_bpm`: ex. loop de 100 BPM tocado em 120 BPM (mais rapido,
/// duracao = 100 / 120 = 0.833x, mantendo exatamente a mesma afinacao).
pub fn time_stretch_stereo_bpm(
    stereo_pcm: &[f32],
    sample_rate: u32,
    original_bpm: f64,
    target_bpm: f64,
) -> Vec<f32> {
    if stereo_pcm.len() < 4 || original_bpm <= 0.0 || target_bpm <= 0.0 {
        return stereo_pcm.to_vec();
    }

    let time_scale = (original_bpm / target_bpm).clamp(0.5, 2.0);
    if (time_scale - 1.0).abs() < 0.002 {
        return stereo_pcm.to_vec();
    }

    let in_frames = stereo_pcm.len() / 2;
    // Janela de ~32 ms com overlap de 50% (Hann) -> boa qualidade para loops musicais
    let win_len = (((sample_rate as f64) * 0.032).round() as usize)
        .clamp(256, 2048)
        & !1;
    let half_win = win_len / 2;
    let search_radius = half_win / 2;

    if in_frames <= win_len + search_radius {
        return stereo_pcm.to_vec();
    }

    let out_frames = ((in_frames as f64) * time_scale).round().max(win_len as f64) as usize;
    let mut out = vec![0.0f32; out_frames * 2];
    let mut norm = vec![0.0f32; out_frames];

    let hann: Vec<f32> = (0..win_len)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / win_len as f32).cos()))
        .collect();

    let mut out_pos = 0usize;
    let mut prev_in_pos = 0usize;

    while out_pos + win_len <= out_frames {
        let ideal_in = ((out_pos as f64) / time_scale).round() as usize;
        let max_in = in_frames.saturating_sub(win_len);
        let ideal_clamped = ideal_in.min(max_in);

        let best_in = if out_pos == 0 {
            0
        } else {
            // Referencia natural: onde a janela anterior continuaria sem salto
            let natural_cont = (prev_in_pos + half_win).min(max_in);
            let search_start = ideal_clamped.saturating_sub(search_radius);
            let search_end = (ideal_clamped + search_radius).min(max_in);

            let mut best_pos = ideal_clamped;
            let mut best_score = f32::NEG_INFINITY;

            // Passo de 4 frames para busca ultrarrapida em tempo real
            let mut cand = search_start;
            while cand <= search_end {
                let mut dot = 0.0f32;
                let mut energy = 1e-6f32;
                let check_len = half_win.min(128);
                for k in (0..check_len).step_by(2) {
                    let ref_s = stereo_pcm[(natural_cont + k) * 2];
                    let cand_s = stereo_pcm[(cand + k) * 2];
                    dot += ref_s * cand_s;
                    energy += cand_s * cand_s;
                }
                let score = dot / energy.sqrt();
                if score > best_score {
                    best_score = score;
                    best_pos = cand;
                }
                cand += 4;
            }
            best_pos
        };

        for (k, &w) in hann.iter().enumerate() {
            let dst = out_pos + k;
            let src = best_in + k;
            out[dst * 2] += stereo_pcm[src * 2] * w;
            out[dst * 2 + 1] += stereo_pcm[src * 2 + 1] * w;
            norm[dst] += w;
        }

        prev_in_pos = best_in;
        out_pos += half_win;
    }

    for f in 0..out_frames {
        let n = norm[f];
        if n > 1e-4 {
            out[f * 2] = (out[f * 2] / n).clamp(-1.0, 1.0);
            out[f * 2 + 1] = (out[f * 2 + 1] / n).clamp(-1.0, 1.0);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn estimate_zero_crossing_freq(stereo: &[f32], sample_rate: u32) -> f32 {
        let frames = stereo.len() / 2;
        let start = frames / 5;
        let end = (frames * 4) / 5;
        let mut crossings = 0usize;
        for f in (start + 1)..end {
            let prev = stereo[(f - 1) * 2];
            let cur = stereo[f * 2];
            if prev <= 0.0 && cur > 0.0 {
                crossings += 1;
            }
        }
        let duration_s = (end - start) as f32 / sample_rate as f32;
        crossings as f32 / duration_s
    }

    #[test]
    fn changes_duration_for_bpm_while_preserving_pitch() {
        let sr = 44_100u32;
        let freq = 440.0f32;
        let frames = sr as usize; // 1.0s
        let mut stereo = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = (2.0 * PI * freq * i as f32 / sr as f32).sin() * 0.6;
            stereo.push(s);
            stereo.push(s);
        }

        // Acelerar de 100 BPM para 125 BPM -> duracao esperada ~0.80s, pitch mantido em ~440 Hz
        let faster = time_stretch_stereo_bpm(&stereo, sr, 100.0, 125.0);
        let faster_frames = faster.len() / 2;
        let ratio = faster_frames as f64 / frames as f64;
        assert!((ratio - 0.80).abs() < 0.02, "ratio={ratio}");

        let measured_freq = estimate_zero_crossing_freq(&faster, sr);
        assert!(
            (measured_freq - 440.0).abs() < 15.0,
            "Esperado pitch ~440Hz preservado, medido={measured_freq}Hz"
        );
    }
}
