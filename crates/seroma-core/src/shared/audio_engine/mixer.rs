use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};

/// Estrategia de inicio da reproducao (DEC-01).
/// Modo A usa Immediate; BeatSynced fica reservado para evolucao futura (Modo B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStartMode {
    Immediate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMetrics {
    pub output_sample_rate: u32,
    pub last_trigger_latency_ms: f64,
    pub generation: u64,
    pub is_playing: bool,
    pub position_ratio: f32,
    pub loop_enabled: bool,
    pub volume: f32,
}

struct ActiveVoice {
    /// PCM estereo intercalado ja na taxa do dispositivo.
    stereo_pcm: Vec<f32>,
    frame_cursor: usize,
    loop_enabled: bool,
    fade_in_frames: usize,
    fade_in_pos: usize,
}

struct FadingVoice {
    stereo_pcm: Vec<f32>,
    frame_cursor: usize,
    remaining_frames: usize,
    total_fade_frames: usize,
}

/// Mixer em tempo real com micro-fade anti-click (~4ms) e descarte de geracoes obsoletas.
pub struct AudioMixer {
    sample_rate: u32,
    fade_frames: usize,
    volume: f32,
    active: Option<ActiveVoice>,
    fading_out: Option<FadingVoice>,
    current_generation: AtomicU64,
    last_latency_us: AtomicU64,
}

