use crate::config::Config;
use crate::log::logger::Logger;
use crate::server::servidor::tcp_listener::start_server;
use crate::server::servidor::tls::build_tls_config_server;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Inicia el servidor con la configuración proporcionada.
pub fn run_server(config: Config) {
    let logger = Logger::new(&config.log);

    let path = &config.server.user_db_path;

    let addr = format!("{}:{}", &config.server.ip, &config.server.port);
    let user_manager = Arc::new(Mutex::new(UserManager::new(path)));

    let session_manager = Arc::new(Mutex::new(SessionManager::new()));

    let tls_config = match build_tls_config_server(&config.server) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Error al construir la configuración TLS: {:?}", e);
            return;
        }
    };

    match start_server(
        &addr,
        user_manager,
        session_manager,
        tls_config,
        logger.sender(),
    ) {
        Ok(_) => println!("Servidor finalizado correctamente."),
        Err(e) => eprintln!("Error en el servidor: {:?}", e),
    }
}
