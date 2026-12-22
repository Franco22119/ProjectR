use crate::components::encoded::errors::EncoderError;
// use opencv::core;
use crate::config::EncoderConfig as AppEncoderConfig;
use openh264::{
    OpenH264API,
    encoder::{BitRate, Complexity, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, QpRange},
    formats::YUVSource,
};

/// Fuente de datos YUV en formato I420 (YUV420p)
/// - Plano Y: ancho x alto bytes
/// - Plano U: (ancho/2) x (alto/2) bytes
/// - Plano V: (ancho/2) x (alto/2) bytes
/// - Stride del plano Y = ancho
/// - Stride de los planos U y V = ancho / 2
/// - Los datos se almacenan en un solo buffer contiguo
/// - Orden de los planos: Y, U, V
pub struct I420Source<'a> {
    width: usize,
    height: usize,
    data: &'a [u8],
}

/// Implementación de YUVSource para I420Source
/// Permite que el codificador x264 lea los datos YUV desde esta estructura
/// en el formato esperado.
/// - dimensions(): devuelve el ancho y alto del frame
/// - strides(): devuelve los strides de los planos Y, U y V
/// - y(), u(), v(): devuelven los slices de bytes correspondientes a cada plano
/// - El codificador x264 usará estos métodos para acceder a los datos YUV
impl<'a> YUVSource for I420Source<'a> {
    /// Devuelve las dimensiones del frame (ancho, alto)
    fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    /// Devuelve los strides de los planos Y, U y V
    fn strides(&self) -> (usize, usize, usize) {
        // En formato I420, el plano Y tiene stride = width,
        // y los planos U y V tienen stride = width / 2
        (self.width, self.width / 2, self.width / 2)
    }

    /// Devuelve el slice de bytes del plano Y
    fn y(&self) -> &[u8] {
        let y_size = self.width.saturating_mul(self.height);
        self.data.get(0..y_size).unwrap_or(&[])
    }

    /// Devuelve el slice de bytes del plano U
    fn u(&self) -> &[u8] {
        let y_size = self.width.saturating_mul(self.height);
        let uv_size = y_size / 4;
        let u_start = y_size;
        self.data.get(u_start..u_start + uv_size).unwrap_or(&[])
    }

    /// Devuelve el slice de bytes del plano V
    fn v(&self) -> &[u8] {
        let y_size = self.width.saturating_mul(self.height);
        let uv_size = y_size / 4;
        let v_start = y_size + uv_size;
        self.data.get(v_start..v_start + uv_size).unwrap_or(&[])
    }
}

/// Crea una instancia de I420Source a partir de los bytes crudos en formato I420
/// - width: ancho del frame
/// - height: alto del frame
/// - data: vector de bytes contiguos en formato I420 (Y, U, V)
///   Devuelve una instancia de I420Source
impl<'a> I420Source<'a> {
    fn from_i420_bytes(width: usize, height: usize, data: &'a [u8]) -> Self {
        Self {
            width,
            height,
            data,
        }
    }
}

pub struct H264Encoder {
    encoder: Encoder,
}

impl H264Encoder {
    pub fn new(config: &AppEncoderConfig) -> Result<Self, EncoderError> {
        let api = OpenH264API::from_source();
        let config = EncoderConfig::new()
            .skip_frames(config.skip_frames)
            .bitrate(BitRate::from_bps(config.bitrate))
            .max_frame_rate(FrameRate::from_hz(config.max_frame_rate as f32))
            .usage_type(openh264::encoder::UsageType::CameraVideoRealTime)
            .rate_control_mode(openh264::encoder::RateControlMode::Bitrate)
            .num_threads(config.num_threads.max(1) as u16)
            .adaptive_quantization(config.adaptative_quantization)
            .scene_change_detect(config.scene_change_detect)
            .background_detection(config.background_detection)
            .long_term_reference(config.long_term_reference)
            .profile(openh264::encoder::Profile::Baseline)
            .complexity(Complexity::Low)
            .qp(QpRange::new(config.qp_min, config.qp_max))
            .intra_frame_period(IntraFramePeriod::from_num_frames(config.intra_frame_period));

        let encoder = Encoder::with_api_config(api, config)
            .map_err(|e| EncoderError::InitializationError(e.to_string()))?;
        Ok(H264Encoder { encoder })
    }