impl AudioMixer {
    pub fn new(sample_rate: u32) -> Self {
        // 4 ms de micro-fade evita estalos (clicks/pops) mantendo ataque musical imediato.
        let fade_frames = ((sample_rate as f32) * 0.004).round().max(16.0) as usize;
        Self {
            sample_rate,
            fade_frames,
            volume: 0.85,
            active: None,
            fading_out: None,
            current_generation: AtomicU64::new(0),
            last_latency_us: AtomicU64::new(0),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Incrementa e retorna a geracao atual para cancelar disparos anteriores em rajada.
    pub fn next_generation(&self) -> u64 {
        self.current_generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn current_generation(&self) -> u64 {
        self.current_generation.load(Ordering::SeqCst)
    }

    /// Carrega um novo buffer estereo caso sua geracao ainda seja a mais recente.
    /// Retorna true se aplicado, false se descartado por ja haver selecao mais nova.
    pub fn trigger_stereo(
        &mut self,
        stereo_pcm: Vec<f32>,
        loop_enabled: bool,
        generation: u64,
        started_at: Instant,
        _mode: PlaybackStartMode,
    ) -> bool {
        if generation < self.current_generation.load(Ordering::SeqCst) {
            return false;
        }

        // Move a voz anterior para micro-fade-out suave (anti-click)
        if let Some(prev) = self.active.take() {
            self.fading_out = Some(FadingVoice {
                stereo_pcm: prev.stereo_pcm,
                frame_cursor: prev.frame_cursor,
                remaining_frames: self.fade_frames,
                total_fade_frames: self.fade_frames,
            });
        }

        self.active = Some(ActiveVoice {
            stereo_pcm,
            frame_cursor: 0,
            loop_enabled,
            fade_in_frames: self.fade_frames,
            fade_in_pos: 0,
        });

        let elapsed_us = started_at.elapsed().as_micros() as u64;
        self.last_latency_us.store(elapsed_us, Ordering::Relaxed);
        true
    }

    pub fn stop(&mut self) {
        self.next_generation();
        if let Some(prev) = self.active.take() {
            self.fading_out = Some(FadingVoice {
                stereo_pcm: prev.stereo_pcm,
                frame_cursor: prev.frame_cursor,
                remaining_frames: self.fade_frames,
                total_fade_frames: self.fade_frames,
            });
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.5);
    }

    pub fn set_loop(&mut self, enabled: bool) {
        if let Some(voice) = self.active.as_mut() {
            voice.loop_enabled = enabled;
        }
    }

    pub fn seek_ratio(&mut self, ratio: f32) {
        if let Some(voice) = self.active.as_mut() {
            let total_frames = voice.stereo_pcm.len() / 2;
            if total_frames > 0 {
                let target = ((total_frames - 1) as f32 * ratio.clamp(0.0, 1.0)).round() as usize;
                voice.frame_cursor = target;
                voice.fade_in_pos = 0;
            }
        }
    }

    pub fn metrics(&self) -> AudioMetrics {
        let (is_playing, position_ratio, loop_enabled) = match &self.active {
            Some(v) => {
                let total = (v.stereo_pcm.len() / 2).max(1);
                (true, (v.frame_cursor as f32 / total as f32).clamp(0.0, 1.0), v.loop_enabled)
            }
            None => (false, 0.0, false),
        };
        AudioMetrics {
            output_sample_rate: self.sample_rate,
            last_trigger_latency_ms: self.last_latency_us.load(Ordering::Relaxed) as f64 / 1000.0,
            generation: self.current_generation(),
            is_playing,
            position_ratio,
            loop_enabled,
            volume: self.volume,
        }
    }

    /// Renderiza `out_stereo` (intercalado L/R) sem alocacoes na thread de audio.
    pub fn render_into(&mut self, out_stereo: &mut [f32]) {
        out_stereo.fill(0.0);
        let frames = out_stereo.len() / 2;

        // 1) Voz anterior em fade-out anti-click
        if let Some(mut fade) = self.fading_out.take() {
            let total_src = fade.stereo_pcm.len() / 2;
            for f in 0..frames {
                if fade.remaining_frames == 0 || fade.frame_cursor >= total_src {
                    break;
                }
                let gain = fade.remaining_frames as f32 / fade.total_fade_frames as f32;
                let s_idx = fade.frame_cursor * 2;
                out_stereo[f * 2] += fade.stereo_pcm[s_idx] * gain * self.volume;
                out_stereo[f * 2 + 1] += fade.stereo_pcm[s_idx + 1] * gain * self.volume;
                fade.frame_cursor += 1;
                fade.remaining_frames -= 1;
            }
            if fade.remaining_frames > 0 && fade.frame_cursor < total_src {
                self.fading_out = Some(fade);
            }
        }

        // 2) Voz ativa com micro-fade-in
        let mut finished = false;
        if let Some(voice) = self.active.as_mut() {
            let total_src = voice.stereo_pcm.len() / 2;
            if total_src == 0 {
                finished = true;
            } else {
                for f in 0..frames {
                    if voice.frame_cursor >= total_src {
                        if voice.loop_enabled {
                            voice.frame_cursor = 0;
                        } else {
                            finished = true;
                            break;
                        }
                    }

                    let gain = if voice.fade_in_pos < voice.fade_in_frames {
                        let g = voice.fade_in_pos as f32 / voice.fade_in_frames as f32;
                        voice.fade_in_pos += 1;
                        g
                    } else {
                        1.0
                    };

                    let s_idx = voice.frame_cursor * 2;
                    out_stereo[f * 2] += voice.stereo_pcm[s_idx] * gain * self.volume;
                    out_stereo[f * 2 + 1] += voice.stereo_pcm[s_idx + 1] * gain * self.volume;
                    voice.frame_cursor += 1;
                }
            }
        }
        if finished {
            self.active = None;
        }

        // Soft clip de protecao
        for sample in out_stereo.iter_mut() {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_switch_applies_anti_click_crossfade_and_discards_stale_generations() {
        let mut mixer = AudioMixer::new(48_000);
        mixer.set_volume(1.0);

        let g1 = mixer.next_generation();
        let dc_pos = vec![0.8f32; 4800 * 2];
        assert!(mixer.trigger_stereo(
            dc_pos,
            false,
            g1,
            Instant::now(),
            PlaybackStartMode::Immediate
        ));

        let mut warmup = vec![0.0f32; 512 * 2];
        mixer.render_into(&mut warmup);
        let last_before_switch = warmup[warmup.len() - 2];
        assert!((last_before_switch - 0.8).abs() < 0.01);

        // Simula rajada: g2 e g3 disparadas antes de g2 ser entregue
        let g2 = mixer.next_generation();
        let g3 = mixer.next_generation();
        assert!(!mixer.trigger_stereo(
            vec![0.1f32; 1000],
            false,
            g2,
            Instant::now(),
            PlaybackStartMode::Immediate
        ));

        let dc_neg = vec![-0.8f32; 4800 * 2];
        let t0 = Instant::now();
        assert!(mixer.trigger_stereo(
            dc_neg,
            false,
            g3,
            t0,
            PlaybackStartMode::Immediate
        ));

        let metrics = mixer.metrics();
        assert!(metrics.last_trigger_latency_ms < 100.0);

        let mut transition = vec![0.0f32; 512 * 2];
        mixer.render_into(&mut transition);

        // Verifica que nao houve salto abrupto (estalo) de +0.8 direto para -0.8
        let mut prev = last_before_switch;
        let mut max_step = 0.0f32;
        for f in 0..512 {
            let cur = transition[f * 2];
            max_step = max_step.max((cur - prev).abs());
            prev = cur;
        }
        assert!(
            max_step < 0.05,
            "Esperado crossfade suave sem estalo; max_step={max_step}"
        );
    }
}
