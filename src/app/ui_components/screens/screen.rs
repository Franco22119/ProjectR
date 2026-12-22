use crate::app::ui_components::main_ui::state::AppState;
use egui::{Context, Ui};

/// Definición de las diferentes pantallas de la aplicación
#[derive(Debug, Clone)]
pub enum Screen {
    Inicio,
    EsperandoConexion,
    Llamada,
    LlamadaEntrante,
    Registrar,
    IniciarSesion,
    YaLoggeeado,
    Llamando,
}

pub trait UIScreen {
    fn render(ui: &mut Ui, state: &mut AppState, ctx: &Context);
}
