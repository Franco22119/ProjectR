use crate::components::encoded::errors::EncoderError;
use crate::config::EncoderConfig;
use opencv::{core, prelude::*, videoio};

/// Configuración y helper para acceso a la cámara del sistema.
///
/// `CamConfig` encapsula el `VideoCapture` de OpenCV con los campos
/// (width, height, fps) que son utilizadas por el encoder.
#[derive(Debug)]
pub struct CamConfig {
    pub cap: videoio::VideoCapture,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
}

impl CamConfig {
    /// Abre la cámara por defecto y aplica una configuración estándar.
    ///
    /// # Returns
    /// * `Ok(CamConfig)` - si la cámara se abre correctamente
    /// * `Err(EncoderError::InvalidCam)` - si no se pudo abrir la cámara o no está disponible
    pub fn new(config: &EncoderConfig) -> Result<Self, EncoderError> {
        #[cfg(target_os = "windows")]
        let mut cap = {
            let dshow = videoio::VideoCapture::new(config.camara_id, videoio::CAP_DSHOW);
            match dshow {
                Ok(c) if c.is_opened().unwrap_or(false) => c,
                _ => videoio::VideoCapture::new(config.camara_id, videoio::CAP_ANY)
                    .map_err(|_| EncoderError::InvalidCam)?,
            }
        };
        #[cfg(target_os = "macos")]
        let mut cap = videoio::VideoCapture::new(config.camara_id, videoio::CAP_ANY)
            .map_err(|_| EncoderError::InvalidCam)?;
        #[cfg(target_os = "linux")]
        let mut cap = videoio::VideoCapture::new(config.camara_id, videoio::CAP_V4L2)
            .map_err(|_| EncoderError::InvalidCam)?;

        if !cap.is_opened().map_err(|_| EncoderError::InvalidCam)? {
            return Err(EncoderError::InvalidCam);
        }

        let width = config.camara_width;
        let height = config.camara_height;
        let fps = config.camara_fps;

        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if let Ok(fourcc) = videoio::VideoWriter::fourcc('M', 'J', 'P', 'G') {
            cap.set(videoio::CAP_PROP_FOURCC, fourcc as f64).ok();
        }
        cap.set(videoio::CAP_PROP_FRAME_WIDTH, width as f64).ok();
        cap.set(videoio::CAP_PROP_FRAME_HEIGHT, height as f64).ok();
        cap.set(videoio::CAP_PROP_FPS, fps as f64).ok();

        Ok(Self {
            cap,
            width,
            height,
            fps,
        })
    }

    /// Lee un frame de la cámara y lo coloca en `frame`.
    ///
    /// # Arguments
    /// * `frame` - Mat mutable donde se almacenará el frame capturado
    ///
    /// # Returns
    /// * `Ok(true)` - si se leyó un frame con éxito
    /// * `Ok(false)` - si no hay frame disponible en este momento
    /// * `Err(opencv::Error)` - en caso de fallo de la API de OpenCV
    ///
    pub fn read(&mut self, frame: &mut core::Mat) -> opencv::Result<bool> {
        self.cap.read(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opencv::core::Mat;
    use std::time::Instant;

    #[test]
    fn test_camconfig_fps() {
        // Abrir cámara real
        let mut cam = match CamConfig::new(&EncoderConfig::default()) {
            Ok(c) => c,
            Err(e) => {
                println!("Error al inicializar la cámara: {:?}", e);
                return;
            }
        };

        let mut frame = Mat::default();

        let start = Instant::now();
        let mut frames = 0u32;

        // Medimos durante 3 segundos
        while start.elapsed().as_secs_f32() < 3.0 {
            match cam.read(&mut frame) {
                Ok(true) => {
                    if !frame.empty() {
                        frames += 1;
                    }
                }
                Ok(false) => { /* sin frame disponible */ }
                Err(e) => panic!("Error leyendo frame: {e}"),
            }
        }

        println!("TEST: {} frames capturados en 3s", frames);
        println!("TEST: FPS reales = {:.2}", frames as f32 / 3.0);

        // Si la cámara no devuelve nada, es error
        assert!(frames > 0, "CamConfig no entregó ningún frame");
    }
}
