use crate::app::{
    ui_components::main_ui::{events::Event, state::AppState},
    ui_components::screens::screen::UIScreen,
};
use egui::{Context, Ui};

pub struct InicioScreen;

/// Implementación de la pantalla de inicio
impl UIScreen for InicioScreen {
    fn render(ui: &mut Ui, app: &mut AppState, _ctx: &Context) {
        ui.add_space(50.0);
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new("Iniciar Sesión")
                        .size(20.0)
                        .color(egui::Color32::WHITE),
                )
                .min_size(egui::vec2(170.0, 35.0)),
            )
            .clicked()
        {
            app.send_event(Event::IniciarSesion);
        }
        ui.add_space(20.0);
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new("Registrar Usuario")
                        .size(20.0)
                        .color(egui::Color32::WHITE),
                )
                .min_size(egui::vec2(120.0, 35.0)),
            )
            .clicked()
        {
            app.send_event(Event::Registrar);
        }
    }
}
