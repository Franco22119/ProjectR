use crate::config::LogConfig;
use crate::log::error::LoggerError;
use crate::log::log_mensajes::LogMessage;
use crate::log::niveles::LogLevel;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

/// Estructura del logger que maneja los mensajes de log en un hilo separado.
/// Escribe los mensajes en un archivo y los muestra en consola según el nivel de log configurado.
/// # Niveles
/// * Debug: Muestra todos los mensajes
/// * Info: Muestra mensajes informativos de los procesos
/// * Error: Muestra solo mensajes de error
/// * Silent: No muestra ningun mensaje (Usado para tests o casos particulares)
#[derive(Debug)]
pub struct Logger {
    sender: Sender<LogMessage>,
}

impl Logger {
    /// Crea una nueva instancia de Logger con el nivel mínimo especificado.
    /// # Argumentos
    /// * `nivel_minimo`: Nivel mínimo de log (LogLevel)
    /// # Niveles
    /// * Debug: Muestra todos los mensajes
    /// * Info: Muestra mensajes informativos de los procesos
    /// * Error: Muestra solo mensajes de error
    /// * Silent: No muestra ningun mensaje (Usado para tests o casos particulares)
    pub fn new(config: &LogConfig) -> Self {
        let (tx, rx): (Sender<LogMessage>, Receiver<LogMessage>) = mpsc::channel();
        let nivel_minimo = LogLevel::from_string(&config.log_level);
        let path = config.path.clone();
        thread::spawn(move || {
            if let Err(e) = Logger::start(rx, nivel_minimo, &path) {
                eprintln!("Error en el logger: {:?}", e);
            }
        });
        Logger { sender: tx }
    }

    /// Inicia el logger que escucha mensajes y los procesa según el nivel mínimo.
    fn start(
        rx: Receiver<LogMessage>,
        nivel_minimo: LogLevel,
        path: &String,
    ) -> Result<(), LoggerError> {
        if nivel_minimo == LogLevel::Silent {
            for _ in rx {}
            return Ok(());
        }
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|_| LoggerError::IoError)?;
        }
        // Abre el archivo en append para no pisar logs entre cliente y servidor
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|_| LoggerError::IoError)?;

        for log in rx {
            if log.level >= nivel_minimo {
                let log_entry = format!(
                    "{} {} - {}\n",
                    log.timestamp.format("%Y-%m-%d %H:%M:%S"),
                    log.level,
                    log.message
                );
                if log.level == LogLevel::Error {
                    eprint!("{}", log_entry);
                } else {
                    print!("{}", log_entry);
                }
                let _ = file.write_all(log_entry.as_bytes());
            }
        }
        Ok(())
    }

    pub fn sender(&self) -> Sender<LogMessage> {
        self.sender.clone()
    }
}
