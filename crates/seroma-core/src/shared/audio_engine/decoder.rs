use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::shared::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    Wav,
    Flac,
    Mp3,
    Ogg,
    Aiff,
}

impl AudioFormat {
    pub fn from_extension(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "wav" | "wave" => Some(Self::Wav),
            "flac" => Some(Self::Flac),
            "mp3" => Some(Self::Mp3),
            "ogg" | "oga" => Some(Self::Ogg),
            "aif" | "aiff" | "aifc" => Some(Self::Aiff),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Mp3 => "MP3",
            Self::Ogg => "OGG",
            Self::Aiff => "AIFF",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    /// Amostras intercaladas em f32 normalizadas [-1.0, 1.0].
    pub samples: Vec<f32>,
    pub duration_ms: u64,
    pub format: AudioFormat,
}

impl DecodedAudio {
    pub fn frame_count(&self) -> usize {
        if self.channels == 0 {
            return 0;
        }
        self.samples.len() / self.channels as usize
    }

    /// Converte para estereo intercalado na taxa de amostragem alvo usando interpolacao linear.
    pub fn to_stereo_resampled(&self, target_rate: u32) -> Vec<f32> {
        let frames = self.frame_count();
        if frames == 0 || self.sample_rate == 0 || target_rate == 0 {
            return Vec::new();
        }

        let ch = self.channels as usize;
        let ratio = self.sample_rate as f64 / target_rate as f64;
        let out_frames = ((frames as f64) / ratio).ceil().max(1.0) as usize;
        let mut out = Vec::with_capacity(out_frames * 2);

        for i in 0..out_frames {
            let src_pos = i as f64 * ratio;
            let idx0 = (src_pos.floor() as usize).min(frames - 1);
            let idx1 = (idx0 + 1).min(frames - 1);
            let frac = (src_pos - idx0 as f64) as f32;

            let (l0, r0) = if ch == 1 {
                let s = self.samples[idx0];
                (s, s)
            } else {
                (self.samples[idx0 * ch], self.samples[idx0 * ch + 1])
            };

            let (l1, r1) = if ch == 1 {
                let s = self.samples[idx1];
                (s, s)
            } else {
                (self.samples[idx1 * ch], self.samples[idx1 * ch + 1])
            };

            out.push(l0 + (l1 - l0) * frac);
            out.push(r0 + (r1 - r0) * frac);
        }

        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AudioHeaderInfo {
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Leitura ultrarrapida apenas dos cabecalhos (sem decodificar o audio inteiro) para que
/// abrir pastas grandes com centenas de samples seja instantaneo (<1ms por arquivo).
pub fn probe_audio_header(path: &Path) -> AudioHeaderInfo {
    let Some(format) = AudioFormat::from_extension(path) else {
        return AudioHeaderInfo::default();
    };

    match format {
        AudioFormat::Wav => probe_wav_header(path).unwrap_or_default(),
        AudioFormat::Aiff => probe_aiff_header(path).unwrap_or_default(),
        AudioFormat::Flac | AudioFormat::Mp3 | AudioFormat::Ogg => {
            probe_symphonia_header(path, format).unwrap_or_default()
        }
    }
}

fn probe_wav_header(path: &Path) -> Option<AudioHeaderInfo> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; 4096];
    let n = file.read(&mut buf).ok()?;
    buf.truncate(n);
    if buf.len() < 44 || &buf[0..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return None;
    }

    let mut pos = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_size = 0u32;

    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]);
        pos += 8;
        if id == b"fmt " && pos + 16 <= buf.len() {
            channels = u16::from_le_bytes([buf[pos + 2], buf[pos + 3]]);
            sample_rate = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]);
            bits_per_sample = u16::from_le_bytes([buf[pos + 14], buf[pos + 15]]);
        } else if id == b"data" {
            data_size = size;
            break;
        }
        let step = size as usize + (size as usize % 2);
        if pos + step > buf.len() {
            break;
        }
        pos += step;
    }

    if channels == 0 || sample_rate == 0 || bits_per_sample == 0 {
        return None;
    }
    let bytes_per_frame = (channels as u64) * (bits_per_sample as u64 / 8).max(1);
    let frames = if data_size > 0 {
        data_size as u64 / bytes_per_frame
    } else {
        let file_len = std::fs::metadata(path).ok()?.len();
        file_len.saturating_sub(44) / bytes_per_frame
    };
    let duration_ms = ((frames as u128 * 1000) / sample_rate as u128) as u64;
    Some(AudioHeaderInfo {
        duration_ms,
        sample_rate,
        channels,
    })
}

