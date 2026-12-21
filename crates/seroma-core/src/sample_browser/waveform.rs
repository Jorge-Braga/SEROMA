use std::path::Path;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::shared::audio_engine::decoder::decode_audio_file;
use crate::shared::error::AppResult;
use crate::shared::storage::Storage;

pub const MINI_WAVEFORM_BUCKETS: usize = 64;
pub const DETAIL_WAVEFORM_BUCKETS: usize = 512;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveformData {
    pub buckets: usize,
    /// Pares [min, max] em [-1.0, 1.0] para cada coluna visual da waveform.
    pub peaks: Vec<[f32; 2]>,
    pub from_cache: bool,
}

/// Calcula picos min/max mono-mixados a partir de amostras intercaladas.
pub fn compute_waveform_peaks(samples: &[f32], channels: u16, buckets: usize) -> Vec<[f32; 2]> {
    let ch = channels.max(1) as usize;
    let total_frames = samples.len() / ch;
    if total_frames == 0 || buckets == 0 {
        return vec![[0.0, 0.0]; buckets];
    }

    let mut peaks = Vec::with_capacity(buckets);
    for b in 0..buckets {
        let start = (b * total_frames) / buckets;
        let end = (((b + 1) * total_frames) / buckets).max(start + 1).min(total_frames);
        let mut min_v = 1.0f32;
        let mut max_v = -1.0f32;

        for f in start..end {
            let mut mono = 0.0f32;
            for c in 0..ch {
                mono += samples[f * ch + c];
            }
            mono /= ch as f32;
            if mono < min_v {
                min_v = mono;
            }
            if mono > max_v {
                max_v = mono;
            }
        }
        if min_v > max_v {
            peaks.push([0.0, 0.0]);
        } else {
            peaks.push([min_v.clamp(-1.0, 1.0), max_v.clamp(-1.0, 1.0)]);
        }
    }
    peaks
}

pub fn encode_peaks_blob(peaks: &[[f32; 2]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(peaks.len() * 8);
    for &[min_v, max_v] in peaks {
        out.extend_from_slice(&min_v.to_le_bytes());
        out.extend_from_slice(&max_v.to_le_bytes());
    }
    out
}

pub fn decode_peaks_blob(blob: &[u8]) -> Vec<[f32; 2]> {
    blob.as_chunks::<8>()
        .0
        .iter()
        .map(|chunk| {
            let min_v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let max_v = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            [min_v, max_v]
        })
        .collect()
}

/// Busca a waveform no cache SQLite pelo fingerprint; se ausente ou desatualizada, calcula e persiste.
pub fn get_or_compute_waveform(
    storage: &Storage,
    sample_id: i64,
    path: &Path,
    fingerprint: &str,
    buckets: usize,
) -> AppResult<WaveformData> {
    let cached: Option<(String, Vec<u8>)> = {
        let conn = storage.lock_conn()?;
        conn.query_row(
            "SELECT fingerprint, peaks_blob FROM waveform_cache WHERE sample_id = ?1 AND buckets = ?2",
            params![sample_id, buckets as i64],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
    };

    if let Some((cached_fp, blob)) = cached {
        if cached_fp == fingerprint {
            let peaks = decode_peaks_blob(&blob);
            if peaks.len() == buckets {
                return Ok(WaveformData {
                    buckets,
                    peaks,
                    from_cache: true,
                });
            }
        }
    }

    let decoded = decode_audio_file(path)?;
    let peaks = compute_waveform_peaks(&decoded.samples, decoded.channels, buckets);
    let blob = encode_peaks_blob(&peaks);

    {
        let conn = storage.lock_conn()?;
        conn.execute(
            "
            INSERT INTO waveform_cache (sample_id, buckets, fingerprint, peaks_blob, updated_at)
            VALUES (?1, ?2, ?3, ?4, datetime('now'))
            ON CONFLICT(sample_id, buckets) DO UPDATE SET
                fingerprint = excluded.fingerprint,
                peaks_blob = excluded.peaks_blob,
                updated_at = excluded.updated_at
            ",
            params![sample_id, buckets as i64, fingerprint, blob],
        )?;
    }

    Ok(WaveformData {
        buckets,
        peaks,
        from_cache: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_and_roundtrips_waveform_peaks_blob() {
        let mut samples = Vec::new();
        for i in 0..1024 {
            let v = if i % 2 == 0 { 0.75 } else { -0.5 };
            samples.push(v);
        }
        let peaks = compute_waveform_peaks(&samples, 1, MINI_WAVEFORM_BUCKETS);
        assert_eq!(peaks.len(), MINI_WAVEFORM_BUCKETS);
        assert!((peaks[0][0] + 0.5).abs() < 1e-5);
        assert!((peaks[0][1] - 0.75).abs() < 1e-5);

        let blob = encode_peaks_blob(&peaks);
        let decoded = decode_peaks_blob(&blob);
        assert_eq!(decoded, peaks);
    }
}
