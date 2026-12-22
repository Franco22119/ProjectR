use crate::app::ui_components::main_ui::{call_state::CallState, state::AppState};
use crate::app::ui_components::screens::screen::UIScreen;
use eframe::egui::{Context, Spinner, Ui};
use egui::RichText;

pub struct LlamandoScreen;

/// Implementación de la pantalla de espera mientrase se establece la llamada
impl UIScreen for LlamandoScreen {
    fn render(ui: &mut Ui, app: &mut AppState, _ctx: &Context) {
        ui.add_space(20.0);
        ui.label(
            egui::RichText::new("Llamando ...")
                .size(30.0)
                .color(egui::Color32::BLACK),
        );
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.add(Spinner::new().size(32.0));
        });
        ui.add_space(20.0);
        match &app.state_call {
            CallState::Connect => {
                ui.label(
                    egui::RichText::new("Llamando ...")
                        .size(30.0)
                        .color(egui::Color32::BLACK),
                );
            }
            CallState::Error(msg) => {
                ui.label(RichText::new(msg).color(egui::Color32::RED));
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Cancelar llamada")
                                .size(15.0)
                                .color(egui::Color32::WHITE),
                        )
                        .min_size(egui::vec2(90.0, 20.0)),
                    )
                    .clicked()
                {
                    app.leave_call();
                }
            }
            _ => {}
        }
    }
}
