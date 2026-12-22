use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::app::ui_components::media_ui::media_state::AudioBuffer;
use crate::components::audio_encoder::encoder::AudioEncoder;
use crate::log::prelude::*;
use crate::{
    app::ui_components::managers::media::audio::errors::AudioEncodeError, config::AudioConfig,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Buffer para almacenar frames de audio antes de ser codificados
/// Permite manejar el flujo de datos y evitar pérdidas excesivas de frames, funciona como una
/// cola FIFO.
/// - max: tamaño máximo del buffer
/// - tx: canal para notificar la llegada de nuevos frames
pub struct AudioEncoderBuffer {
    buffer: Mutex<VecDeque<AudioBuffer>>,
    tx: Sender<()>,
    max: usize,
}

impl AudioEncoderBuffer {
    /// Crea un nuevo buffer de audio con el tamaño máximo especificado
    /// Devuelve el buffer y un receptor para notificaciones de nuevos frames
    ///
    pub fn new(max_size: usize) -> (Arc<Self>, Receiver<()>) {
        let (tx, rx) = channel::<()>();
        (
            Arc::new(Self {
                buffer: Mutex::new(VecDeque::new()),
                tx,
                max: max_size,
            }),
            rx,
        )
    }

    /// Inserta un frame en el buffer
    /// Devuelve Ok(true) si se insertó correctamente, Ok(false) si el buffer estaba lleno
    ///  y Err en caso de error.
    ///
    pub fn push(&self, frame: AudioBuffer) -> Result<bool, AudioEncodeError> {
        let mut q = self
            .buffer
            .lock()
            .map_err(|e| AudioEncodeError::EncodeBufferError(e.to_string()))?;

        if q.len() >= self.max {
            return Ok(false); // buffer lleno → drop
        }

        q.push_back(frame);
        let _ = self.tx.send(()); // avisar al encoder thread
        Ok(true)
    }

    /// Extrae un frame del buffer
    /// Devuelve Ok(Some(frame)) si se extrajo un frame, Ok(None) si el buffer está vacío
    /// y Err en caso de error.
    ///
    pub fn pop(&self) -> Result<Option<AudioBuffer>, AudioEncodeError> {
        let mut q = self
            .buffer
            .lock()
            .map_err(|e| AudioEncodeError::EncodeBufferError(e.to_string()))?;

        Ok(q.pop_front())
    }
}

/// Hilo encargado de codificar audio capturado en Opus
/// Recibe audio en formato PCM flotante y lo codifica en Opus, enviando los paquetes codificados
/// a través de un canal de comunicación.
pub struct AudioEncodeThread {
    shutdown: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AudioEncodeThread {
    /// Crea y lanza el thread de codificación de audio
    /// # Argumentos
    /// * `buffer` - buffer compartido de audio a codificar
    /// * `notify_rx` - canal para recibir notificaciones de nuevos frames
    /// * `tx_media` - canal para enviar eventos de media
    /// * `log` - canal para enviar mensajes de log
    /// * `sample_rate` - tasa de muestreo del audio
    /// * `channels` - cantidad de canales de audio
    /// * `frame_size` - tamaño de frame para la codificación
    /// * `timeout` - tiempo de espera para recibir nuevos frames
    /// # Retorna
    /// Devuelve una instancia de `AudioEncodeThread`
    ///
    pub fn new(
        buffer: Arc<AudioEncoderBuffer>,
        notify_rx: Receiver<()>,
        tx_media: Sender<MediaEvent>,
        log: Sender<LogMessage>,
        config: AudioConfig,
    ) -> Self {
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();
        let log_clone = log.clone();
        let thread = thread::spawn(move || {
            let mut opus = match AudioEncoder::new(config.sample_rate, config.channels) {
                Ok(e) => e,
                Err(e) => {
                    log_error(
                        &log_clone,
                        &format!("Error creando codificador de audio: {}", e),
                    );
                    return;
                }
            };
            let interleaved_frame_size = config.frame_size * config.channels as usize;
            let mut builder: Vec<f32> = Vec::new();
            let mut fps = 0u32;
            let mut last = Instant::now();
            builder.reserve(interleaved_frame_size * 4);
            while !shutdown_clone.load(Ordering::SeqCst) {
                let _ = notify_rx.recv_timeout(config.encoder_notify_thread_timeout);

                match buffer.pop() {
                    Ok(Some(buf)) => {
                        builder.extend_from_slice(&buf.data);

                        while builder.len() >= interleaved_frame_size {
                            let pcm: Vec<f32> = builder.drain(..interleaved_frame_size).collect();

                            let encoded = match opus.encode(&pcm) {
                                Ok(e) => e,
                                Err(e) => {
                                    log_error(
                                        &log_clone,
                                        &format!("Error codificando frame de audio: {}", e),
                                    );
                                    continue;
                                }
                            };

                            let _ = tx_media.send(MediaEvent::AudioToSend(vec![encoded]));

                            fps += 1;
                        }

                        // FPS
                        if last.elapsed() >= Duration::from_secs(1) {
                            log_info(&log, &format!("[AudioEncodeThread] FPS {}", fps));
                            fps = 0;
                            last = Instant::now();
                        }
                    }
                    Ok(None) => continue,
                    Err(e) => {
                        log_error(
                            &log,
                            &format!("[AudioEncodeThread] buffer pop error: {}", e),
                        );
                    }
                }
            }

            log_info(&log, "[AudioEncodeThread] finalizado.");
        });

        Self {
            shutdown,
            thread: Some(thread),
        }
    }

    /// Detiene el thread de codificación de audio
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_encoder_buffer_push_pop() {
        let (buffer, _rx) = AudioEncoderBuffer::new(5);
        for i in 0..5 {
            let frame = AudioBuffer {
                data: vec![i as f32; 10],
            };
            let res = buffer.push(frame);
            assert!(res.is_ok());
            assert!(res.unwrap());
        }
        // buffer lleno
        let frame = AudioBuffer {
            data: vec![99f32; 10],
        };
        let res = buffer.push(frame);
        assert!(res.is_ok());
        assert!(!res.unwrap());
        for i in 0..5 {
            let popped = buffer.pop();
            assert!(popped.is_ok());
            let frame = popped.unwrap();
            assert!(frame.is_some());
            let data = frame.unwrap().data;
            assert_eq!(data, vec![i as f32; 10]);
        }
        // buffer vacío
        let popped = buffer.pop();
        assert!(popped.is_ok());
        let frame = popped.unwrap();
        assert!(frame.is_none());
    }

    #[test]
    fn test_audio_encode_thread_creation() {
        let (buffer, rx) = AudioEncoderBuffer::new(10);
        let (tx_media, _rx_media) = channel::<MediaEvent>();
        let (log_tx, _log_rx) = channel::<LogMessage>();
        let config = AudioConfig::default();
        let encode_thread = AudioEncodeThread::new(buffer, rx, tx_media, log_tx, config);
        assert!(encode_thread.thread.is_some());
    }

    #[test]
    fn test_audio_encode_thread_shutdown() {
        let (buffer, rx) = AudioEncoderBuffer::new(10);
        let (tx_media, _rx_media) = channel::<MediaEvent>();
        let (log_tx, _log_rx) = channel::<LogMessage>();
        let config = AudioConfig::default();
        let mut encode_thread = AudioEncodeThread::new(buffer, rx, tx_media, log_tx, config);
        encode_thread.shutdown();
        assert!(encode_thread.thread.is_none());
    }

    #[test]
    fn test_audio_encode_thread_processing() {
        let (buffer, rx) = AudioEncoderBuffer::new(10);
        let (tx_media, rx_media) = channel::<MediaEvent>();
        let (log_tx, _log_rx) = channel::<LogMessage>();
        let config = AudioConfig::default();
        let mut encode_thread =
            AudioEncodeThread::new(buffer.clone(), rx, tx_media, log_tx, config);

        for _ in 0..5 {
            let frame = AudioBuffer {
                data: vec![0.0f32; 960],
            };
            let res = buffer.push(frame);
            assert!(res.is_ok());
            assert!(res.unwrap());
        }

        thread::sleep(Duration::from_millis(500));
        let mut received_packets = 0;
        while let Ok(event) = rx_media.try_recv() {
            if let MediaEvent::AudioToSend(_) = event {
                received_packets += 1;
            }
        }
        assert!(received_packets == 5);
        encode_thread.shutdown();
    }
}
