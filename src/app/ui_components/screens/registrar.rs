use crate::app::{
    ui_components::main_ui::{events::Event, state::AppState},
    ui_components::screens::screen::UIScreen,
};
use egui::TextEdit;
use egui::{Context, Ui};
pub struct RegistrarScreen;

/// Implementación de la pantalla de registrar usuario
impl UIScreen for RegistrarScreen {
    fn render(ui: &mut Ui, app: &mut AppState, _ctx: &Context) {
        ui.add_space(50.0);
        ui.label(
            egui::RichText::new("Registrar User")
                .size(20.0)
                .strong()
                .color(egui::Color32::BLACK),
        );
        ui.add_space(15.0);

        ui.label(egui::RichText::new("👤 User").color(egui::Color32::BLACK));
        ui.add_space(5.0);
        ui.add(TextEdit::singleline(&mut app.username));

        ui.add_space(10.0);

        ui.label(egui::RichText::new("🔐 Password").color(egui::Color32::BLACK));
        ui.add_space(5.0);
        ui.add(TextEdit::singleline(&mut app.password).password(true));

        if let Some(error) = &app.error_message {
            ui.label(egui::RichText::new(error).color(egui::Color32::RED));
            ui.add_space(10.0);
        }

        if !app.username.is_empty() && !app.password.is_empty() {
            ui.label("Ya estas listo para ser  registrado");
        }

        ui.add_space(15.0);
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new("Continuar ➡️")
                        .size(15.0)
                        .color(egui::Color32::WHITE),
                )
                .min_size(egui::vec2(150.0, 30.0)),
            )
            .clicked()
        {
            if !app.username.is_empty() && !app.password.is_empty() {
                app.send_event(Event::UserRegister(
                    app.username.clone(),
                    app.password.clone(),
                ));
            } else {
                ui.label("Por favor ingresa usuario y contraseña".to_string());
            }
        }

        ui.add_space(10.0);
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new("↩️ Volver")
                        .size(10.0)
                        .color(egui::Color32::WHITE),
                )
                .min_size(egui::vec2(120.0, 20.0)),
            )
            .clicked()
        {
            app.clear_error();
            app.username.clear();
            app.password.clear();
            app.screen = crate::app::ui_components::screens::screen::Screen::Inicio;
        }
    }
}
