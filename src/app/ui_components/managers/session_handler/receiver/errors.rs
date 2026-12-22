use crate::components::rtcp::errors::RtcpReceiverError;
use crate::components::rtp::errors::{RtpError, RtpReceiverError};

#[derive(Debug)]
pub enum SessionReceiverError {
    RtpReceiverError(RtpReceiverError),
    RtcpReceiverError(RtcpReceiverError),
    RtpPacketError(RtpError),
    SocketError(String),
    ConfigSocketError(String),
    PacketProcessingError(String),
    InvalidSsrcError(String),
    SrtpLockError,
    SrtpUnprotectError(String),
    DtlsLockError,
    DtlsDecryptError(String),
}

impl From<RtpReceiverError> for SessionReceiverError {
    fn from(err: RtpReceiverError) -> Self {
        SessionReceiverError::RtpReceiverError(err)
    }
}

impl From<RtcpReceiverError> for SessionReceiverError {
    fn from(err: RtcpReceiverError) -> Self {
        SessionReceiverError::RtcpReceiverError(err)
    }
}

impl From<RtpError> for SessionReceiverError {
    fn from(err: RtpError) -> Self {
        SessionReceiverError::RtpPacketError(err)
    }
}

impl std::fmt::Display for SessionReceiverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionReceiverError::RtpReceiverError(e) => {
                write!(f, "SessionReceiverError - RtpReceiverError: {}", e)
            }
            SessionReceiverError::RtcpReceiverError(e) => {
                write!(f, "SessionReceiverError - RtcpReceiverError: {}", e)
            }
            SessionReceiverError::RtpPacketError(e) => {
                write!(f, "SessionReceiverError - RtpPacketError: {}", e)
            }
            SessionReceiverError::SocketError(e) => {
                write!(f, "SessionReceiverError - SocketError: {}", e)
            }
            SessionReceiverError::ConfigSocketError(e) => {
                write!(f, "SessionReceiverError - ConfigSocketError: {}", e)
            }
            SessionReceiverError::PacketProcessingError(e) => {
                write!(f, "SessionReceiverError - PacketProcessingError: {}", e)
            }
            SessionReceiverError::InvalidSsrcError(e) => {
                write!(f, "SessionReceiverError - InvalidSsrcError: {}", e)
            }
            SessionReceiverError::SrtpLockError => write!(f, "SrtpLockError"),
            SessionReceiverError::SrtpUnprotectError(e) => write!(f, "SrtpUnprotectError: {e}"),
            SessionReceiverError::DtlsLockError => write!(f, "DtlsLockError"),
            SessionReceiverError::DtlsDecryptError(e) => {
                write!(f, "SessionReceiverError - DtlsDecryptError: {}", e)
            }
        }
    }
}
