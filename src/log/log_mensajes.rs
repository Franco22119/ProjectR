use crate::log::niveles::LogLevel;
use chrono::{DateTime, Local};

/// Estructura que representa un mensaje de log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogMessage {
    pub level: LogLevel,
    pub message: String,
    pub timestamp: DateTime<Local>,
}

impl LogMessage {
    /// Crea un nuevo mensaje de log con el nivel, mensaje y timestamp actual.
    pub fn new(level: LogLevel, message: &str) -> Self {
        LogMessage {
            level,
            message: message.to_string(),
            timestamp: Local::now(),
        }
    }
}
