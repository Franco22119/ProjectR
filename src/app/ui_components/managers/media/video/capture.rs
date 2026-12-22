use crate::app::ui_components::managers::media::video::errors::CaptureError;
use crate::app::ui_components::media_ui::media_state::FrameBuffer;
use crate::components::encoded::cam::CamConfig;
use crate::log::prelude::*;
use crate::{app::ui_components::media_ui::media_event::MediaEvent, config::EncoderConfig};
use opencv::{core::Mat, imgproc, prelude::*};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
};
use std::thread::{self, JoinHandle};

/// Hilo de captura de video desde la camara
/// Contiene la logica para capturar frames, convertirlos y enviarlo al Pipeline de video
#[derive(Debug)]
pub struct CaptureThread {
    shutdown: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CaptureThread {
    /// Crear y lanzar el hilo de captura de video
    /// Devuelve un error si no se puede iniciar la camara
    pub fn new_and_capture(
        cam_config: &EncoderConfig,
        event_tx: Sender<MediaEvent>,
        log: Sender<LogMessage>,
    ) -> Result<Self, CaptureError> {
        let shutdown = Arc::new(AtomicBool::new(false));
        let cam = CamConfig::new(cam_config)?;
        let shutdown_clone = shutdown.clone();
        let handle = thread::spawn(move || {
            if let Err(e) = CaptureThread::capture(shutdown_clone, cam, event_tx, log.clone()) {
                log_error(&log, &format!("Error en CaptureThread: {}", e));
            }
        });
        Ok(Self {
            shutdown,
            thread: Some(handle),
        })
    }

    /// Lógica principal del hilo de captura
    /// Captura frames, los convierte y los envía a través del canal
    /// Devuelve un error si ocurre algún problema durante la captura o el envío
    pub fn capture(
        shutdown: Arc<AtomicBool>,
        mut cam: CamConfig,
        event_tx: Sender<MediaEvent>,
        log: Sender<LogMessage>,
    ) -> Result<(), CaptureError> {
        let mut cap_last = std::time::Instant::now();
        let mut cap_count = 0u32;
        loop {
            if shutdown.load(Ordering::SeqCst) {
                break;
            }

            let mut frame_bgr = Mat::default();
            match cam.read(&mut frame_bgr) {
                Ok(true) if !frame_bgr.empty() => {
                    let frame_ready = if frame_bgr.cols() != cam.width
                        || frame_bgr.rows() != cam.height
                    {
                        let mut resized = Mat::default();
                        imgproc::resize(
                            &frame_bgr,
                            &mut resized,
                            opencv::core::Size::new(cam.width, cam.height),
                            0.0,
                            0.0,
                            imgproc::INTER_LINEAR,
                        )
                        .map_err(|e| CaptureError::CamError(e.to_string()))?;
                        resized
                    } else {
                        frame_bgr
                    };
                    // Convertir frame BGR a RGBA
                    let (frame_rgba, w, h) = imagen_color(&frame_ready)?;
                    // Convertir frame BGR a YUV I420
                    let (yuv_frame, yuv_w, yuv_h) = imagen_yuv_i420(&frame_ready)?;

                    // Enviar frame RGBA para preview local
                    event_tx
                        .send(MediaEvent::VideoLocalFrame(FrameBuffer::new(
                            w, h, frame_rgba,
                        )))
                        .map_err(|_| CaptureError::SendLocalPreviewFrameError)?;

                    // Enviar frame YUV al encoder
                    event_tx
                        .send(MediaEvent::FrameToEncode(FrameBuffer::new(
                            yuv_w, yuv_h, yuv_frame,
                        )))
                        .map_err(|_| CaptureError::SendEncoderFrameError)?;

                    cap_count += 1;

                    if cap_last.elapsed().as_secs_f32() >= 1.0 {
                        log_info(
                            &log,
                            &format!(
                                "FPS: {}",
                                cap_count as f32 / cap_last.elapsed().as_secs_f32()
                            ),
                        );
                        cap_count = 0;
                        cap_last = std::time::Instant::now();
                    }
                }
                Ok(false) => continue,
                Err(e) => {
                    return Err(CaptureError::CamError(e.to_string()));
                }
                _ => (),
            }
        }
        log_info(&log, "CaptureThread finalizado");
        Ok(())
    }

    /// Detener el hilo de captura de video
    /// Espera a que el hilo termine antes de regresar
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Convertir una imagen Mat BGR a RGBA
fn imagen_color(mat_bgr: &Mat) -> Result<(Vec<u8>, usize, usize), CaptureError> {
    let mut mat_i420 = Mat::default();

    imgproc::cvt_color_def(mat_bgr, &mut mat_i420, imgproc::COLOR_BGR2RGBA)
        .map_err(|e| CaptureError::BgrToRGBA(e.to_string()))?;

    let w = mat_i420.cols() as usize;
    let h = mat_i420.rows() as usize;

    let bytes = mat_i420
        .data_bytes()
        .map_err(|e| CaptureError::BgrToRGBA(e.to_string()))?;
    Ok((bytes.to_vec(), w, h))
}

/// Convertir una imagen Mat BGR a YUV I420
fn imagen_yuv_i420(mat_bgr: &Mat) -> Result<(Vec<u8>, usize, usize), CaptureError> {
    let mut mat_i420 = Mat::default();

    imgproc::cvt_color_def(mat_bgr, &mut mat_i420, imgproc::COLOR_BGR2YUV_I420)
        .map_err(|e| CaptureError::MatToI420Error(e.to_string()))?;

    let w = mat_bgr.cols() as usize;
    let h = mat_bgr.rows() as usize;

    let bytes = mat_i420
        .data_bytes()
        .map_err(|e| CaptureError::MatToI420Error(e.to_string()))?;

    Ok((bytes.to_vec(), w, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc::channel, time::Instant};

    /// Test para iniciar la captura de video desde la camara real | Si no hay camara, el test se saltea
    #[test]
    fn test_start_capture_real_camera_fps() {
        // Canal de eventos dummy
        let (event_tx, event_rx) = channel::<MediaEvent>();
        let (log_tx, _log_rx) = channel::<LogMessage>();

        // Lanzar hilo de captura REAL
        let capture = CaptureThread::new_and_capture(&EncoderConfig::default(), event_tx, log_tx);
        if capture.is_err() {
            println!(
                "No se pudo iniciar la captura real de la cámara: {:?}",
                capture.err()
            );
            return;
        }
        let mut capture = capture.unwrap();

        // Contar FPS reales
        let start = Instant::now();
        let mut frames = 0;

        while start.elapsed().as_secs_f32() < 15.0 {
            if let Ok(_frame) = event_rx.recv_timeout(std::time::Duration::from_millis(200)) {
                frames += 1;
            }
        }

        // Detener captura
        capture.shutdown();

        println!("TEST: {} frames capturados en 3 segundos", frames);
        println!("TEST: FPS reales = {:.2}", frames as f32 / 3.0);

        assert!(frames > 0, "La cámara no devolvió ni un solo frame");
    }
}
