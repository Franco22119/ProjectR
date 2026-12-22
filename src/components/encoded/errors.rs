// Define errores posibles del encoder x264 y cámara

use std::fmt;

/// Errores públicos expuestos por el módulo `encoded`.
///
/// Describe las condiciones de error que pueden ocurrir al inicializar la cámara,
/// crear el encoder x264 o durante la codificación de frames.
///
/// # Errors
/// * `InvalidCam` - no se pudo abrir o leer la cámara
/// * `InvalidApertureEncoder` - error al crear/abrir el encoder x264
/// * `ErrorEncodingFrame` - error durante la codificación de un frame
/// * `InvalidFrame` - frame mal formado o buffer inválido
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncoderError {
    InvalidCam,
    InvalidApertureEncoder,
    ErrorEncodingFrame,
    InvalidFrame,
    InitializationError(String),
    InvalidFrameRGB(String),
    ConversionError(String),
    InvalidFrameSize(String),
    Other(String),
}

impl fmt::Display for EncoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncoderError::InvalidCam => write!(f, "No se pudo abrir la cámara"),
            EncoderError::InvalidApertureEncoder => write!(f, "Error al crear encoder x264"),
            EncoderError::ErrorEncodingFrame => write!(f, "Error codificando frame"),
            EncoderError::InvalidFrame => write!(f, "Frame inválido"),
            EncoderError::InvalidFrameRGB(error) => write!(f, "Frame RGB {}inválido", error),
            EncoderError::InitializationError(error) => {
                write!(f, "Error de inicialización de Encoder: {}", error)
            }
            EncoderError::ConversionError(error) => {
                write!(f, "Error de conversión de formato: {}", error)
            }
            EncoderError::InvalidFrameSize(error) => {
                write!(f, "Tamaño de frame inválido: {}", error)
            }
            EncoderError::Other(msg) => write!(f, "Error desconocido: {}", msg),
        }
    }
}
