use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::log::prelude::*;
use crate::server::servidor::connection_handler::handle_connection;
use crate::server::servidor::errors::ServerError;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use rustls::ServerConfig as RustlsServerConfig;

const MAX_CONCURRENT_CONNECTIONS: usize = 128;

/// Guard RAII que reserva un cupo de conexión concurrente y lo libera en `Drop`.
struct ConnectionPermit {
    active: Arc<AtomicUsize>,
}

impl ConnectionPermit {
    fn try_acquire(active: &Arc<AtomicUsize>, max: usize) -> Option<Self> {
        active
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                (current < max).then_some(current + 1)
            })
            .ok()
            .map(|_| Self {
                active: Arc::clone(active),
            })
    }
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}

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

    let active_connections = Arc::new(AtomicUsize::new(0));

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let Some(permit) =
                    ConnectionPermit::try_acquire(&active_connections, MAX_CONCURRENT_CONNECTIONS)
                else {
                    log_error(
                        &logger,
                        &format!(
                            "Límite de conexiones concurrentes ({}) alcanzado; rechazando {:?}",
                            MAX_CONCURRENT_CONNECTIONS,
                            stream.peer_addr()
                        ),
                    );
                    drop(stream);
                    continue;
                };

                log_info(
                    &logger,
                    &format!("Cliente conectado desde {:?}", stream.peer_addr()),
                );

                let user_mgr_clone = Arc::clone(&user_manager);
                let session_mgr_clone = Arc::clone(&session_manager);
                let tls_client_config = Arc::clone(&tls_config);

                let logger_clone = logger.clone();
                if let Err(e) = thread::Builder::new().spawn(move || {
                    let _permit = permit;
                    handle_client(
                        stream,
                        user_mgr_clone,
                        session_mgr_clone,
                        tls_client_config,
                        logger_clone,
                    );
                }) {
                    log_error(&logger, &format!("Error creando hilo para cliente: {:?}", e));
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_connection_permit_enforces_limit_and_releases_on_drop() {
        let active = Arc::new(AtomicUsize::new(0));
        let p1 = ConnectionPermit::try_acquire(&active, 2);
        let p2 = ConnectionPermit::try_acquire(&active, 2);
        assert!(p1.is_some());
        assert!(p2.is_some());
        assert!(ConnectionPermit::try_acquire(&active, 2).is_none());
        assert_eq!(active.load(Ordering::Acquire), 2);

        drop(p1);
        assert_eq!(active.load(Ordering::Acquire), 1);
        let p3 = ConnectionPermit::try_acquire(&active, 2);
        assert!(p3.is_some());
        assert_eq!(active.load(Ordering::Acquire), 2);

        drop(p2);
        drop(p3);
        assert_eq!(active.load(Ordering::Acquire), 0);
    }

    #[test]
    fn test_connection_permit_releases_on_panic() {
        let active = Arc::new(AtomicUsize::new(0));
        let permit = ConnectionPermit::try_acquire(&active, 1).unwrap();
        let handle = thread::spawn(move || {
            let _permit = permit;
            panic!("fallo simulado en conexión");
        });
        assert!(handle.join().is_err());
        assert_eq!(active.load(Ordering::Acquire), 0);
    }
}
