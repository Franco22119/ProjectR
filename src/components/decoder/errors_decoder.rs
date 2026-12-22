use std::fmt;

/// Errores exportados por el módulo `decoder`.
///
/// Solo se documentan las variantes públicas que forman parte de la API. Las variantes
/// reflejan fallos en la inicialización del backend, decodificación y conversión a OpenCV.
///
/// # Errors
/// * `BackendInitError(String)` - falla inicializando OpenH264
/// * `DecodeError(String)` - falla durante la decodificación de NALUs
/// * `InvalidFrame` - datos corruptos o sin frame válido
/// * `OpenCvError(String)` - error durante operaciones con OpenCV / Mat
#[derive(Debug)]
pub enum DecoderError {
    BackendInitError(String),
    DecodeError(String),
    InvalidFrame,
    OpenCvError(String),
}

impl fmt::Display for DecoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecoderError::BackendInitError(s) => write!(f, "Error inicializando backend: {}", s),
            DecoderError::DecodeError(s) => write!(f, "Error decodificando: {}", s),
            DecoderError::InvalidFrame => write!(f, "Frame inválido"),
            DecoderError::OpenCvError(s) => write!(f, "OpenCV error: {}", s),
        }
    }
}

impl std::error::Error for DecoderError {}