fn probe_aiff_header(path: &Path) -> Option<AudioHeaderInfo> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; 4096];
    let n = file.read(&mut buf).ok()?;
    buf.truncate(n);
    if buf.len() < 12 || &buf[0..4] != b"FORM" || (&buf[8..12] != b"AIFF" && &buf[8..12] != b"AIFC") {
        return None;
    }
    let mut pos = 12usize;
    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = u32::from_be_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize;
        pos += 8;
        if id == b"COMM" && pos + 18 <= buf.len() {
            let channels = u16::from_be_bytes([buf[pos], buf[pos + 1]]);
            let frames = u32::from_be_bytes([buf[pos + 2], buf[pos + 3], buf[pos + 4], buf[pos + 5]]) as u64;
            let mut rate_bytes = [0u8; 10];
            rate_bytes.copy_from_slice(&buf[pos + 8..pos + 18]);
            let sample_rate = parse_ieee80(&rate_bytes);
            if sample_rate > 0 {
                let duration_ms = ((frames as u128 * 1000) / sample_rate as u128) as u64;
                return Some(AudioHeaderInfo {
                    duration_ms,
                    sample_rate,
                    channels,
                });
            }
            return None;
        }
        pos += size + (size % 2);
    }
    None
}

fn probe_symphonia_header(path: &Path, format: AudioFormat) -> Option<AudioHeaderInfo> {
    use symphonia::core::codecs::CODEC_TYPE_NULL;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = File::open(path).ok()?;
    let mut hint = Hint::new();
    hint.with_extension(match format {
        AudioFormat::Flac => "flac",
        AudioFormat::Mp3 => "mp3",
        AudioFormat::Ogg => "ogg",
        AudioFormat::Wav => "wav",
        AudioFormat::Aiff => "aiff",
    });

    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;

    let track = probed
        .format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)?;

    let sample_rate = track.codec_params.sample_rate.unwrap_or(0);
    let channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(0);
    let duration_ms = match (track.codec_params.n_frames, sample_rate) {
        (Some(frames), sr) if sr > 0 => ((frames as u128 * 1000) / sr as u128) as u64,
        _ => 0,
    };
    Some(AudioHeaderInfo {
        duration_ms,
        sample_rate,
        channels,
    })
}

/// Decodifica arquivos de audio mantendo o arquivo original intacto (abertura somente leitura).
pub fn decode_audio_file(path: &Path) -> AppResult<DecodedAudio> {
    let format = AudioFormat::from_extension(path).ok_or_else(|| {
        AppError::Audio(format!(
            "Formato de audio nao suportado: {}",
            path.display()
        ))
    })?;

    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;

    match format {
        AudioFormat::Wav => decode_wav(&bytes),
        AudioFormat::Aiff => decode_aiff(&bytes),
        AudioFormat::Flac | AudioFormat::Mp3 | AudioFormat::Ogg => {
            decode_compressed_fallback(format, &bytes)
        }
    }
}

