use crate::app::ui_components::managers::files::errors::FileManagerError;

#[derive(Debug)]
pub enum SctpClientError {
    Shutdown,
    NoAssociation,
    NoAssociationHandle,
    EndpointLockPoisoned,
    AssociationLockPoisoned,
    AssociationHandleLockPoisoned,
    ConnectError(String),
    StreamError(String),
    DtlsError(String),
    FileManagerLock,
    FileManagerError(FileManagerError),
}

impl std::fmt::Display for SctpClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SctpClientError::Shutdown => write!(f, "SCTP server esta apagado"),
            SctpClientError::NoAssociation => write!(f, "No SCTP association"),
            SctpClientError::NoAssociationHandle => write!(f, "No handle SCTP association"),
            SctpClientError::EndpointLockPoisoned => {
                write!(f, "Fallo al adquirir lock SCTP endpoint")
            }
            SctpClientError::AssociationLockPoisoned => {
                write!(f, "Fallo al adquirir lock SCTP association")
            }
            SctpClientError::AssociationHandleLockPoisoned => {
                write!(f, "Fallo al adquirir lock SCTP association handle")
            }
            SctpClientError::ConnectError(msg) => write!(f, "Connect error: {}", msg),
            SctpClientError::DtlsError(msg) => write!(f, "DTLS error: {}", msg),
            SctpClientError::StreamError(msg) => write!(f, "Stream error: {}", msg),
            SctpClientError::FileManagerLock => write!(f, "File manager error"),
            SctpClientError::FileManagerError(e) => write!(f, "File manager error: {}", e),
        }
    }
}

impl From<FileManagerError> for SctpClientError {
    fn from(error: FileManagerError) -> Self {
        SctpClientError::FileManagerError(error)
    }
}
