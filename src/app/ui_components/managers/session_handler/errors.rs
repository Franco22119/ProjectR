use crate::app::ui_components::managers::session_handler::file_receiver::errors::SctpServerError;
use crate::app::ui_components::managers::session_handler::file_sender::errors::SctpClientError;
use crate::app::ui_components::managers::session_handler::receiver::errors::SessionReceiverError;
use crate::app::ui_components::managers::session_handler::sender::errors::{
    SenderWorkerError, SessionSenderError,
};
#[derive(Debug)]
pub enum SesssionHandlerError {
    SenderWorkerError(SenderWorkerError),
    SenderError(SessionSenderError),
    ReceiverError(SessionReceiverError),
    SocketCloneError(String),
    SendCommandError(String),
    SenderCommandNoInitialized,
    SenderWorkerNotInitialized,
    ReceiverWorkerNotInitialized,
    DtlsProcessingError(String),
    SctpServerError(SctpServerError),
    SctpClientError(SctpClientError),
    SctpNotInitialized,
    DtlsNotInitialized,
}

impl From<SenderWorkerError> for SesssionHandlerError {
    fn from(err: SenderWorkerError) -> Self {
        SesssionHandlerError::SenderWorkerError(err)
    }
}

impl From<SessionSenderError> for SesssionHandlerError {
    fn from(err: SessionSenderError) -> Self {
        SesssionHandlerError::SenderError(err)
    }
}

impl From<SessionReceiverError> for SesssionHandlerError {
    fn from(err: SessionReceiverError) -> Self {
        SesssionHandlerError::ReceiverError(err)
    }
}

impl From<SctpServerError> for SesssionHandlerError {
    fn from(err: SctpServerError) -> Self {
        SesssionHandlerError::SctpServerError(err)
    }
}

impl From<SctpClientError> for SesssionHandlerError {
    fn from(err: SctpClientError) -> Self {
        SesssionHandlerError::SctpClientError(err)
    }
}

impl std::fmt::Display for SesssionHandlerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SesssionHandlerError::SenderWorkerError(e) => {
                write!(f, "SesssionHandlerError - SenderError: {}", e)
            }
            SesssionHandlerError::SenderError(e) => {
                write!(f, "SesssionHandlerError - SenderError: {}", e)
            }
            SesssionHandlerError::ReceiverError(e) => {
                write!(f, "SesssionHandlerError - ReceiverError: {}", e)
            }
            SesssionHandlerError::SocketCloneError(e) => {
                write!(f, "SesssionHandlerError - SocketCloneError: {}", e)
            }
            SesssionHandlerError::SenderCommandNoInitialized => {
                write!(f, "SesssionHandlerError - SenderCommandNoInitialized")
            }
            SesssionHandlerError::SendCommandError(e) => {
                write!(f, "SesssionHandlerError - SendCommandError: {}", e)
            }
            SesssionHandlerError::SenderWorkerNotInitialized => {
                write!(f, "SesssionHandlerError - SenderWorkerNotInitialized")
            }
            SesssionHandlerError::ReceiverWorkerNotInitialized => {
                write!(f, "SesssionHandlerError - ReceiverWorkerNotInitialized")
            }
            SesssionHandlerError::DtlsProcessingError(e) => {
                write!(f, "SesssionHandlerError - DtlsProcessingError: {}", e)
            }
            SesssionHandlerError::SctpServerError(e) => {
                write!(f, "SesssionHandlerError - SctpServerError: {}", e)
            }
            SesssionHandlerError::SctpClientError(e) => {
                write!(f, "SesssionHandlerError - SctpClientError: {}", e)
            }
            SesssionHandlerError::SctpNotInitialized => {
                write!(f, "SesssionHandlerError - SctpNotInitialized")
            }
            SesssionHandlerError::DtlsNotInitialized => {
                write!(f, "SesssionHandlerError - DtlsNotInitialized")
            }
        }
    }
}
