use crate::app::ui_components::managers::media::audio::errors::AudioCaptureError;
use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::app::ui_components::media_ui::media_state::AudioBuffer;
use crate::log::prelude::*;
use cpal::Stream;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
};

/// Hilo encargado de capturar audio desde el dispositivo de entrada
pub struct AudioCaptureThread {
    shutdown: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    stream: Stream,
}

impl AudioCaptureThread {
    /// Crea y lanza el hilo de captura de audio
    /// Devuelve un error si no se puede iniciar la captura de audio
    /// # Argumentos
    /// * `media_tx` - Canal para enviar eventos de media
    /// * `log` - Canal para enviar mensajes de log
    /// # Errores
    /// Devuelve un `AudioCaptureError` si ocurre algún error al iniciar la captura de audio.
    ///
    pub fn new_and_capture(
        media_tx: Sender<MediaEvent>,
        log: Sender<LogMessage>,
        sample_rate: u32,
        channels: u8,
    ) -> Result<Self, AudioCaptureError> {
        let shutdown = Arc::new(AtomicBool::new(false));
        let muted = Arc::new(AtomicBool::new(false));
        let stream = Self::cpal_setup(
            media_tx,
            shutdown.clone(),
            muted.clone(),
            log.clone(),
            sample_rate,
            channels,
        )?;
        stream
            .play()
            .map_err(|e| AudioCaptureError::StreamPlayError(e.to_string()))?;
        Ok(Self {
            shutdown,
            muted,
            stream,
        })
    }

    /// Configura CPAL para la captura de audio
    /// Devuelve un Stream listo para capturar audio
    fn cpal_setup(
        media_tx: Sender<MediaEvent>,
        shutdown: Arc<AtomicBool>,
        muted: Arc<AtomicBool>,
        log: Sender<LogMessage>,
        sample_rate: u32,
        channels: u8,
    ) -> Result<cpal::Stream, AudioCaptureError> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or(AudioCaptureError::NoInputDevice)?;

        let requested = cpal::StreamConfig {
            channels: channels as u16,
            sample_rate: cpal::SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };
        let default_cfg = device
            .default_input_config()
            .map_err(|e| AudioCaptureError::InputConfigError(e.to_string()))?;
        let config = if default_cfg.sample_rate().0 == sample_rate
            && default_cfg.channels() == channels as u16
        {
            requested
        } else {
            // En Windows WASAPI usar la config nativa soportada por el dispositivo
            let fallback: cpal::StreamConfig = default_cfg.into();
            log_info(
                &log,
                &format!(
                    "Audio input: usando config nativa {} Hz / {} ch",
                    fallback.sample_rate.0, fallback.channels
                ),
            );
            fallback
        };

        let target_channels = channels as usize;
        let actual_channels = config.channels as usize;
        let shutdown_clone = shutdown.clone();
        let muted_clone = muted.clone();
        let log_err = log.clone();
        let log_data = log.clone();
        let media_tx_clone = media_tx.clone();

        let err_fn = move |err| {
            log_error(&log_err, &format!("Error en stream de audio: {}", err));
        };

        let stream = device
            .build_input_stream(
                &config,
                move |data: &[f32], _| {
                    if shutdown_clone.load(Ordering::SeqCst) || muted_clone.load(Ordering::SeqCst) {
                        return;
                    }

                    let adapted = if actual_channels == target_channels {
                        data.to_vec()
                    } else if actual_channels == 2 && target_channels == 1 {
                        data.chunks_exact(2)
                            .map(|c| 0.5 * (c[0] + c[1]))
                            .collect()
                    } else if actual_channels == 1 && target_channels == 2 {
                        let mut out = Vec::with_capacity(data.len() * 2);
                        for &s in data {
                            out.push(s);
                            out.push(s);
                        }
                        out
                    } else {
                        data.to_vec()
                    };

                    let audio_buffer = AudioBuffer { data: adapted };

                    if let Err(e) = media_tx_clone.send(MediaEvent::AudioToEncode(audio_buffer)) {
                        log_error(&log_data, &format!("Error enviando audio capturado: {}", e));
                    }
                },
                err_fn,
                None,
            )
            .map_err(|e| AudioCaptureError::StreamBuildError(e.to_string()))?;

        Ok(stream)
    }

    /// Mutea o desmutea la captura de audio
    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::SeqCst);
    }

    pub fn shutdown(self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = self.stream.pause();
        drop(self.stream);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AudioConfig;

    #[test]
    fn test_audio_capture_thread_creation() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let (log, _log_rx) = std::sync::mpsc::channel();
        let config = AudioConfig::default();
        let capture_thread =
            AudioCaptureThread::new_and_capture(tx, log, config.sample_rate, config.channels);
        assert!(capture_thread.is_ok());
    }

    #[test]
    fn test_audio_capture_thread_muting() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let (log, _log_rx) = std::sync::mpsc::channel();
        let config = AudioConfig::default();
        let capture_thread =
            AudioCaptureThread::new_and_capture(tx, log, config.sample_rate, config.channels)
                .unwrap();
        capture_thread.set_muted(true);
        assert!(capture_thread.muted.load(Ordering::SeqCst));
        capture_thread.set_muted(false);
        assert!(!capture_thread.muted.load(Ordering::SeqCst));
    }

    #[test]
    fn test_audio_capture_thread_shutdown() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let (log, _log_rx) = std::sync::mpsc::channel();
        let config = AudioConfig::default();
        let capture_thread =
            AudioCaptureThread::new_and_capture(tx, log, config.sample_rate, config.channels)
                .unwrap();
        capture_thread.shutdown();
    }

    #[test]
    fn test_audio_capture_thread_no_input_device() {
        let host = cpal::default_host();
        // Simular un entorno sin dispositivo de entrada
        let (tx, _rx) = std::sync::mpsc::channel();
        let (log, _log_rx) = std::sync::mpsc::channel();
        let config = AudioConfig::default();
        let capture_thread =
            AudioCaptureThread::new_and_capture(tx, log, config.sample_rate, config.channels);
        if host.default_input_device().is_none() {
            assert!(capture_thread.is_err());
        }
    }

    #[test]
    fn test_audio_capture() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (log, _log_rx) = std::sync::mpsc::channel();
        let config = AudioConfig::default();
        let capture_thread =
            AudioCaptureThread::new_and_capture(tx, log, config.sample_rate, config.channels)
                .unwrap();

        // Esperar a recibir audio capturado
        let result = rx.recv_timeout(std::time::Duration::from_secs(5));
        assert!(result.is_ok());

        capture_thread.shutdown();
    }

    #[test]
    fn test_audio_capture_multiple_frames() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (log, _log_rx) = std::sync::mpsc::channel();
        let config = AudioConfig::default();
        let capture_thread =
            AudioCaptureThread::new_and_capture(tx, log, config.sample_rate, config.channels)
                .unwrap();

        let mut frames_received = 0;
        let start = std::time::Instant::now();
        while frames_received < 3 && start.elapsed() < std::time::Duration::from_secs(10) {
            if rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok() {
                frames_received += 1;
            }
        }

        assert_eq!(frames_received, 3);

        capture_thread.shutdown();
    }
}
