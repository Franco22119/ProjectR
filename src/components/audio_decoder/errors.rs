pub enum AudioDecoderError {
    InvalidChannels,
    DecoderCreationFailed,
    DecodingFailed,
}

impl std::fmt::Display for AudioDecoderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioDecoderError::InvalidChannels => write!(f, "Número de canales inválido"),
            AudioDecoderError::DecoderCreationFailed => {
                write!(f, "Fallo al crear el decodificador")
            }
            AudioDecoderError::DecodingFailed => write!(f, "Fallo al decodificar el audio"),
        }
    }
}
