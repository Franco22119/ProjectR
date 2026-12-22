use crate::components::protocol::errors::ProtocoloError;
use std::fmt;

pub enum GeneralError {
    ProtocoloError(ProtocoloError),
    ServerError(ServerError),
    ConnectionError(ConnectionError),
    TlsError(TlsError),
}

impl fmt::Debug for GeneralError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeneralError::ProtocoloError(e) => write!(f, "Protocolo error: {:?}", e),
            GeneralError::ServerError(e) => write!(f, "Server error: {:?}", e),
            GeneralError::ConnectionError(e) => write!(f, "Connection error: {:?}", e),
            GeneralError::TlsError(e) => write!(f, "TLS error: {:?}", e),
        }
    }
}

impl From<ProtocoloError> for GeneralError {
    fn from(e: ProtocoloError) -> Self {
        GeneralError::ProtocoloError(e)
    }
}

impl From<ServerError> for GeneralError {
    fn from(e: ServerError) -> Self {
        GeneralError::ServerError(e)
    }
}

impl From<ConnectionError> for GeneralError {
    fn from(e: ConnectionError) -> Self {
        GeneralError::ConnectionError(e)
    }
}

impl From<TlsError> for GeneralError {
    fn from(e: TlsError) -> Self {
        GeneralError::TlsError(e)
    }
}

impl fmt::Display for GeneralError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeneralError::ProtocoloError(e) => write!(f, "Protocolo error: {}", e),
            GeneralError::ServerError(e) => write!(f, "Server error: {}", e),
            GeneralError::ConnectionError(e) => write!(f, "Connection error: {}", e),
            GeneralError::TlsError(e) => write!(f, "TLS error: {}", e),
        }
    }
}

#[derive(Debug)]
pub enum ServerError {
    FailedToBind(String),
    FailedToAccept(String),
    ThreadError(String),
    InternalError(String),
    TLSHandshakeFailed(String),
    LockError,
    Other(String),
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerError::FailedToBind(msg) => write!(f, "Failed to bind to address: {}", msg),
            ServerError::FailedToAccept(msg) => write!(f, "Failed to accept connection: {}", msg),
            ServerError::ThreadError(msg) => write!(f, "Thread error: {}", msg),
            ServerError::InternalError(msg) => write!(f, "Internal server error: {}", msg),
            ServerError::TLSHandshakeFailed(msg) => write!(f, "TLS handshake failed: {}", msg),
            ServerError::Other(msg) => write!(f, "Server error: {}", msg),
            ServerError::LockError => write!(f, "Lock error occurred"),
        }
    }
}

#[derive(Debug)]
pub enum ConnectionError {
    ReadFailed(String),
    WriteFailed(String),
    ClientDisconnected,
    ParseError(String),
    InvalidMessage(String),
    InternalError(String),
}

impl fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectionError::ReadFailed(msg) => {
                write!(f, "Failed to read from connection: {}", msg)
            }
            ConnectionError::WriteFailed(msg) => {
                write!(f, "Failed to write to connection: {}", msg)
            }
            ConnectionError::ClientDisconnected => write!(f, "Client disconnected"),
            ConnectionError::ParseError(msg) => write!(f, "Failed to parse message: {}", msg),
            ConnectionError::InvalidMessage(msg) => write!(f, "Invalid message received: {}", msg),
            ConnectionError::InternalError(msg) => write!(f, "Internal connection error: {}", msg),
        }
    }
}

#[derive(Debug)]
pub enum TlsError {
    CryptoInstallationFailed(String),
    CertificateLoadFailed(String),
    PrivateKeyLoadFailed(String),
}

// Cambiar estos mensajes a español y sin recibir nada algunos.
impl fmt::Display for TlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TlsError::CryptoInstallationFailed(msg) => {
                write!(f, "Fallo en la instalación de criptografía: {}", msg)
            }
            TlsError::CertificateLoadFailed(msg) => {
                write!(f, "Fallo al cargar el certificado: {}", msg)
            }
            TlsError::PrivateKeyLoadFailed(msg) => {
                write!(f, "Fallo al cargar la clave privada: {}", msg)
            }
        }
    }
}
