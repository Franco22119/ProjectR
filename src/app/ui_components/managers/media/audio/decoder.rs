use crate::app::ui_components::managers::media::audio::errors::AudioDecodeError;
use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::app::ui_components::media_ui::media_state::AudioBuffer;
use crate::components::audio_decoder::decoder::AudioDecoder;
use crate::config::AudioConfig;
use crate::log::prelude::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{
    Arc, Mutex,
    mpsc::{Receiver, Sender, channel},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub struct AudioDecoderBuffer {
    queue: Mutex<VecDeque<(Vec<u8>, u32)>>, // opus packet + timestamp
    max_size: usize,
    notify_tx: Sender<()>,
}

impl AudioDecoderBuffer {
    pub fn new(max_size: usize) -> (Arc<Self>, Receiver<()>) {
        let (tx, rx) = channel::<()>();

        (
            Arc::new(Self {
                queue: Mutex::new(VecDeque::new()),
                max_size,
                notify_tx: tx,
            }),
            rx,
        )
    }

    pub fn push(&self, opus: Vec<u8>, ts: u32) -> Result<(), AudioDecodeError> {
        let mut q = self
            .queue
            .lock()
            .map_err(|e| AudioDecodeError::DecodeBufferError(e.to_string()))?;

        if q.len() >= self.max_size {
            q.pop_front(); // drop oldest
        }

        q.push_back((opus, ts));
        let _ = self.notify_tx.send(());

        Ok(())
    }

    pub fn pop(&self) -> Result<Option<(Vec<u8>, u32)>, AudioDecodeError> {
        let mut q = self
            .queue
            .lock()
            .map_err(|e| AudioDecodeError::DecodeBufferError(e.to_string()))?;

        Ok(q.pop_front())
    }
}

/// Hilo encargado de decodificar audio
pub struct AudioDecodeThread {
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl AudioDecodeThread {
    /// Crea un nuevo hilo de decodificación de audio
    /// # Argumentos
    /// * `buffer` - Buffer compartido de datos a decodificar
    /// * `notify_rx` - Canal para recibir notificaciones de nuevos datos
    /// * `tx_media` - Canal para enviar eventos de media
    /// * `log` - Canal para enviar mensajes de log
    /// * `config` - Configuración de audio
    /// # Retorna
    /// Devuelve el hilo de decodificación de audio
    ///
    pub fn new(
        buffer: Arc<AudioDecoderBuffer>,
        notify_rx: Receiver<()>,
        tx_media: Sender<MediaEvent>,
        log: Sender<LogMessage>,
        config: AudioConfig,
    ) -> Self {
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();
        let log_clone = log.clone();

        let thread = thread::spawn(move || {
            log_info(&log_clone, "Audio decoder iniciado");
            let mut decoder =
                match AudioDecoder::new(config.sample_rate, config.channels, config.frame_size) {
                    Ok(d) => d,
                    Err(e) => {
                        log_error(
                            &log_clone,
                            &format!("Error creando decodificador de audio: {}", e),
                        );
                        return;
                    }
                };
            let mut fps = 0;
            let mut last = Instant::now();

            while !shutdown_clone.load(Ordering::SeqCst) {
                let _ = notify_rx.recv_timeout(config.decoder_notify_thread_timeout);

                match buffer.pop() {
                    Ok(Some((opus_frame, ts))) => {
                        let pcm = match decoder.decode(&opus_frame) {
                            Ok(p) => p,
                            Err(e) => {
                                log_error(
                                    &log_clone,
                                    &format!("Error decodificando frame de audio: {}", e),
                                );
                                continue;
                            }
                        };
                        let _ = tx_media
                            .send(MediaEvent::AudioRemoteFrame(AudioBuffer { data: pcm }, ts));
                        fps += 1;
                        if last.elapsed() >= Duration::from_secs(1) {
                            log_info(&log_clone, &format!("[AudioDecodeThread] FPS: {}", fps));
                            fps = 0;
                            last = Instant::now();
                        }
                    }
                    Ok(None) => continue,
                    Err(e) => {
                        log_error(&log, &format!("Error popping from decode buffer: {}", e));
                    }
                }
            }
            log_info(&log_clone, "Audio decoder finalizado");
        });

        Self {
            shutdown,
            handle: Some(thread),
        }
    }

    /// Detiene el hilo de decodificación de audio
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_decoder_buffer_push_pop() {
        let (buffer, _rx) = AudioDecoderBuffer::new(5);

        for i in 0..5 {
            buffer.push(vec![i as u8; 10], i).unwrap();
        }

        for i in 0..5 {
            let (data, ts) = buffer.pop().unwrap().unwrap();
            assert_eq!(data, vec![i as u8; 10]);
            assert_eq!(ts, i);
        }

        assert!(buffer.pop().unwrap().is_none());
    }

    #[test]
    fn test_audio_decoder_buffer_overflow() {
        let (buffer, _rx) = AudioDecoderBuffer::new(3);
        for i in 0..5 {
            buffer.push(vec![i as u8; 10], i).unwrap();
        }

        for i in 2..5 {
            let (data, ts) = buffer.pop().unwrap().unwrap();
            assert_eq!(data, vec![i as u8; 10]);
            assert_eq!(ts, i);
        }

        assert!(buffer.pop().unwrap().is_none());
    }

    #[test]
    fn test_audio_decode_thread_creation_and_shutdown() {
        let (buffer, rx_notify) = AudioDecoderBuffer::new(5);
        let (tx_media, _rx_media) = channel::<MediaEvent>();
        let (log, _log_rx) = channel::<LogMessage>();
        let config = AudioConfig::default();
        let mut decode_thread = AudioDecodeThread::new(buffer, rx_notify, tx_media, log, config);

        decode_thread.shutdown();
    }

    #[test]
    fn test_audio_decode_thread_processing() {
        let (buffer, rx_notify) = AudioDecoderBuffer::new(5);
        let (tx_media, rx_media) = channel::<MediaEvent>();
        let (log, _log_rx) = channel::<LogMessage>();
        let config = AudioConfig::default();
        let mut decode_thread =
            AudioDecodeThread::new(buffer.clone(), rx_notify, tx_media, log, config);

        buffer.push(vec![0u8; 20], 1234).unwrap();

        std::thread::sleep(Duration::from_millis(200));

        let event = rx_media.try_recv();
        assert!(event.is_ok());

        decode_thread.shutdown();
    }

    #[test]
    fn test_audio_decode_thread_multiple_processing() {
        let (buffer, rx_notify) = AudioDecoderBuffer::new(5);
        let (tx_media, rx_media) = channel::<MediaEvent>();
        let (log, _log_rx) = channel::<LogMessage>();

        let config = AudioConfig::default();
        let mut decode_thread =
            AudioDecodeThread::new(buffer.clone(), rx_notify, tx_media, log, config);

        for i in 0..3 {
            buffer.push(vec![0_u8; 20], i as u32).unwrap();
        }

        std::thread::sleep(Duration::from_millis(500));

        for _i in 0..3 {
            let event = rx_media.recv_timeout(Duration::from_millis(100));
            println!("{:?}", event);
            assert!(event.is_ok());
        }

        decode_thread.shutdown();
    }
}
