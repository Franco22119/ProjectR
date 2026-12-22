use crate::app::ui_components::main_ui::events::Event;
use crate::app::{
    ui_components::main_ui::state::AppState, ui_components::screens::screen::UIScreen,
};
use egui::{Context, Ui};

pub struct YaLoggeeadoScreen;

/// Implementación de la pantalla cuando el usuario ya ha iniciado sesión
impl UIScreen for YaLoggeeadoScreen {
    fn render(ui: &mut Ui, app: &mut AppState, _ctx: &Context) {
        let users = app.users_list.clone();

        egui::SidePanel::left("left_panel")
            .frame(egui::Frame::default().fill(egui::Color32::from_rgb(125, 128, 128)))
            .resizable(true)
            .default_width(250.0)
            .min_width(80.0)
            .max_width(400.0)
            .show_inside(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.heading(
                        egui::RichText::new("📡 Usuarios conectados")
                            .color(egui::Color32::from_rgb(10, 10, 10)),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        if ui.button("🔄 Refrescar").clicked() {
                            app.send_event(Event::UserListUsers);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Cerrar sesión")
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(egui::Color32::from_rgb(200, 40, 40)),
                            )
                            .clicked()
                        {
                            app.send_event(Event::UserLogout);
                            app.set_logged_out();
                        }
                    });
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(15.0);
                    if users.is_empty() {
                        ui.label("No hay usuarios conectados");
                    } else {
                        let current_user = app.current_user.clone();
                        for (username, state) in users.iter() {
                            if Some(username.clone()) == current_user {
                                continue;
                            }

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(" {} ({})", username, state))
                                        .color(egui::Color32::BLACK),
                                );
                                ui.add_space(8.0);

                                let is_online = state == "online";

                                let button = egui::Button::new(
                                    egui::RichText::new("📞").color(egui::Color32::BLACK),
                                )
                                .fill(if is_online {
                                    egui::Color32::LIGHT_GRAY
                                } else {
                                    egui::Color32::from_gray(80)
                                })
                                .min_size(egui::vec2(18.0, 18.0));

                                let response = ui.add_enabled(is_online, button);

                                if is_online && response.clicked() {
                                    let target = username.clone();
                                    app.calling_to = Some(target.clone());
                                    app.send_event(Event::UserCallRequest(target));
                                }
                            });

                            ui.add_space(10.0);
                        }
                    }
                });
            });
    }
}
