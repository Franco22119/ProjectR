#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtpError {
    InvalidPacket,
    InvalidVersion,
    ConfigError(RtpConfigError),
}

impl std::fmt::Display for RtpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtpError::InvalidPacket => write!(f, "Paquete RTP inválido"),
            RtpError::InvalidVersion => write!(f, "Versión RTP inválida"),
            RtpError::ConfigError(e) => write!(f, "Error de configuración RTP: {}", e),
        }
    }
}

impl From<RtpConfigError> for RtpError {
    fn from(err: RtpConfigError) -> Self {
        RtpError::ConfigError(err)
    }
}

impl From<RtpError> for RtpEncodeError {
    fn from(err: RtpError) -> Self {
        RtpEncodeError::RtpError(err)
    }
}

impl From<RtpError> for RtpReceiverError {
    fn from(err: RtpError) -> Self {
        RtpReceiverError::RtpPacketError(err)
    }
}

// ------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtpConfigError {
    FileNotFound,
    ParseError,
    ReadError,
}

impl std::fmt::Display for RtpConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtpConfigError::FileNotFound => write!(f, "Archivo de configuración RTP no encontrado"),
            RtpConfigError::ParseError => write!(f, "Error al parsear la configuración RTP"),
            RtpConfigError::ReadError => write!(f, "Error leyendo el archivo de configuración RTP"),
        }
    }
}

impl From<RtpConfigError> for RtpEncodeError {
    fn from(err: RtpConfigError) -> Self {
        RtpEncodeError::ConfigError(err)
    }
}

impl From<RtpConfigError> for RtpReceiverError {
    fn from(err: RtpConfigError) -> Self {
        RtpReceiverError::ConfigError(err)
    }
}

// ------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtpEncodeError {
    PayloadTooLarge,
    UnsupportedCodec,
    EncodingError,
    H264PayloadError(RtpPayloadError),
    ConfigError(RtpConfigError),
    RtpError(RtpError),
}

impl std::fmt::Display for RtpEncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtpEncodeError::PayloadTooLarge => write!(f, "RTP payload demasiado grande"),
            RtpEncodeError::UnsupportedCodec => {
                write!(f, "Codec no soportado para la codificación RTP")
            }
            RtpEncodeError::EncodingError => write!(f, "Error durante la codificación RTP"),
            RtpEncodeError::H264PayloadError(e) => write!(f, "Error de payload H264: {}", e),
            RtpEncodeError::ConfigError(e) => write!(f, "Error de configuración RTP: {}", e),
            RtpEncodeError::RtpError(e) => write!(f, "Error RTP: {}", e),
        }
    }
}

impl From<RtpEncodeError> for RtpSenderError {
    fn from(err: RtpEncodeError) -> Self {
        RtpSenderError::CodecError(err)
    }
}

// ------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtpPayloadError {
    FragmentationError,
    EmptyFragmentList,
    InvalidPacketSize,
}

impl std::fmt::Display for RtpPayloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtpPayloadError::FragmentationError => write!(f, "Error al fragmentar el payload RTP"),
            RtpPayloadError::EmptyFragmentList => {
                write!(f, "Error al fragmentar: lista de fragmentos vacía")
            }
            RtpPayloadError::InvalidPacketSize => write!(
                f,
                "RTP Tamaño de paquete demasiado pequeño, revisar configuración"
            ),
        }
    }
}

impl From<RtpPayloadError> for RtpReceiverError {
    fn from(err: RtpPayloadError) -> Self {
        RtpReceiverError::PayloadError(err)
    }
}

impl From<RtpPayloadError> for RtpEncodeError {
    fn from(err: RtpPayloadError) -> Self {
        RtpEncodeError::H264PayloadError(err)
    }
}

// ------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtpSenderError {
    SocketError(String),
    CodecError(RtpEncodeError),
    SendError,
}

impl std::fmt::Display for RtpSenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtpSenderError::SocketError(msg) => write!(f, "Error de socket RTP: {}", msg),
            RtpSenderError::CodecError(e) => write!(f, "Error de códec RTP: {}", e),
            RtpSenderError::SendError => write!(f, "Error de envío RTP"),
        }
    }
}

// ------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtpReceiverError {
    SocketError(String),
    RtpPacketError(RtpError),
    CodecError(RtpEncodeError),
    ConfigError(RtpConfigError),
    ReceiverError(String),
    PayloadError(RtpPayloadError),
}

impl std::fmt::Display for RtpReceiverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtpReceiverError::SocketError(msg) => write!(f, "Error de socket RTP: {}", msg),
            RtpReceiverError::RtpPacketError(e) => write!(f, "Error de paquete RTP: {}", e),
            RtpReceiverError::CodecError(e) => write!(f, "Error de códec RTP: {}", e),
            RtpReceiverError::ConfigError(e) => write!(f, "Error de configuración RTP: {}", e),
            RtpReceiverError::ReceiverError(msg) => write!(f, "Error de receptor RTP: {}", msg),
            RtpReceiverError::PayloadError(e) => write!(f, "Error de payload RTP: {}", e),
        }
    }
}
