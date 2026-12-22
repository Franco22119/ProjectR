use crate::app::{
    ui_components::main_ui::{events::Event, state::AppState},
    ui_components::screens::screen::Screen,
    ui_components::screens::screen::UIScreen,
};
use egui::TextEdit;
use egui::{Context, Ui};
pub struct IniciarSesionScreen;

/// Implementación de la pantalla de iniciar sesión
impl UIScreen for IniciarSesionScreen {
    fn render(ui: &mut Ui, app: &mut AppState, _ctx: &Context) {
        let style = ui.style_mut();
        style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(97, 0, 255);
        style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(120, 20, 255);
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(80, 0, 200);

        ui.add_space(50.0);
        ui.label(
            egui::RichText::new("Iniciar sesión")
                .size(20.0)
                .strong()
                .color(egui::Color32::BLACK),
        );
        ui.add_space(15.0);

        ui.label(
            egui::RichText::new("👤 User")
                .size(15.0)
                .color(egui::Color32::BLACK),
        );
        ui.add_space(5.0);
        ui.add(TextEdit::singleline(&mut app.username));

        ui.add_space(10.0);

        ui.label(
            egui::RichText::new("🔐 Password")
                .size(15.0)
                .color(egui::Color32::BLACK),
        );
        ui.add_space(5.0);
        ui.add(TextEdit::singleline(&mut app.password).password(true));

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
            app.clear_error();
            let username = app.username.clone();
            let password = app.password.clone();
            app.send_event(Event::UserLogin(username, password));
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
            app.screen = Screen::Inicio;
        }

        if let Some(err) = &app.error_message {
            ui.add_space(10.0);
            ui.colored_label(egui::Color32::RED, err);
        }
    }
}
