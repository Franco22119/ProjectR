use crate::app::ui_components::managers::media::video::errors::DecoderError;
use crate::app::ui_components::media_ui::{media_event::MediaEvent, media_state::FrameBuffer};
use crate::components::decoder::decode::{NaluDecoder, yuv420_to_rgba_mat};
use crate::config::DecoderConfig;
use crate::log::prelude::*;
use opencv::core::{MatTraitConst, MatTraitConstManual};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
};
use std::thread::{self, JoinHandle};
use std::time::Instant;

/// Buffer para almacenar NALUs entrantes antes de ser decodificados
/// Permite manejar el flujo de datos y evitar pérdidas excesivas de frames, funciona como una cola FIFO.
/// - max_size: tamaño máximo del buffer
/// - max_delay: retraso máximo permitido en milisegundos para descartar frames antiguos
/// - notify_tx: canal para notificar la llegada de nuevos NALUs
pub struct DecoderBuffer {
    queue: Mutex<VecDeque<(Vec<u8>, u32)>>,
    max_size: usize,
    _max_delay: u32,
    notify_tx: Sender<()>,
}

impl DecoderBuffer {
    /// Crear un nuevo DecoderBuffer con tamaño y retraso máximos especificados
    pub fn new(config: &DecoderConfig) -> (Arc<Self>, Receiver<()>) {
        let (notify_tx, notify_rx) = channel::<()>();
        let buffer = DecoderBuffer {
            queue: Mutex::new(VecDeque::new()),
            max_size: config.max_buffer_size,
            _max_delay: config.max_delay,
            notify_tx,
        };
        (Arc::new(buffer), notify_rx)
    }
    /// Añadir un nuevo NALU al buffer con su timestamp asociado
    pub fn push(&self, nalu: Vec<u8>, ts: u32) -> Result<(), DecoderError> {
        let mut q = self
            .queue
            .lock()
            .map_err(|e| DecoderError::DecodeBufferError(e.to_string()))?;

        if q.len() >= self.max_size {
            q.pop_front();
        }

        q.push_back((nalu, ts));
        let _ = self.notify_tx.send(());
        Ok(())
    }

    /// Extraer el siguiente NALU del buffer considerando el último timestamp decodificado.
    /// Solo descarta frames genuinamente anteriores (delta negativo en aritmética modular),
    /// preservando múltiples NALUs con el mismo timestamp (p. ej. SPS + PPS + IDR).
    pub fn pop(&self, last_decoded_ts: u32) -> Result<Option<(Vec<u8>, u32)>, DecoderError> {
        let mut q = self
            .queue
            .lock()
            .map_err(|e| DecoderError::DecodeBufferError(e.to_string()))?;

        while let Some((_, ts)) = q.front() {
            if last_decoded_ts == 0 {
                break;
            }
            let delta = ts.wrapping_sub(last_decoded_ts) as i32;
            if delta < 0 {
                q.pop_front();
            } else {
                break;
            }
        }
        Ok(q.pop_front())
    }
}

/// Hilo de decodificación de video
/// Contiene la lógica para decodificar NALUs y enviar frames decodificados al Pipeline de video
pub struct DecoderThread {
    shutdown: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl DecoderThread {
    /// Crear y lanzar el hilo de decodificación
    /// Recibe el buffer de NALUs, canal de eventos de video, canal de logging y canal de notificación
    pub fn new(
        buffer: Arc<DecoderBuffer>,
        video_tx: Sender<MediaEvent>,
        logger: Sender<LogMessage>,
        notify_rx: Receiver<()>,
        config: DecoderConfig,
    ) -> Self {
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_c = shutdown.clone();
        let logger_c = logger.clone();

        let thread = thread::spawn(move || {
            log_info(&logger_c, "[DecoderThread] iniciado");

            let mut decoder = match NaluDecoder::new() {
                Ok(d) => d,
                Err(e) => {
                    log_error(
                        &logger_c,
                        &format!("[DecoderThread] Error init decoder: {:?}", e),
                    );
                    return;
                }
            };

            let mut last_decoded_ts: u32 = 0;

            // FPS
            let mut last_fps_time = Instant::now();
            let mut frames_decoded = 0;

            while !shutdown_c.load(Ordering::SeqCst) {
                // Esperar hasta que haya un frame disponible o shutdown
                let _ = notify_rx.recv_timeout(config.notify_thread_timeout);
                // Intentar decodificar frames disponibles
                match buffer.pop(last_decoded_ts) {
                    Ok(Some((nalu, ts))) => {
                        // Asegurar prefijo Annex-B (00 00 00 01) esperado por OpenH264
                        let annex_b;
                        let input = if nalu.starts_with(&[0, 0, 0, 1]) || nalu.starts_with(&[0, 0, 1]) {
                            &nalu
                        } else {
                            let mut tmp = Vec::with_capacity(4 + nalu.len());
                            tmp.extend_from_slice(&[0, 0, 0, 1]);
                            tmp.extend_from_slice(&nalu);
                            annex_b = tmp;
                            &annex_b
                        };
                        // Decodificar NALU
                        let yuv = match decoder.decodificador(input) {
                            Ok(Some(y)) => y,
                            Ok(None) => continue,
                            Err(e) => {
                                log_debug(
                                    &logger_c,
                                    &format!("[DecoderThread] Decode NALU error: {:?}", e),
                                );
                                continue;
                            }
                        };

                        // Convertir a yuv 420 -> RGBA
                        let mat = match yuv420_to_rgba_mat(&yuv) {
                            Ok(m) => m,
                            Err(e) => {
                                log_error(
                                    &logger_c,
                                    &format!("[DecoderThread] YUV->RGBA error: {:?}", e),
                                );
                                continue;
                            }
                        };
                        // Extraer bytes del Mat
                        let data_bytes = match mat.data_bytes() {
                            Ok(d) => d.to_vec(),
                            Err(e) => {
                                log_error(
                                    &logger_c,
                                    &format!("[DecoderThread] Mat data_bytes error: {:?}", e),
                                );
                                continue;
                            }
                        };
                        let frame =
                            FrameBuffer::new(mat.cols() as usize, mat.rows() as usize, data_bytes);

                        // Enviar frame decodificado al main event
                        let _ = video_tx.send(MediaEvent::VideoRemoteFrame(frame, ts));
                        last_decoded_ts = ts;
                        // Actualizar FPS
                        frames_decoded += 1;

                        if last_fps_time.elapsed().as_secs_f32() >= 1.0 {
                            log_info(
                                &logger_c,
                                &format!("[DecoderThread] FPS: {}", frames_decoded),
                            );
                            frames_decoded = 0;
                            last_fps_time = Instant::now();
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        log_error(
                            &logger_c,
                            &format!("[DecoderThread] Buffer pop error: {}", e),
                        );
                    }
                }
            }
            log_info(&logger_c, "[DecoderThread] finalizado");
        });

        Self {
            shutdown,
            thread: Some(thread),
        }
    }
    /// Detener el hilo de decodificación
    /// Espera a que el hilo termine antes de regresar
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
