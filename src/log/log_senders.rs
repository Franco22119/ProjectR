use crate::log::log_mensajes::LogMessage;
use crate::log::niveles::LogLevel;
use std::sync::mpsc::Sender;

/// Manda un mensaje de nivel Info al logger
pub fn log_info(sender: &Sender<LogMessage>, msg: &str) {
    let _ = sender.send(LogMessage::new(LogLevel::Info, msg));
}

/// Manda un mensaje de nivel Error al logger
pub fn log_error(sender: &Sender<LogMessage>, msg: &str) {
    let _ = sender.send(LogMessage::new(LogLevel::Error, msg));
}

/// Manda un mensaje de nivel Debug al logger
pub fn log_debug(sender: &Sender<LogMessage>, msg: &str) {
    let _ = sender.send(LogMessage::new(LogLevel::Debug, msg));
}
