use crate::components::rtp::errors::RtpEncodeError;

#[derive(Debug)]
pub enum SessionSenderError {
    RtpEncodeError(RtpEncodeError),
    SendCommandError(String),
    DtlsLockError,
}

impl std::fmt::Display for SessionSenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionSenderError::RtpEncodeError(e) => write!(f, "SessionSenderError: {}", e),
            SessionSenderError::SendCommandError(e) => write!(f, "Send command error: {}", e),
            SessionSenderError::DtlsLockError => {
                write!(f, "DtlsLockError: failed to lock DTLS connection")
            }
        }
    }
}

impl From<RtpEncodeError> for SessionSenderError {
    fn from(err: RtpEncodeError) -> Self {
        SessionSenderError::RtpEncodeError(err)
    }
}

#[derive(Debug)]
pub enum SenderWorkerError {
    SendBytesError(String),
    SessionSenderError(SessionSenderError),
    SocketDisconnected,
    MaxRetriesExceeded,
    ConfigSocketError(String),
    SrtpLockError,
    SrtpProtectError(String),
    FileManagerLockError,
    Io(std::io::Error),
}

impl std::fmt::Display for SenderWorkerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SenderWorkerError::SendBytesError(e) => {
                write!(f, "SenderWorkerError - SendBytesError: {}", e)
            }

            SenderWorkerError::SessionSenderError(e) => {
                write!(f, "SenderWorkerError - SessionSenderError: {}", e)
            }

            SenderWorkerError::SocketDisconnected => {
                write!(f, "SenderWorkerError - SocketDisconnected: socket cerrado")
            }

            SenderWorkerError::MaxRetriesExceeded => write!(
                f,
                "SenderWorkerError - MaxRetriesExceeded: demasiados reintentos"
            ),

            SenderWorkerError::ConfigSocketError(e) => {
                write!(f, "SenderWorkerError - ConfigSocketError: {}", e)
            }

            SenderWorkerError::SrtpLockError => write!(f, "SenderWorkerError - SrtpLockError"),

            SenderWorkerError::SrtpProtectError(e) => {
                write!(f, "SenderWorkerError - SrtpProtectError: {}", e)
            }
            SenderWorkerError::FileManagerLockError => {
                write!(f, "SenderWorkerError - FileManagerLockError")
            }
            SenderWorkerError::Io(e) => write!(f, "SenderWorkerError - Io: {}", e),
        }
    }
}

impl From<SessionSenderError> for SenderWorkerError {
    fn from(err: SessionSenderError) -> Self {
        SenderWorkerError::SessionSenderError(err)
    }
}

impl From<std::io::Error> for SenderWorkerError {
    fn from(err: std::io::Error) -> Self {
        SenderWorkerError::Io(err)
    }
}
