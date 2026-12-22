use std::fmt;

#[derive(Debug)]
pub enum AuthError {
    InvalidCredentials,
    UserAlreadyExists,
    UserNotFound,
    InternalError(String),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::InvalidCredentials => write!(f, "Credenciales inválidas"),
            AuthError::UserAlreadyExists => write!(f, "El usuario ya existe"),
            AuthError::UserNotFound => write!(f, "El usuario no fue encontrado"),
            AuthError::InternalError(msg) => write!(f, "Error interno: {}", msg),
        }
    }
}

#[derive(Debug)]
pub enum CallError {
    UserNotOnline,
    TargetBusy,
    InvalidCallState,
    InternalError(String),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::UserNotOnline => write!(f, "El usuario no está en línea"),
            CallError::TargetBusy => write!(f, "El destinatario está ocupado"),
            CallError::InvalidCallState => write!(f, "Estado de llamada inválido"),
            CallError::InternalError(msg) => write!(f, "Error interno: {}", msg),
        }
    }
}

#[derive(Debug)]
pub enum SignalingError {
    InvalidSDP,
    InvalidCandidate,
    UserNotOnline,
    InternalError(String),
}

impl fmt::Display for SignalingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignalingError::InvalidSDP => write!(f, "SDP inválido"),
            SignalingError::InvalidCandidate => write!(f, "Candidato inválido"),
            SignalingError::UserNotOnline => write!(f, "El usuario no está en línea"),
            SignalingError::InternalError(msg) => write!(f, "Error interno: {}", msg),
        }
    }
}