fn decode_compressed_fallback(format: AudioFormat, bytes: &[u8]) -> AppResult<DecodedAudio> {
    use std::io::Cursor;
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error as SymphoniaError;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let mut hint = Hint::new();
    hint.with_extension(match format {
        AudioFormat::Flac => "flac",
        AudioFormat::Mp3 => "mp3",
        AudioFormat::Ogg => "ogg",
        AudioFormat::Wav => "wav",
        AudioFormat::Aiff => "aiff",
    });

    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| AppError::Audio(format!("Falha ao abrir {}: {e}", format.label())))?;

    let mut format_reader = probed.format;
    let track = format_reader
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| AppError::Audio(format!("Nenhuma pista de audio em {}", format.label())))?;

    let track_id = track.id;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(2);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| AppError::Audio(format!("Codec {} indisponivel: {e}", format.label())))?;

    let mut samples: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format_reader.next_packet() {
            Ok(pkt) => pkt,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(err) => {
                return Err(AppError::Audio(format!(
                    "Erro lendo pacote {}: {err}",
                    format.label()
                )));
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                sample_rate = spec.rate;
                channels = spec.channels.count() as u16;
                let buf = sample_buf
                    .get_or_insert_with(|| SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
                buf.copy_interleaved_ref(decoded);
                samples.extend_from_slice(buf.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(_)) => break,
            Err(err) => {
                return Err(AppError::Audio(format!(
                    "Erro decodificando {}: {err}",
                    format.label()
                )));
            }
        }
    }

    let ch = channels.max(1) as usize;
    let frames = samples.len() / ch;
    let duration_ms = if sample_rate > 0 {
        ((frames as u128 * 1000) / sample_rate as u128) as u64
    } else {
        0
    };

    Ok(DecodedAudio {
        sample_rate,
        channels: channels.max(1),
        samples,
        duration_ms,
        format,
    })
}

pub fn decode_wav(bytes: &[u8]) -> AppResult<DecodedAudio> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(AppError::Audio("Arquivo WAV invalido (cabecalho RIFF/WAVE)".into()));
    }

    let mut pos = 12usize;
    let mut audio_format: u16 = 0;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        pos += 8;

        if pos + chunk_size > bytes.len() {
            // Tolera chunk truncado no final se for o chunk data
            if chunk_id == b"data" {
                data_slice = Some(&bytes[pos..]);
            }
            break;
        }

        let chunk = &bytes[pos..pos + chunk_size];
        if chunk_id == b"fmt " && chunk.len() >= 16 {
            let mut fmt_tag = u16::from_le_bytes([chunk[0], chunk[1]]);
            channels = u16::from_le_bytes([chunk[2], chunk[3]]);
            sample_rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            bits_per_sample = u16::from_le_bytes([chunk[14], chunk[15]]);

            // WAVE_FORMAT_EXTENSIBLE (0xFFFE): subformat esta no byte 24..26
            if fmt_tag == 0xFFFE && chunk.len() >= 26 {
                fmt_tag = u16::from_le_bytes([chunk[24], chunk[25]]);
            }
            audio_format = fmt_tag;
        } else if chunk_id == b"data" {
            data_slice = Some(chunk);
        }

        // Chunks RIFF sao alinhados em 2 bytes
        pos += chunk_size + (chunk_size % 2);
    }

    let data = data_slice.ok_or_else(|| AppError::Audio("WAV sem chunk 'data'".into()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(AppError::Audio("WAV sem parametros validos em 'fmt '".into()));
    }

    let samples = match (audio_format, bits_per_sample) {
        (1, 16) => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0)
            .collect::<Vec<f32>>(),
        (1, 24) => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|b| {
                let sign = if b[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                let val = i32::from_le_bytes([b[0], b[1], b[2], sign]);
                val as f32 / 8_388_608.0
            })
            .collect::<Vec<f32>>(),
        (1, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| i32::from_le_bytes(*b) as f32 / 2_147_483_648.0)
            .collect::<Vec<f32>>(),
        (3, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b).clamp(-1.0, 1.0))
            .collect::<Vec<f32>>(),
        _ => {
            return Err(AppError::Audio(format!(
                "Formato WAV nao suportado (tag={audio_format}, bits={bits_per_sample})"
            )))
        }
    };

    let frames = samples.len() / channels as usize;
    let duration_ms = ((frames as u128 * 1000) / sample_rate as u128) as u64;

    Ok(DecodedAudio {
        sample_rate,
        channels,
        samples,
        duration_ms,
        format: AudioFormat::Wav,
    })
}

