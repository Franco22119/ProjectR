#[derive(Debug)]
pub enum AudioCaptureError {
    NoInputDevice,
    StreamBuildError(String),
    StreamPlayError(String),
    InputConfigError(String),
    UnknownError(String),
}

impl std::fmt::Display for AudioCaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioCaptureError::NoInputDevice => write!(f, "Device no encontrado"),
            AudioCaptureError::StreamBuildError(msg) => {
                write!(f, "Error al construir el stream: {}", msg)
            }
            AudioCaptureError::StreamPlayError(msg) => {
                write!(f, "Error al reproducir el stream: {}", msg)
            }
            AudioCaptureError::InputConfigError(msg) => {
                write!(f, "Error en la configuración de entrada: {}", msg)
            }
            AudioCaptureError::UnknownError(msg) => write!(f, "Error desconocido: {}", msg),
        }
    }
}
#[derive(Debug)]
pub enum AudioEncodeError {
    EncodeError(String),
    EncodeBufferError(String),
}

impl std::fmt::Display for AudioEncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioEncodeError::EncodeError(msg) => {
                write!(f, "Error de codificación de audio: {}", msg)
            }
            AudioEncodeError::EncodeBufferError(msg) => {
                write!(f, "Error en el buffer de codificación de audio: {}", msg)
            }
        }
    }
}
#[derive(Debug)]
pub enum AudioDecodeError {
    DecodeError(String),
    DecodeBufferError(String),
}

impl std::fmt::Display for AudioDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioDecodeError::DecodeError(msg) => {
                write!(f, "Error de decodificación de audio: {}", msg)
            }
            AudioDecodeError::DecodeBufferError(msg) => {
                write!(f, "Error en el buffer de decodificación de audio: {}", msg)
            }
        }
    }
}
#[derive(Debug)]
pub enum AudioManagerError {
    CaptureError(AudioCaptureError),
    EncodeError(AudioEncodeError),
    DecodeError(AudioDecodeError),
}

impl std::fmt::Display for AudioManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioManagerError::CaptureError(e) => write!(f, "Error de captura de audio: {}", e),
            AudioManagerError::EncodeError(e) => write!(f, "Error de codificación de audio: {}", e),
            AudioManagerError::DecodeError(e) => {
                write!(f, "Error de decodificación de audio: {}", e)
            }
        }
    }
}

impl From<AudioCaptureError> for AudioManagerError {
    fn from(err: AudioCaptureError) -> Self {
        AudioManagerError::CaptureError(err)
    }
}

impl From<AudioEncodeError> for AudioManagerError {
    fn from(err: AudioEncodeError) -> Self {
        AudioManagerError::EncodeError(err)
    }
}

impl From<AudioDecodeError> for AudioManagerError {
    fn from(err: AudioDecodeError) -> Self {
        AudioManagerError::DecodeError(err)
    }
}

#[derive(Debug)]
pub enum AudioPlayerError {
    OutputDeviceUnavailable,
    StreamCreationFailed(String),
    StreamBuildFailed(String),
    StreamPlayFailed(String),
}

impl std::fmt::Display for AudioPlayerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioPlayerError::OutputDeviceUnavailable => {
                write!(f, "Dispositivo de salida no disponible")
            }
            AudioPlayerError::StreamCreationFailed(msg) => {
                write!(f, "Fallo en la creación del stream: {}", msg)
            }
            AudioPlayerError::StreamBuildFailed(msg) => {
                write!(f, "Fallo al construir el stream: {}", msg)
            }
            AudioPlayerError::StreamPlayFailed(msg) => {
                write!(f, "Fallo al reproducir el stream: {}", msg)
            }
        }
    }
}
