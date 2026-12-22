#[derive(Debug)]
pub enum FileManagerError {
    SendFileError(String),
    ReceiveFileError(String),
    IoError(std::io::Error),
    SctpError(String),
    FileCreateError(String),
}

impl std::fmt::Display for FileManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileManagerError::SendFileError(msg) => write!(f, "Error enviando archivo: {}", msg),
            FileManagerError::ReceiveFileError(msg) => {
                write!(f, "Error recibiendo archivo: {}", msg)
            }
            FileManagerError::IoError(e) => write!(f, "Error de E/S: {}", e),
            FileManagerError::SctpError(msg) => write!(f, "Error SCTP: {}", msg),
            FileManagerError::FileCreateError(msg) => {
                write!(f, "Error creando archivo: {}", msg)
            }
        }
    }
}

impl From<std::io::Error> for FileManagerError {
    fn from(error: std::io::Error) -> Self {
        FileManagerError::IoError(error)
    }
}

impl From<&str> for FileManagerError {
    fn from(error: &str) -> Self {
        FileManagerError::SendFileError(error.to_string())
    }
}
