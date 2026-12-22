use openssl::error::ErrorStack;
use std::{fmt, io};

#[derive(Debug)]
pub enum SecurityError {
    Io(io::Error),
    Openssl(ErrorStack),
    Crypto(String),
    Dtls(String),
    Srtp(String),
    Validation(String),
}

impl fmt::Display for SecurityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecurityError::Io(e) => write!(f, "error de IO: {}", e),
            SecurityError::Openssl(e) => write!(f, "Error OpenSSL: {}", e),
            SecurityError::Crypto(msg) => write!(f, "Error Crypto: {}", msg),
            SecurityError::Dtls(msg) => write!(f, "Dtls Error: {}", msg),
            SecurityError::Srtp(msg) => write!(f, "Error SRTP: {}", msg),
            SecurityError::Validation(msg) => write!(f, "Error de validación: {}", msg),
        }
    }
}

impl std::error::Error for SecurityError {}

impl From<io::Error> for SecurityError {
    fn from(e: io::Error) -> Self {
        SecurityError::Io(e)
    }
}

impl From<ErrorStack> for SecurityError {
    fn from(e: ErrorStack) -> Self {
        SecurityError::Openssl(e)
    }
}
