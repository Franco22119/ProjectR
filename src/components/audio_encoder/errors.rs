pub enum AudioEncoderError {
    InvalidChannels,
    EncoderCreationFailed,
    EncodingFailed,
}

impl std::fmt::Display for AudioEncoderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioEncoderError::InvalidChannels => write!(f, "Número de canales inválido"),
            AudioEncoderError::EncoderCreationFailed => write!(f, "Fallo al crear el codificador"),
            AudioEncoderError::EncodingFailed => write!(f, "Fallo al codificar el audio"),
        }
    }
}
