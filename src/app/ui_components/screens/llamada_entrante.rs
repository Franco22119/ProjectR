use crate::app::ui_components::main_ui::events::Event;
use crate::app::ui_components::main_ui::state::AppState;
use crate::app::ui_components::screens::screen::*;
use egui::{Align, Color32, Context, Layout, RichText, Ui};

pub struct LlamadaEntranteScreen;

/// Implementación de la pantalla de llamada entrante
impl UIScreen for LlamadaEntranteScreen {
    fn render(ui: &mut Ui, state: &mut AppState, _ctx: &Context) {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);

            ui.heading(
                RichText::new("📞 Llamada Entrante")
                    .size(30.0)
                    .color(Color32::from_rgb(50, 50, 50)),
            );

            ui.add_space(30.0);

            if let Some(caller) = state.incoming_call_from.clone() {
                ui.label(
                    RichText::new(format!("{} te está llamando", caller))
                        .size(24.0)
                        .color(Color32::from_rgb(70, 70, 70)),
                );

                ui.add_space(50.0);

                ui.horizontal(|ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space(ui.available_width() / 2.0 - 180.0);

                        ui.add_space(40.0);
                        let accept_button = ui.add(
                            egui::Button::new(
                                RichText::new("Aceptar📞").size(20.0).color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(0, 200, 0))
                            .min_size(egui::vec2(150.0, 30.0)),
                        );

                        accept_button.clone().highlight();

                        if accept_button.clicked() {
                            state.calling_to = Some(caller.clone());
                            state.send_event(Event::UserCallResponse(caller.clone(), true));
                        }

                        ui.add_space(40.0);

                        let reject_button = ui.add(
                            egui::Button::new(
                                RichText::new("Rechazar🔚📞")
                                    .size(20.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(200, 0, 0))
                            .min_size(egui::vec2(150.0, 30.0)),
                        );

                        if reject_button.clicked() {
                            state.send_event(Event::UserCallResponse(caller.clone(), false));
                            state.clear_incoming_call();
                            state.screen = Screen::YaLoggeeado;
                        }
                    });
                });
            } else {
                ui.label("Error: No hay información del llamador");
            }

            ui.add_space(20.0);

            if let Some(error) = &state.error_message {
                ui.colored_label(
                    Color32::from_rgb(200, 50, 50),
                    RichText::new(error).size(16.0),
                );
            }
        });
    }
}
