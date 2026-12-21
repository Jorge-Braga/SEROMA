//! Saida de audio nativa Windows WASAPI Shared Mode aquecida em thread dedicada.

#[cfg(windows)]
pub mod platform {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, WAVEFORMATEX,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    use crate::shared::audio_engine::mixer::AudioMixer;
    use crate::shared::error::{AppError, AppResult};

    pub struct WarmAudioOutput {
        running: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
        pub sample_rate: u32,
    }

    impl WarmAudioOutput {
        pub fn start(mixer: Arc<Mutex<AudioMixer>>) -> AppResult<Self> {
            let running = Arc::new(AtomicBool::new(true));
            let thread_running = Arc::clone(&running);
            let sample_rate = mixer
                .lock()
                .map(|m| m.sample_rate())
                .unwrap_or(48_000);

            let (tx_ready, rx_ready) = std::sync::mpsc::channel::<AppResult<u32>>();

            let handle = thread::Builder::new()
                .name("seroma-wasapi-out".to_string())
                .spawn(move || {
                    let init_res = run_wasapi_loop(mixer, thread_running, tx_ready);
                    if let Err(err) = init_res {
                        eprintln!("[SEROMA WASAPI] {err}");
                    }
                })
                .map_err(|e| AppError::Audio(format!("Falha ao iniciar thread WASAPI: {e}")))?;

            let detected_sr = rx_ready
                .recv_timeout(Duration::from_secs(3))
                .map_err(|_| AppError::Audio("Timeout ao abrir dispositivo WASAPI".into()))??;

            Ok(Self {
                running,
                handle: Some(handle),
                sample_rate: detected_sr.max(sample_rate),
            })
        }
    }

    impl Drop for WarmAudioOutput {
        fn drop(&mut self) {
            self.running.store(false, Ordering::SeqCst);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn run_wasapi_loop(
        mixer: Arc<Mutex<AudioMixer>>,
        running: Arc<AtomicBool>,
        tx_ready: std::sync::mpsc::Sender<AppResult<u32>>,
    ) -> AppResult<()> {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if hr.is_err() {
                let err = AppError::Audio(format!(
                    "CoInitializeEx falhou ({hr:?}). Verifique se outra DAW bloqueia o driver."
                ));
                let _ = tx_ready.send(Err(AppError::Audio(err.to_string())));
                return Err(err);
            }

            let res = run_wasapi_inner(&mixer, &running, &tx_ready);
            CoUninitialize();
            res
        }
    }

