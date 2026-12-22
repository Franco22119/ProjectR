use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::log::prelude::*;
use crate::server::servidor::connection_handler::handle_connection;
use crate::server::servidor::errors::ServerError;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use rustls::ServerConfig as RustlsServerConfig;

/// Inicia el servidor TCP y maneja las conexiones entrantes.
pub fn start_server(
    addr: &str,
    user_manager: Arc<Mutex<UserManager>>,
    session_manager: Arc<Mutex<SessionManager>>,
    tls_config: Arc<RustlsServerConfig>,
    logger: Sender<LogMessage>,
) -> Result<(), ServerError> {
    let listener =
        TcpListener::bind(addr).map_err(|e| ServerError::FailedToBind(format!("{:?}", e)))?;

    log_info(&logger, &format!("Servidor escuchando en {}", addr));

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                log_info(
                    &logger,
                    &format!("Cliente conectado desde {:?}", stream.peer_addr()),
                );

                let user_mgr_clone = Arc::clone(&user_manager);
                let session_mgr_clone = Arc::clone(&session_manager);
                let tls_client_config = Arc::clone(&tls_config);

                let logger_clone = logger.clone();
                thread::spawn(move || {
                    handle_client(
                        stream,
                        user_mgr_clone,
                        session_mgr_clone,
                        tls_client_config,
                        logger_clone,
                    );
                });
            }
            Err(e) => {
                log_error(
                    &logger,
                    &format!("Error aceptando conexión en {} por {:?}", addr, e),
                );
            }
        }
    }
    Ok(())
}

/// Maneja la conexión de un cliente.
fn handle_client(
    stream: TcpStream,
    user_manager: Arc<Mutex<UserManager>>,
    session_manager: Arc<Mutex<SessionManager>>,
    tls_config: Arc<RustlsServerConfig>,
    logger: Sender<LogMessage>,
) {
    let logger_clone = logger.clone();
    if let Err(e) = handle_connection(
        stream,
        user_manager,
        session_manager,
        tls_config,
        logger_clone,
    ) {
        log_error(&logger, &format!("Error manejando cliente: {:?}", e));
    }
}
