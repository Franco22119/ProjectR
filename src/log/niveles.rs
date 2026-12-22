/// Niveles de log disponibles para el sistema de logging.
/// Cada nivel determina la verbosidad de los mensajes registrados.
/// - Debug: Muestra todos los mensajes, incluyendo detalles de depuración.
/// - Info: Muestra mensajes informativos sobre el estado y progreso de los procesos.
/// - Error: Muestra solo mensajes de error críticos.
/// - Silent: No muestra ningún mensaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum LogLevel {
    Debug,  // Muestra todos los mensajes
    Info,   // Muestra mensajes informativos de los procesos
    Error,  // Muestra solo mensajes de error
    Silent, // No muestra ningun mensaje
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let level_str = match self {
            LogLevel::Info => "[INFO]",
            LogLevel::Debug => "[DEBUG]",
            LogLevel::Error => "[ERROR]",
            LogLevel::Silent => "[SILENT]",
        };
        write!(f, "{}", level_str)
    }
}

impl LogLevel {
    pub fn from_string(nivel: &str) -> Self {
        match nivel.to_lowercase().as_str() {
            "debug" => LogLevel::Debug,
            "info" => LogLevel::Info,
            "error" => LogLevel::Error,
            "silent" => LogLevel::Silent,
            _ => LogLevel::Info, // Nivel por defecto
        }
    }
}
