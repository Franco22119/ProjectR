use crate::app::ui_components::managers::media::audio::errors::AudioPlayerError;
use crate::log::prelude::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleRate, Stream, StreamConfig};
use std::sync::mpsc::Receiver;

/// Reproductor de audio para reproducir audio capturado
pub struct AudioPlayer {
    _stream: Stream,
}

impl AudioPlayer {
    /// Crea un nuevo reproductor de audio
    /// # Argumentos
    /// * `rx` - Canal para recibir datos de audio a reproducir
    /// * `sample_rate` - Frecuencia de muestreo del audio
    /// * `channels` - Número de canales de audio
    /// * `log` - Canal para enviar mensajes de log
    /// # Errores
    /// Devuelve un `AudioPlayerError` si ocurre algún error al crear el reproductor de audio.
    ///
    pub fn new(
        rx: Receiver<Vec<f32>>,
        sample_rate: u32,
        channels: u16,
        log: Sender<LogMessage>,
    ) -> Result<Self, AudioPlayerError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioPlayerError::OutputDeviceUnavailable)?;

        let requested = StreamConfig {
            channels,
            sample_rate: SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };
        let config = match device.default_output_config() {
            Ok(default_cfg)
                if default_cfg.sample_rate().0 != sample_rate
                    || default_cfg.channels() != channels =>
            {
                let fallback: StreamConfig = default_cfg.into();
                log_info(
                    &log,
                    &format!(
                        "Audio output: usando config nativa {} Hz / {} ch",
                        fallback.sample_rate.0, fallback.channels
                    ),
                );
                fallback
            }
            _ => requested,
        };

        // Limitar la cola de reproducción a ~100 ms para evitar latencia acumulada
        let max_pending = (config.sample_rate.0 as usize * config.channels as usize) / 10;
        let mut pending: Vec<f32> = Vec::with_capacity(max_pending.max(1024));

        let stream = device
            .build_output_stream(
                &config,
                move |out: &mut [f32], _| {
                    loop {
                        match rx.try_recv() {
                            Ok(chunk) => pending.extend_from_slice(&chunk),
                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                            Err(_) => break,
                        }
                    }

                    if pending.len() > max_pending {
                        let excess = pending.len() - max_pending;
                        pending.drain(..excess);
                    }

                    let avail = pending.len().min(out.len());
                    for (dst, src) in out[..avail].iter_mut().zip(pending.drain(..avail)) {
                        *dst = src;
                    }
                    for s in &mut out[avail..] {
                        *s = 0.0;
                    }
                },
                move |err| {
                    log_error(&log, &format!("Audio output error: {:?}", err));
                },
                None,
            )
            .map_err(|e| AudioPlayerError::StreamBuildFailed(e.to_string()))?;

        stream
            .play()
            .map_err(|e| AudioPlayerError::StreamPlayFailed(e.to_string()))?;

        Ok(Self { _stream: stream })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn test_audio_player_creation() {
        let (_tx, rx) = channel();
        let (log_tx, _log_rx) = channel();
        let result = AudioPlayer::new(rx, 44100, 2, log_tx);
        assert!(result.is_ok());
    }
}
