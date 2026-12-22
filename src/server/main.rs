use projectr::config::*;
use projectr::server::servidor::runner::run_server;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Uso: {} /path/config.conf", args[0]);
        return;
    }
    let config_path = &args[1];
    let config = match Config::from_file(config_path) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Error al cargar el archivo de configuración: {}", e);
            return;
        }
    };

    run_server(config);
}