    pub fn encode(
        &mut self,
        i420_bytes: &[u8],
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>, EncoderError> {
        // Validar dimensiones pares y longitud mínima de buffer I420
        if width == 0 || height == 0 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
            return Err(EncoderError::ErrorEncodingFrame);
        }
        let expected_len = width * height * 3 / 2;
        if i420_bytes.len() < expected_len {
            return Err(EncoderError::ErrorEncodingFrame);
        }
        // Crear fuente de datos I420
        let yuv_source = I420Source::from_i420_bytes(width, height, i420_bytes);

        // Codificar frame
        let bitstream = self
            .encoder
            .encode(&yuv_source)
            .map_err(|_| EncoderError::ErrorEncodingFrame)?;
        Ok(bitstream.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opencv::core::{self, MatExprTraitConst, MatTraitManual};
    use opencv::imgproc;
    use opencv::prelude::Mat;
    #[test]
    fn test_encode_frame() {
        // Crear un Mat BGR de prueba (por ejemplo, una imagen negra de 640x480)
        let width: usize = 640;
        let height: usize = 480;
        let mat_bgr: Mat = Mat::zeros(height as i32, width as i32, core::CV_8UC3)
            .unwrap()
            .to_mat()
            .unwrap();
        let mut mat_i420 = Mat::default();

        // Convertir BGR a I420
        imgproc::cvt_color_def(&mat_bgr, &mut mat_i420, imgproc::COLOR_BGR2YUV_I420).unwrap();
        // Obtener los bytes
        let i420_bytes: &[u8] = mat_i420.data_bytes_mut().unwrap();
        // Intentar codificar el frame
        match H264Encoder::new(&AppEncoderConfig::default())
            .and_then(|mut encoder| encoder.encode(i420_bytes, width, height))
        {
            Ok(encoded_bytes) => {
                println!(
                    "Frame codificado exitosamente, tamaño: {} bytes",
                    encoded_bytes.len()
                );
                assert!(!encoded_bytes.is_empty());
            }
            Err(e) => {
                panic!("Error al codificar frame: {}", e);
            }
        }
    }

    #[test]
    fn test_encode_fps() {
        // Configuración de prueba
        let width: usize = 1280;
        let height: usize = 720;
        let num_frames: usize = 100; // cantidad de frames a codificar

        // Crear encoder
        let mut encoder =
            H264Encoder::new(&AppEncoderConfig::default()).expect("No se pudo crear el encoder");

        // Crear un Mat BGR de prueba (negro)
        let mat_bgr: Mat = Mat::zeros(height as i32, width as i32, core::CV_8UC3)
            .unwrap()
            .to_mat()
            .unwrap();

        // Convertir BGR a I420
        let mut mat_i420 = Mat::default();
        imgproc::cvt_color_def(&mat_bgr, &mut mat_i420, imgproc::COLOR_BGR2YUV_I420).unwrap();
        let i420_bytes: Vec<u8> = mat_i420.data_bytes_mut().unwrap().to_vec();

        // Medir tiempo de codificación
        let start = std::time::Instant::now();
        for _ in 0..num_frames {
            let _ = encoder
                .encode(&i420_bytes, width, height)
                .expect("Error codificando frame");
        }
        let duration = start.elapsed();
        let fps = num_frames as f64 / duration.as_secs_f64();

        println!(
            "Codificados {} frames en {:?} => {:.2} FPS promedio",
            num_frames, duration, fps
        );
    }
}
