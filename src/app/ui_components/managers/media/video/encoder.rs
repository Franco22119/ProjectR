use std::collections::VecDeque;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::app::ui_components::managers::media::video::errors::EncoderError;
use crate::app::ui_components::media_ui::{media_event::MediaEvent, media_state::FrameBuffer};
use crate::components::encoded::encoder::H264Encoder;
use crate::config::EncoderConfig as AppConfig;
use crate::log::prelude::*;

/// Buffer para almacenar frames antes de ser codificados
/// Permite manejar el flujo de datos y evitar pérdidas excesivas de frames, funciona como una cola FIFO.
/// - max: tamaño máximo del buffer
/// - tx: canal para notificar la llegada de nuevos frames
pub struct EncoderBuffer {
    buffer: Mutex<VecDeque<FrameBuffer>>,
    tx: Sender<()>,
    max: usize,
}

impl EncoderBuffer {
    /// Crear un nuevo EncoderBuffer con tamaño máximo especificado
    pub fn new(config: &AppConfig) -> (Arc<Self>, Receiver<()>) {
        let (tx, rx) = channel::<()>();
        (
            Arc::new(Self {
                buffer: Mutex::new(VecDeque::new()),
                tx,
                max: config.max_buffer_size,
            }),
            rx,
        )
    }

    /// Añadir un nuevo frame al buffer y notificar al encoder thread
    /// Devuelve Ok(true) si se añadió correctamente, Ok(false) si se dropeó por estar lleno
    /// Devuelve Err si ocurre un error al acceder al buffer
    pub fn push(&self, frame: FrameBuffer) -> Result<bool, EncoderError> {
        let mut q = self
            .buffer
            .lock()
            .map_err(|e| EncoderError::EncodeBufferError(e.to_string()))?;
        if q.len() >= self.max {
            return Ok(false); // Dropeamos si supera el maximo
        }
        q.push_back(frame);
        let _ = self.tx.send(());
        Ok(true)
    }

    /// Extraer el siguiente frame del buffer para ser codificado
    /// Devuelve Ok(Some(FrameBuffer)) si hay un frame disponible
    /// Devuelve Ok(None) si el buffer está cerrado (shutdown) o no hay más frames
    /// Devuelve Err si ocurre un error al acceder al buffer
    pub fn pop(&self) -> Result<Option<FrameBuffer>, EncoderError> {
        let mut q = self
            .buffer
            .lock()
            .map_err(|e| EncoderError::EncodeBufferError(e.to_string()))?;
        Ok(q.pop_front())
    }
}

/// Hilo de codificación de video
/// Contiene la lógica para codificar frames y enviarlos al pipeline de video
pub struct EncoderThread {
    shutdown: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl EncoderThread {
    /// Crear y lanzar el hilo de codificación de video
    /// Recibe el buffer de frames, el canal de video events y la configuración
    pub fn new(
        buffer: Arc<EncoderBuffer>,
        video_tx: Sender<MediaEvent>,
        log: Sender<LogMessage>,
        config: AppConfig,
        notify_rx: Receiver<()>,
    ) -> Self {
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();

        let thread = thread::spawn(move || {
            let mut encoder = match H264Encoder::new(&config) {
                Ok(enc) => enc,
                Err(e) => {
                    log_error(
                        &log,
                        &format!("[EncoderThread] No pudo iniciar encoder: {}", e),
                    );
                    return;
                }
            };

            // Medir FPS
            let mut fps = 0u32;
            let mut last = Instant::now();

            while !shutdown_clone.load(Ordering::SeqCst) {
                let _ = notify_rx.recv_timeout(config.notify_thread_timeout);
                match buffer.pop() {
                    Ok(Some(frame)) => {
                        match encoder.encode(&frame.data, frame.width, frame.height) {
                            Ok(nalu) => {
                                let _ = video_tx.send(MediaEvent::FrameToSend(vec![nalu]));
                            }
                            Err(e) => {
                                log_error(&log, &format!("Encode error: {}", e));
                            }
                        }

                        fps += 1;
                        if last.elapsed() >= Duration::from_secs(1) {
                            log_info(&log, &format!("[EncoderThread] FPS: {}", fps));
                            fps = 0;
                            last = Instant::now();
                        }
                    }
                    Ok(None) => {
                        // Timeout sin frames nuevos: continuar hasta recibir señal de shutdown
                        continue;
                    }
                    Err(e) => {
                        log_error(&log, &format!("[EncoderThread] Buffer pop error: {}", e));
                    }
                }
            }
            log_info(&log, "[EncoderThread] finalizado.");
        });

        Self {
            shutdown,
            thread: Some(thread),
        }
    }

    /// Apagar el hilo de codificación de video
    /// Envía la señal de apagado y espera a que el hilo termine
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