    unsafe fn run_wasapi_inner(
        mixer: &Arc<Mutex<AudioMixer>>,
        running: &Arc<AtomicBool>,
        tx_ready: &std::sync::mpsc::Sender<AppResult<u32>>,
    ) -> AppResult<()> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| {
                let msg = format!("Erro ao enumerar dispositivos de audio: {e}");
                let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
                AppError::Audio(msg)
            })?;

        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| {
                let msg = format!("Nenhum dispositivo de saida de audio padrao disponivel: {e}");
                let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
                AppError::Audio(msg)
            })?;

        let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|e| {
            let msg = format!(
                "Falha ao ativar IAudioClient (verifique se DAW usa ASIO exclusivo): {e}"
            );
            let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
            AppError::Audio(msg)
        })?;

        let mix_format_ptr = client.GetMixFormat().map_err(|e| {
            let msg = format!("GetMixFormat falhou: {e}");
            let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
            AppError::Audio(msg)
        })?;

        let mix_format: WAVEFORMATEX = *mix_format_ptr;
        let device_sr = mix_format.nSamplesPerSec;
        let device_ch = mix_format.nChannels.max(2) as usize;
        let bits = mix_format.wBitsPerSample;

        // Buffer de 30ms em shared mode para equilibrio entre baixa latencia (<100ms) e estabilidade
        let buffer_duration_100ns: i64 = 300_000;
        let init_res = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            0,
            buffer_duration_100ns,
            0,
            mix_format_ptr,
            None,
        );
        CoTaskMemFree(Some(mix_format_ptr.cast()));

        init_res.map_err(|e| {
            let msg = format!(
                "WASAPI Shared Initialize falhou (possivel conflito com ASIO exclusivo): {e}"
            );
            let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
            AppError::Audio(msg)
        })?;

        let buffer_frames = client.GetBufferSize().map_err(|e| {
            let msg = format!("GetBufferSize falhou: {e}");
            let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
            AppError::Audio(msg)
        })?;

        let render_client: IAudioRenderClient = client.GetService().map_err(|e| {
            let msg = format!("GetService(IAudioRenderClient) falhou: {e}");
            let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
            AppError::Audio(msg)
        })?;

        client.Start().map_err(|e| {
            let msg = format!("WASAPI Start falhou: {e}");
            let _ = tx_ready.send(Err(AppError::Audio(msg.clone())));
            AppError::Audio(msg)
        })?;

        let _ = tx_ready.send(Ok(device_sr));

        let mut stereo_buf = vec![0.0f32; buffer_frames as usize * 2];

        while running.load(Ordering::Relaxed) {
            let padding = match client.GetCurrentPadding() {
                Ok(p) => p,
                Err(_) => break,
            };
            let available = buffer_frames.saturating_sub(padding) as usize;
            if available == 0 {
                thread::sleep(Duration::from_millis(2));
                continue;
            }

            if let Ok(mut guard) = mixer.lock() {
                guard.render_into(&mut stereo_buf[..available * 2]);
            } else {
                stereo_buf[..available * 2].fill(0.0);
            }

            if let Ok(ptr) = render_client.GetBuffer(available as u32) {
                if bits == 32 {
                    let out = std::slice::from_raw_parts_mut(ptr as *mut f32, available * device_ch);
                    for f in 0..available {
                        let l = stereo_buf[f * 2];
                        let r = stereo_buf[f * 2 + 1];
                        out[f * device_ch] = l;
                        if device_ch > 1 {
                            out[f * device_ch + 1] = r;
                        }
                        for c in 2..device_ch {
                            out[f * device_ch + c] = 0.0;
                        }
                    }
                } else if bits == 16 {
                    let out = std::slice::from_raw_parts_mut(ptr as *mut i16, available * device_ch);
                    for f in 0..available {
                        let l = (stereo_buf[f * 2].clamp(-1.0, 1.0) * 32767.0) as i16;
                        let r = (stereo_buf[f * 2 + 1].clamp(-1.0, 1.0) * 32767.0) as i16;
                        out[f * device_ch] = l;
                        if device_ch > 1 {
                            out[f * device_ch + 1] = r;
                        }
                        for c in 2..device_ch {
                            out[f * device_ch + c] = 0;
                        }
                    }
                }
                let _ = render_client.ReleaseBuffer(available as u32, 0);
            }
            thread::sleep(Duration::from_millis(3));
        }

        let _ = client.Stop();
        Ok(())
    }
}

