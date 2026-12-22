#[derive(Debug, Clone)]
pub enum RtcpError {
    InvalidHeader,
    InvalidPacketType,
    InsufficientData(String),
    Invalid(String),
}

impl std::fmt::Display for RtcpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtcpError::InvalidHeader => write!(f, "Invalid RTCP header"),
            RtcpError::InvalidPacketType => write!(f, "Invalid RTCP packet type"),
            RtcpError::InsufficientData(msg) => {
                write!(f, "Data insufficient para RTCP: {}", msg)
            }
            RtcpError::Invalid(msg) => write!(f, "RTCP error: {}", msg),
        }
    }
}

#[derive(Debug, Clone)]
pub enum RtcpReceiverError {
    RtcpError(RtcpError),
    SessionTXChannelSendError,
    InvalidSSRC(u32),
    Other(String),
}

impl std::fmt::Display for RtcpReceiverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RtcpReceiverError::RtcpError(err) => write!(f, "Error RTCP: {}", err),
            RtcpReceiverError::SessionTXChannelSendError => {
                write!(f, "Error al enviar mensaje al canal de la sesión")
            }
            RtcpReceiverError::InvalidSSRC(ssrc) => write!(f, "SSRC inválido: {}", ssrc),
            RtcpReceiverError::Other(msg) => write!(f, "Error: {}", msg),
        }
    }
}
