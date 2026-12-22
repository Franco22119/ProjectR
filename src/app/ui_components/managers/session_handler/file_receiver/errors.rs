use crate::app::ui_components::managers::files::errors::FileManagerError;
#[derive(Debug)]
pub enum SctpServerError {
    Shutdown,
    NoAssociation,
    NoAssociationHandle,
    EndpointLockPoisoned,
    AssociationLockPoisoned,
    AssociationHandleLockPoisoned,
    StreamError(String),
    DtlsError(String),
    FileManagerLock,
    FileManagerError(FileManagerError),
}

impl std::fmt::Display for SctpServerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SctpServerError::Shutdown => write!(f, "SCTP server esta apagado"),
            SctpServerError::NoAssociation => write!(f, "No SCTP association"),
            SctpServerError::NoAssociationHandle => write!(f, "No handle SCTP association"),
            SctpServerError::EndpointLockPoisoned => {
                write!(f, "Fallo al adquirir lock SCTP endpoint")
            }
            SctpServerError::AssociationLockPoisoned => {
                write!(f, "Fallo al adquirir lock SCTP association")
            }
            SctpServerError::StreamError(msg) => write!(f, "Stream error: {}", msg),
            SctpServerError::AssociationHandleLockPoisoned => {
                write!(f, "Fallo al adquirir lock SCTP association handle")
            }
            SctpServerError::DtlsError(msg) => write!(f, "DTLS error: {}", msg),
            SctpServerError::FileManagerLock => write!(f, "File manager error"),
            SctpServerError::FileManagerError(e) => write!(f, "File manager error: {}", e),
        }
    }
}

impl From<FileManagerError> for SctpServerError {
    fn from(error: FileManagerError) -> Self {
        SctpServerError::FileManagerError(error)
    }
}
