use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::sample_browser::timestretch::time_stretch_stereo_bpm;
use crate::shared::audio_engine::decoder::decode_audio_file;
use crate::shared::audio_engine::AudioEngine;
use crate::shared::error::AppResult;

/// Maquina de estados do reprodutor de samples implementando a DEC-01 (Modo A):
/// - Quando `audition_active` e true, navegar com setas cima/baixo interrompe o anterior
///   e reproduz o novo automaticamente.
/// - Quando pausado/parado, as setas navegam silenciosamente.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SampleTransportState {
    pub audition_active: bool,
    pub selected_index: Option<usize>,
    pub selected_path: Option<String>,
    pub loop_enabled: bool,
}

#[derive(Default)]
pub struct SampleBrowserPlayer {
    state: SampleTransportState,
}

impl SampleBrowserPlayer {
    pub fn state(&self) -> SampleTransportState {
        self.state.clone()
    }

    pub fn select_and_play(
        &mut self,
        engine: &AudioEngine,
        index: usize,
        path: &Path,
    ) -> AppResult<SampleTransportState> {
        self.state.selected_index = Some(index);
        self.state.selected_path = Some(path.to_string_lossy().to_string());
        self.state.audition_active = true;
        engine.play_file(path, self.state.loop_enabled)?;
        Ok(self.state())
    }

    pub fn play_with_manual_bpm(
        &mut self,
        engine: &AudioEngine,
        index: usize,
        path: &Path,
        original_bpm: f64,
        target_bpm: f64,
    ) -> AppResult<SampleTransportState> {
        self.state.selected_index = Some(index);
        self.state.selected_path = Some(path.to_string_lossy().to_string());
        self.state.audition_active = true;
        let decoded = decode_audio_file(path)?;
        let stereo = decoded.to_stereo_resampled(engine.output_sample_rate());
        let stretched = time_stretch_stereo_bpm(
            &stereo,
            engine.output_sample_rate(),
            original_bpm,
            target_bpm,
        );
        engine.play_stereo_pcm(stretched, self.state.loop_enabled)?;
        Ok(self.state())
    }

    pub fn select_silent(&mut self, index: usize, path: &Path) -> SampleTransportState {
        self.state.selected_index = Some(index);
        self.state.selected_path = Some(path.to_string_lossy().to_string());
        self.state()
    }

    pub fn toggle_play_pause(
        &mut self,
        engine: &AudioEngine,
    ) -> AppResult<SampleTransportState> {
        if self.state.audition_active {
            self.stop(engine)
        } else if let Some(path_str) = self.state.selected_path.clone() {
            self.state.audition_active = true;
            engine.play_file(Path::new(&path_str), self.state.loop_enabled)?;
            Ok(self.state())
        } else {
            Ok(self.state())
        }
    }

    pub fn stop(&mut self, engine: &AudioEngine) -> AppResult<SampleTransportState> {
        self.state.audition_active = false;
        engine.stop()?;
        Ok(self.state())
    }

    pub fn set_loop(
        &mut self,
        engine: &AudioEngine,
        enabled: bool,
    ) -> AppResult<SampleTransportState> {
        self.state.loop_enabled = enabled;
        engine.set_loop(enabled)?;
        Ok(self.state())
    }

    /// Navegacao por teclado (DEC-01 Modo A):
    /// `delta = +1` (seta para baixo), `delta = -1` (seta para cima).
    pub fn navigate_by_keyboard(
        &mut self,
        engine: &AudioEngine,
        list: &[PathBuf],
        delta: isize,
    ) -> AppResult<SampleTransportState> {
        if list.is_empty() {
            return Ok(self.state());
        }

        let next_idx = match self.state.selected_index {
            Some(cur) => {
                let target = cur as isize + delta;
                target.clamp(0, (list.len() - 1) as isize) as usize
            }
            None => 0,
        };

        let next_path = &list[next_idx];
        self.state.selected_index = Some(next_idx);
        self.state.selected_path = Some(next_path.to_string_lossy().to_string());

        if self.state.audition_active {
            engine.play_file(next_path, self.state.loop_enabled)?;
        }

        Ok(self.state())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::audio_engine::decoder::encode_wav_pcm16;
    use tempfile::tempdir;

    #[test]
    fn mode_a_autoplays_while_active_and_navigates_silently_when_paused() {
        let dir = tempdir().expect("tempdir");
        let p0 = dir.path().join("01_kick.wav");
        let p1 = dir.path().join("02_snare.wav");
        let p2 = dir.path().join("03_hat.wav");
        std::fs::write(&p0, encode_wav_pcm16(&vec![0.5; 2205], 44_100, 1)).expect("p0");
        std::fs::write(&p1, encode_wav_pcm16(&vec![0.3; 2205], 44_100, 1)).expect("p1");
        std::fs::write(&p2, encode_wav_pcm16(&vec![0.2; 2205], 44_100, 1)).expect("p2");

        let list = vec![p0.clone(), p1.clone(), p2.clone()];
        let engine = AudioEngine::new_headless(48_000);
        let mut player = SampleBrowserPlayer::default();

        // Inicia reproducao no item 0
        let s0 = player.select_and_play(&engine, 0, &p0).expect("play 0");
        assert!(s0.audition_active);
        let gen0 = engine.metrics().expect("m0").generation;

        // Seta para baixo: seleciona item 1 e reproduz automaticamente (Modo A)
        let s1 = player.navigate_by_keyboard(&engine, &list, 1).expect("down");
        assert_eq!(s1.selected_index, Some(1));
        assert!(s1.audition_active);
        let gen1 = engine.metrics().expect("m1").generation;
        assert!(gen1 > gen0);

        // Seta para cima: volta para item 0 reproduzindo automaticamente
        let s_up = player.navigate_by_keyboard(&engine, &list, -1).expect("up");
        assert_eq!(s_up.selected_index, Some(0));
        assert!(engine.metrics().expect("m2").generation > gen1);

        // Pausa/para reproducao: agora setas navegam silenciosamente
        let s_stop = player.stop(&engine).expect("stop");
        assert!(!s_stop.audition_active);
        let gen_after_stop = engine.metrics().expect("m3").generation;

        let s_silent = player
            .navigate_by_keyboard(&engine, &list, 1)
            .expect("silent down");
        assert_eq!(s_silent.selected_index, Some(1));
        assert!(!s_silent.audition_active);
        assert_eq!(engine.metrics().expect("m4").generation, gen_after_stop);
    }
}
