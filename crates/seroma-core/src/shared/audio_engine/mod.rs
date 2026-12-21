pub mod decoder;
pub mod mixer;
pub mod wasapi;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::shared::audio_engine::decoder::{decode_audio_file, DecodedAudio};
use crate::shared::audio_engine::mixer::{AudioMetrics, AudioMixer, PlaybackStartMode};
use crate::shared::audio_engine::wasapi::platform::WarmAudioOutput;
use crate::shared::error::{AppError, AppResult};

pub struct AudioEngine {
    mixer: Arc<Mutex<AudioMixer>>,
    _output: Option<WarmAudioOutput>,
    output_sample_rate: u32,
    output_warning: Option<String>,
}

impl AudioEngine {
    /// Inicializa o motor com stream WASAPI aquecido.
    /// Caso o dispositivo esteja indisponivel (ex.: ambiente headless ou ASIO exclusivo),
    /// mantem o motor operacional em modo silencioso registrando diagnostico claro.
    pub fn new_warm() -> Self {
        let mixer = Arc::new(Mutex::new(AudioMixer::new(48_000)));
        match WarmAudioOutput::start(Arc::clone(&mixer)) {
            Ok(output) => {
                let sr = output.sample_rate;
                Self {
                    mixer,
                    _output: Some(output),
                    output_sample_rate: sr,
                    output_warning: None,
                }
            }
            Err(err) => Self {
                mixer,
                _output: None,
                output_sample_rate: 48_000,
                output_warning: Some(err.to_string()),
            },
        }
    }

    /// Construtor deterministico para testes automatizados sem abrir hardware real.
    pub fn new_headless(sample_rate: u32) -> Self {
        Self {
            mixer: Arc::new(Mutex::new(AudioMixer::new(sample_rate))),
            _output: None,
            output_sample_rate: sample_rate,
            output_warning: None,
        }
    }

    pub fn output_sample_rate(&self) -> u32 {
        self.output_sample_rate
    }

    pub fn output_warning(&self) -> Option<&str> {
        self.output_warning.as_deref()
    }

    pub fn play_file(&self, path: &Path, loop_enabled: bool) -> AppResult<AudioMetrics> {
        let started = Instant::now();
        let generation = {
            let guard = self
                .mixer
                .lock()
                .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
            guard.next_generation()
        };

        let decoded = decode_audio_file(path)?;
        self.trigger_decoded(&decoded, loop_enabled, generation, started)
    }

    pub fn play_decoded(
        &self,
        decoded: &DecodedAudio,
        loop_enabled: bool,
    ) -> AppResult<AudioMetrics> {
        let started = Instant::now();
        let generation = {
            let guard = self
                .mixer
                .lock()
                .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
            guard.next_generation()
        };
        self.trigger_decoded(decoded, loop_enabled, generation, started)
    }

    pub fn play_stereo_pcm(
        &self,
        stereo_pcm: Vec<f32>,
        loop_enabled: bool,
    ) -> AppResult<AudioMetrics> {
        let started = Instant::now();
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        let generation = guard.next_generation();
        guard.trigger_stereo(
            stereo_pcm,
            loop_enabled,
            generation,
            started,
            PlaybackStartMode::Immediate,
        );
        Ok(guard.metrics())
    }

    fn trigger_decoded(
        &self,
        decoded: &DecodedAudio,
        loop_enabled: bool,
        generation: u64,
        started: Instant,
    ) -> AppResult<AudioMetrics> {
        let stereo = decoded.to_stereo_resampled(self.output_sample_rate);
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        guard.trigger_stereo(
            stereo,
            loop_enabled,
            generation,
            started,
            PlaybackStartMode::Immediate,
        );
        Ok(guard.metrics())
    }

    pub fn stop(&self) -> AppResult<()> {
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        guard.stop();
        Ok(())
    }

    pub fn set_volume(&self, volume: f32) -> AppResult<()> {
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        guard.set_volume(volume);
        Ok(())
    }

    pub fn set_loop(&self, enabled: bool) -> AppResult<()> {
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        guard.set_loop(enabled);
        Ok(())
    }

    pub fn seek_ratio(&self, ratio: f32) -> AppResult<()> {
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        guard.seek_ratio(ratio);
        Ok(())
    }

    pub fn metrics(&self) -> AppResult<AudioMetrics> {
        let guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        Ok(guard.metrics())
    }

    pub fn render_test_block(&self, frames: usize) -> AppResult<Vec<f32>> {
        let mut buf = vec![0.0f32; frames * 2];
        let mut guard = self
            .mixer
            .lock()
            .map_err(|_| AppError::Audio("Lock do mixer corrompido".into()))?;
        guard.render_into(&mut buf);
        Ok(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio_engine::decoder::encode_wav_pcm16;
    use tempfile::tempdir;

    #[test]
    fn plays_wav_file_under_100ms_trigger_latency_without_modifying_original() {
        let dir = tempdir().expect("tempdir");
        let wav_path = dir.path().join("kick_124bpm.wav");
        let samples = vec![0.4f32; 4410];
        let bytes = encode_wav_pcm16(&samples, 44_100, 1);
        std::fs::write(&wav_path, &bytes).expect("write fixture");

        let engine = AudioEngine::new_headless(48_000);
        let metrics = engine.play_file(&wav_path, false).expect("play wav");
        assert!(metrics.is_playing);
        assert!(
            metrics.last_trigger_latency_ms < 100.0,
            "Latencia excedeu meta de 100ms: {}ms",
            metrics.last_trigger_latency_ms
        );

        let block = engine.render_test_block(256).expect("render");
        assert!(block.iter().any(|&v| v.abs() > 0.01));

        // Original intacto
        assert_eq!(std::fs::read(&wav_path).expect("read original"), bytes);
    }
}
