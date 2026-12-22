#[derive(Debug)]
pub enum LoggerError {
    IoError,
}

impl std::fmt::Display for LoggerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoggerError::IoError => write!(f, "Error de entrada/salida en el logger"),
        }
    }
}
