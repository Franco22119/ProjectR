use crate::app::ui_components::main_ui::{call_state::CallState, events::Event, state::AppState};
use crate::app::ui_components::screens::screen::UIScreen;
use eframe::egui::{Context, Spinner, Ui};
use egui::RichText;

pub struct EsperandoConexionScreen;

/// Implementación de la pantalla de espera mientras se establece la conexión
impl UIScreen for EsperandoConexionScreen {
    fn render(ui: &mut Ui, app: &mut AppState, _ctx: &Context) {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.add(Spinner::new().size(32.0));
        });

        match &app.state_call {
            CallState::WaitingConnect => {
                ui.label(
                    egui::RichText::new("Esperando conexión...")
                        .strong()
                        .color(egui::Color32::BLACK),
                );
            }
            CallState::Connect => {
                ui.label(
                    egui::RichText::new("Iniciando conexión P2P...")
                        .strong()
                        .color(egui::Color32::BLACK),
                );
            }
            CallState::Error(msg) => {
                ui.label(RichText::new(msg).color(egui::Color32::RED));
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Volver")
                                .size(20.0)
                                .color(egui::Color32::WHITE),
                        )
                        .min_size(egui::vec2(100.0, 30.0)),
                    )
                    .clicked()
                {
                    app.send_event(Event::LeaveCall);
                }
            }
            _ => {
                ui.label(
                    egui::RichText::new("Negociando sesión...")
                        .strong()
                        .color(egui::Color32::BLACK),
                );
            }
        }
    }
}
