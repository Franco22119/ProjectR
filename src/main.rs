use projectr::app::ui::app::App;
use projectr::config::Config;
use eframe::{self, NativeOptions};
use egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Uso: {} /path/config.conf", args[0]);
        return Ok(());
    }
    let config_path = &args[1];
    let config = match Config::from_file(config_path) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Error al cargar el archivo de configuración: {}", e);
            return Ok(());
        }
    };

    // Configurar opciones nativas para permitir repaints continuos
    let options = NativeOptions {
        viewport: ViewportBuilder::default().with_active(true),
        ..Default::default()
    };
    eframe::run_native(
        "ProjectR",
        options,
        Box::new(|_cc| Ok(Box::new(App::new(config)))),
    )
}
