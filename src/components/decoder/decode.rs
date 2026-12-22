use crate::components::decoder::errors_decoder::DecoderError;
// use opencv::core;
use opencv::{imgproc, prelude::*};
use openh264::OpenH264API;
use openh264::decoder::{DecodedYUV, Decoder as OH264Decoder, DecoderConfig, Flush};
use openh264::formats::YUVSource;

/// Estructura que representa un frame YUV decodificado
/// con sus planos y dimensiones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedYuvFrame {
    pub width: usize,
    pub height: usize,
    pub y_plane: Vec<u8>,
    pub u_plane: Vec<u8>,
    pub v_plane: Vec<u8>,
    pub stride_y: usize,
    pub stride_u: usize,
    pub stride_v: usize,
}

/// Decodificador de NALUs H.264 a frames BGR
/// - new(): crea una instancia del decodificador
/// - decodificador(): decodifica NALUs y devuelve un frame BGR
///   o None si no hay frame disponible
pub struct NaluDecoder {
    decoder: OH264Decoder,
}

impl NaluDecoder {
    /// Crea una nueva instancia del decodificador H.264
    /// Devuelve un DecoderError si no se puede inicializar el backend
    pub fn new() -> Result<Self, DecoderError> {
        let api = OpenH264API::from_source();
        let config = DecoderConfig::new().flush_after_decode(Flush::Auto);

        let decoder = OH264Decoder::with_api_config(api, config)
            .map_err(|e| DecoderError::BackendInitError(format!("{:?}", e)))?;
        Ok(Self { decoder })
    }

    /// Decodifica los NALUs H.264 y devuelve un frame BGR (Mat de OpenCV)
    /// o None si no hay frame disponible en este momento.
    /// Devuelve un DecoderError en caso de fallo de decodificación o conversión.
    /// # Arguments
    /// * `nalus` - slice de bytes con los NALUs H.264
    pub fn decodificador(&mut self, nalus: &[u8]) -> Result<Option<DecodedYuvFrame>, DecoderError> {
        match self.decoder.decode(nalus) {
            // Cuando devuelve Some, hay un frame listo
            Ok(Some(decoded_yuv)) => {
                let yuv_frame = Self::convert_decoded_yuv(&decoded_yuv)?;
                Ok(Some(yuv_frame))
            }
            Ok(None) => Ok(None),
            Err(e) => Err(DecoderError::DecodeError(format!("{:?}", e))),
        }
    }

    /// Convierte DecodedYUV a DecodedYuvFrame
    /// Devuelve DecodedYuvFrame o DecoderError en caso de fallo.
    /// # Arguments
    /// * `yuv` - referencia a DecodedYUV
    fn convert_decoded_yuv(yuv: &DecodedYUV) -> Result<DecodedYuvFrame, DecoderError> {
        let (width, height) = yuv.dimensions();
        let (y, u, v) = yuv.strides();

        Ok(DecodedYuvFrame {
            width,
            height,
            y_plane: yuv.y().to_vec(),
            u_plane: yuv.u().to_vec(),
            v_plane: yuv.v().to_vec(),
            stride_y: y,
            stride_u: u,
            stride_v: v,
        })
    }
}

/// Convierte un frame YUV420 (DecodedYuvFrame) a Mat BGR usando OpenCV
/// Devuelve Mat en formato BGR o un opencv::Error en caso de fallo
/// # Arguments
/// * `frame` - referencia a DecodedYuvFrame
pub fn yuv420_to_rgba_mat(frame: &DecodedYuvFrame) -> Result<Mat, opencv::Error> {
    let w = frame.width as i32;
    let h = frame.height as i32;

    // Mat YUV contiguo (height * 3/2 x width)
    let mut yuv_data = Vec::with_capacity((h * w * 3 / 2) as usize);

    let copy_plane = |dst: &mut Vec<u8>, src: &[u8], stride: usize, width: usize, height: usize| {
        for row in 0..height {
            let start = row * stride;
            let end = start + width;
            dst.extend_from_slice(&src[start..end]);
        }
    };

    copy_plane(
        &mut yuv_data,
        &frame.y_plane,
        frame.stride_y,
        frame.width,
        frame.height,
    );

    copy_plane(
        &mut yuv_data,
        &frame.u_plane,
        frame.stride_u,
        frame.width / 2,
        frame.height / 2,
    );

    copy_plane(
        &mut yuv_data,
        &frame.v_plane,
        frame.stride_v,
        frame.width / 2,
        frame.height / 2,
    );

    let mat_temp = Mat::from_slice(&yuv_data)?;
    let mat_yuv = mat_temp.reshape(1, h * 3 / 2)?;

    // Mat destino en BGR
    let mut mat_bgr = Mat::default();

    // Convertir YUV -> RGBA usando OpenCV
    imgproc::cvt_color_def(&mat_yuv, &mut mat_bgr, imgproc::COLOR_YUV2RGBA_I420)?;
    Ok(mat_bgr)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_decoder_initialization() {
        let decoder = NaluDecoder::new();
        assert!(
            decoder.is_ok(),
            "El decodificador no se inicializó correctamente"
        );
    }

    #[test]
    fn test_decode_invalid_nalus() {
        let mut decoder = NaluDecoder::new().unwrap();
        let invalid_nalus = vec![0x00, 0x01, 0x02]; // Datos inválidos
        let result = decoder.decodificador(&invalid_nalus);
        assert!(
            result.is_err(),
            "El decodificador no manejó datos inválidos correctamente"
        );
    }

    #[test]
    fn test_decode_empty_input() {
        let mut decoder = NaluDecoder::new().unwrap();
        let empty_nalus: Vec<u8> = vec![];
        let result = decoder.decodificador(&empty_nalus);
        assert!(
            result.is_ok(),
            "El decodificador no manejó entrada vacía correctamente"
        );
        assert!(
            result.unwrap().is_none(),
            "El decodificador debería devolver None para entrada vacía"
        );
    }
}
