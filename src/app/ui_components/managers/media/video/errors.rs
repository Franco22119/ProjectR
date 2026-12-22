use crate::app::ui_components::managers::session_handler::errors::SesssionHandlerError;
use crate::components::encoded::errors::EncoderError as ConfigCamError;

#[derive(Debug)]
pub enum CaptureError {
    CamConfigError(ConfigCamError),
    CamError(String),
    SendLocalPreviewFrameError,
    SendEncoderFrameError,
    BgrToRGBA(String),
    MatToI420Error(String),
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaptureError::CamConfigError(e) => {
                write!(f, "Error en la configuración de la cámara: {}", e)
            }
            CaptureError::CamError(e) => write!(f, "Error al acceder a la cámara: {}", e),
            CaptureError::SendLocalPreviewFrameError => {
                write!(f, "Error al enviar frame de preview local")
            }
            CaptureError::SendEncoderFrameError => {
                write!(f, "Error al enviar frame al encoder")
            }
            CaptureError::BgrToRGBA(e) => {
                write!(f, "Error al convertir BGR a RGBA: {}", e)
            }
            CaptureError::MatToI420Error(e) => {
                write!(f, "Error al convertir BGR a I420: {}", e)
            }
        }
    }
}

pub enum DecoderError {
    DecodeBufferError(String),
}

impl std::fmt::Display for DecoderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecoderError::DecodeBufferError(e) => {
                write!(f, "Error en el buffer del decodificador: {}", e)
            }
        }
    }
}

pub enum EncoderError {
    EncodeBufferError(String),
}

impl std::fmt::Display for EncoderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EncoderError::EncodeBufferError(e) => {
                write!(f, "Error en el buffer del codificador: {}", e)
            }
        }
    }
}

pub enum VideoManagerError {
    CaptureError(CaptureError),
    SessionHandlerError(SesssionHandlerError),
    InvalidSocket,
    PipesNotInitialized,
}

impl std::fmt::Display for VideoManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VideoManagerError::CaptureError(e) => {
                write!(f, "Error en CaptureThread: {}", e)
            }
            VideoManagerError::SessionHandlerError(e) => {
                write!(f, "Error en SessionHandler: {}", e)
            }
            VideoManagerError::InvalidSocket => write!(f, "Socket inválido"),
            VideoManagerError::PipesNotInitialized => {
                write!(f, "Los pipes de video no están inicializados")
            }
        }
    }
}

impl From<SesssionHandlerError> for VideoManagerError {
    fn from(err: SesssionHandlerError) -> Self {
        VideoManagerError::SessionHandlerError(err)
    }
}

impl From<ConfigCamError> for CaptureError {
    fn from(err: ConfigCamError) -> Self {
        CaptureError::CamConfigError(err)
    }
}

impl From<CaptureError> for VideoManagerError {
    fn from(err: CaptureError) -> Self {
        VideoManagerError::CaptureError(err)
    }
}