#[cfg(not(windows))]
pub mod platform {
    use std::sync::{Arc, Mutex};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, Stream, StreamConfig};

    use crate::shared::audio_engine::mixer::AudioMixer;
    use crate::shared::error::{AppError, AppResult};

    /// Saida de audio nativa CoreAudio (macOS) / ALSA-Pulse (Linux) via cpal (Apache-2.0).
    pub struct WarmAudioOutput {
        pub sample_rate: u32,
        _stream: Stream,
    }

    // Safety: o handle do Stream e mantido apenas para preservar o callback de audio vivo
    // durante o ciclo de vida do AppState, sem acesso concorrente apos a criacao.
    unsafe impl Send for WarmAudioOutput {}
    unsafe impl Sync for WarmAudioOutput {}

    impl WarmAudioOutput {
        pub fn start(mixer: Arc<Mutex<AudioMixer>>) -> AppResult<Self> {
            let host = cpal::default_host();
            let device = host
                .default_output_device()
                .ok_or_else(|| AppError::Audio("Nenhum dispositivo de saida de audio encontrado".into()))?;
            let supported = device
                .default_output_config()
                .map_err(|e| AppError::Audio(format!("Falha ao consultar config de audio: {e}")))?;

            let sample_rate = supported.sample_rate().0;
            let device_ch = (supported.channels() as usize).max(1);
            let config: StreamConfig = supported.clone().into();

            let err_fn = |err| {
                eprintln!("[SEROMA CoreAudio/CPAL] erro no stream de audio: {err}");
            };

            let stream = match supported.sample_format() {
                SampleFormat::F32 => {
                    let m = Arc::clone(&mixer);
                    device.build_output_stream(
                        &config,
                        move |out: &mut [f32], _| {
                            let frames = out.len() / device_ch;
                            let mut stereo = vec![0.0f32; frames * 2];
                            if let Ok(mut guard) = m.lock() {
                                guard.render_into(&mut stereo);
                            }
                            for f in 0..frames {
                                let l = stereo[f * 2];
                                let r = stereo[f * 2 + 1];
                                out[f * device_ch] = l;
                                if device_ch > 1 {
                                    out[f * device_ch + 1] = r;
                                }
                                for c in 2..device_ch {
                                    out[f * device_ch + c] = 0.0;
                                }
                            }
                        },
                        err_fn,
                        None,
                    )
                }
                SampleFormat::I16 => {
                    let m = Arc::clone(&mixer);
                    device.build_output_stream(
                        &config,
                        move |out: &mut [i16], _| {
                            let frames = out.len() / device_ch;
                            let mut stereo = vec![0.0f32; frames * 2];
                            if let Ok(mut guard) = m.lock() {
                                guard.render_into(&mut stereo);
                            }
                            for f in 0..frames {
                                let l = (stereo[f * 2].clamp(-1.0, 1.0) * 32767.0) as i16;
                                let r = (stereo[f * 2 + 1].clamp(-1.0, 1.0) * 32767.0) as i16;
                                out[f * device_ch] = l;
                                if device_ch > 1 {
                                    out[f * device_ch + 1] = r;
                                }
                                for c in 2..device_ch {
                                    out[f * device_ch + c] = 0;
                                }
                            }
                        },
                        err_fn,
                        None,
                    )
                }
                SampleFormat::U16 => {
                    let m = Arc::clone(&mixer);
                    device.build_output_stream(
                        &config,
                        move |out: &mut [u16], _| {
                            let frames = out.len() / device_ch;
                            let mut stereo = vec![0.0f32; frames * 2];
                            if let Ok(mut guard) = m.lock() {
                                guard.render_into(&mut stereo);
                            }
                            for f in 0..frames {
                                let l = ((stereo[f * 2].clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0)
                                    as u16;
                                let r = ((stereo[f * 2 + 1].clamp(-1.0, 1.0) * 0.5 + 0.5)
                                    * 65535.0) as u16;
                                out[f * device_ch] = l;
                                if device_ch > 1 {
                                    out[f * device_ch + 1] = r;
                                }
                                for c in 2..device_ch {
                                    out[f * device_ch + c] = 32768;
                                }
                            }
                        },
                        err_fn,
                        None,
                    )
                }
                other => {
                    return Err(AppError::Audio(format!(
                        "Formato de amostra de saida nao suportado: {other:?}"
                    )));
                }
            }
            .map_err(|e| AppError::Audio(format!("Falha ao construir stream de audio: {e}")))?;

            stream
                .play()
                .map_err(|e| AppError::Audio(format!("Falha ao iniciar stream de audio: {e}")))?;

            Ok(Self {
                sample_rate,
                _stream: stream,
            })
        }
    }
}