fn parse_ieee80(bytes: &[u8; 10]) -> u32 {
    let expon = (((bytes[0] & 0x7F) as i32) << 8) | (bytes[1] as i32);
    let hi_mant = u32::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
    let lo_mant = u32::from_be_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
    if expon == 0 && hi_mant == 0 && lo_mant == 0 {
        return 0;
    }
    let exp = expon - 16383;
    let val = (hi_mant as f64) * 2.0_f64.powi(exp - 31)
        + (lo_mant as f64) * 2.0_f64.powi(exp - 63);
    val.round().max(0.0) as u32
}

pub fn decode_aiff(bytes: &[u8]) -> AppResult<DecodedAudio> {
    if bytes.len() < 12 || &bytes[0..4] != b"FORM" || (&bytes[8..12] != b"AIFF" && &bytes[8..12] != b"AIFC") {
        return Err(AppError::Audio("Arquivo AIFF invalido".into()));
    }

    let mut pos = 12usize;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut ssnd_data: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_be_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        pos += 8;
        if pos + chunk_size > bytes.len() {
            break;
        }
        let chunk = &bytes[pos..pos + chunk_size];

        if chunk_id == b"COMM" && chunk.len() >= 18 {
            channels = u16::from_be_bytes([chunk[0], chunk[1]]);
            bits_per_sample = u16::from_be_bytes([chunk[6], chunk[7]]);
            let mut rate_bytes = [0u8; 10];
            rate_bytes.copy_from_slice(&chunk[8..18]);
            sample_rate = parse_ieee80(&rate_bytes);
        } else if chunk_id == b"SSND" && chunk.len() >= 8 {
            let offset = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
            let start = 8 + offset;
            if start <= chunk.len() {
                ssnd_data = Some(&chunk[start..]);
            }
        }

        pos += chunk_size + (chunk_size % 2);
    }

    let data = ssnd_data.ok_or_else(|| AppError::Audio("AIFF sem chunk 'SSND'".into()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(AppError::Audio("AIFF sem parametros validos em 'COMM'".into()));
    }

    let samples = match bits_per_sample {
        16 => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_be_bytes(*b) as f32 / 32768.0)
            .collect::<Vec<f32>>(),
        24 => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|b| {
                let sign = if b[0] & 0x80 != 0 { 0xFF } else { 0x00 };
                let val = i32::from_be_bytes([b[2], b[1], b[0], sign]);
                val as f32 / 8_388_608.0
            })
            .collect::<Vec<f32>>(),
        _ => {
            return Err(AppError::Audio(format!(
                "AIFF {bits_per_sample}-bit nao suportado"
            )))
        }
    };

    let frames = samples.len() / channels as usize;
    let duration_ms = ((frames as u128 * 1000) / sample_rate as u128) as u64;

    Ok(DecodedAudio {
        sample_rate,
        channels,
        samples,
        duration_ms,
        format: AudioFormat::Aiff,
    })
}

/// Utilitario de escrita WAV PCM 16-bit (usado para testes e fixtures sinteticas).
pub fn encode_wav_pcm16(samples: &[f32], sample_rate: u32, channels: u16) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels * 2;

    let mut out = Vec::with_capacity((44 + data_bytes) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn decodes_wav_16bit_and_resamples_to_stereo() {
        let sr = 44_100u32;
        let sine: Vec<f32> = (0..4410)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / sr as f32).sin() * 0.5)
            .collect();
        let bytes = encode_wav_pcm16(&sine, sr, 1);

        let decoded = decode_wav(&bytes).expect("decode wav 16");
        assert_eq!(decoded.sample_rate, 44_100);
        assert_eq!(decoded.channels, 1);
        assert_eq!(decoded.duration_ms, 100);
        assert_eq!(decoded.samples.len(), 4410);

        let stereo48 = decoded.to_stereo_resampled(48_000);
        assert!(stereo48.len() >= 9590 && stereo48.len() <= 9610);
    }

    #[test]
    fn decodes_wav_24bit_and_32bit_float() {
        // 32-bit float WAV
        let sr = 48_000u32;
        let input = [0.25f32, -0.5, 0.75, -0.25];
        let mut bytes = Vec::new();
        let data_len = (input.len() * 4) as u32;
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&sr.to_le_bytes());
        bytes.extend_from_slice(&(sr * 8).to_le_bytes());
        bytes.extend_from_slice(&8u16.to_le_bytes());
        bytes.extend_from_slice(&32u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for s in input {
            bytes.extend_from_slice(&s.to_le_bytes());
        }

        let decoded = decode_wav(&bytes).expect("decode wav 32f");
        assert_eq!(decoded.channels, 2);
        assert!((decoded.samples[0] - 0.25).abs() < 1e-6);
        assert!((decoded.samples[1] + 0.5).abs() < 1e-6);

        // 24-bit PCM WAV
        let mut bytes24 = Vec::new();
        let pcm24: [u8; 6] = [0x00, 0x00, 0x40, 0x00, 0x00, 0xC0]; // +0.5, -0.5
        bytes24.extend_from_slice(b"RIFF");
        bytes24.extend_from_slice(&(36 + 6u32).to_le_bytes());
        bytes24.extend_from_slice(b"WAVE");
        bytes24.extend_from_slice(b"fmt ");
        bytes24.extend_from_slice(&16u32.to_le_bytes());
        bytes24.extend_from_slice(&1u16.to_le_bytes());
        bytes24.extend_from_slice(&1u16.to_le_bytes());
        bytes24.extend_from_slice(&44100u32.to_le_bytes());
        bytes24.extend_from_slice(&(44100u32 * 3).to_le_bytes());
        bytes24.extend_from_slice(&3u16.to_le_bytes());
        bytes24.extend_from_slice(&24u16.to_le_bytes());
        bytes24.extend_from_slice(b"data");
        bytes24.extend_from_slice(&6u32.to_le_bytes());
        bytes24.extend_from_slice(&pcm24);

        let dec24 = decode_wav(&bytes24).expect("decode wav 24");
        assert!((dec24.samples[0] - 0.5).abs() < 0.001);
        assert!((dec24.samples[1] + 0.5).abs() < 0.001);
    }

    #[test]
    fn decodes_aiff_16bit() {
        let mut bytes = Vec::new();
        let comm_size = 18u32;
        let ssnd_size = 8u32 + 4u32; // 2 samples 16-bit
        let form_size = 4 + 8 + comm_size + 8 + ssnd_size;
        bytes.extend_from_slice(b"FORM");
        bytes.extend_from_slice(&form_size.to_be_bytes());
        bytes.extend_from_slice(b"AIFF");
        bytes.extend_from_slice(b"COMM");
        bytes.extend_from_slice(&comm_size.to_be_bytes());
        bytes.extend_from_slice(&1u16.to_be_bytes()); // mono
        bytes.extend_from_slice(&2u32.to_be_bytes()); // frames
        bytes.extend_from_slice(&16u16.to_be_bytes()); // 16-bit
        // 44100 Hz em IEEE 80-bit extended: 0x400E AC44 0000 0000 0000
        bytes.extend_from_slice(&[0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
        bytes.extend_from_slice(b"SSND");
        bytes.extend_from_slice(&ssnd_size.to_be_bytes());
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes.extend_from_slice(&16384i16.to_be_bytes());
        bytes.extend_from_slice(&(-16384i16).to_be_bytes());

        let dec = decode_aiff(&bytes).expect("decode aiff");
        assert_eq!(dec.sample_rate, 44_100);
        assert_eq!(dec.channels, 1);
        assert!((dec.samples[0] - 0.5).abs() < 0.001);
        assert!((dec.samples[1] + 0.5).abs() < 0.001);
    }
}
