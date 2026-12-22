use crate::app::{
    ui_components::main_ui::call_state::CallState,
    ui_components::main_ui::events::Event,
    ui_components::main_ui::state::AppState,
    ui_components::media_ui::video_view::{video_view, video_view_small},
    ui_components::screens::screen::UIScreen,
};
use eframe::egui::{Context, Ui};

pub struct LlamadaScreen;

/// Implementación de la pantalla de llamada
impl UIScreen for LlamadaScreen {
    fn render(ui: &mut Ui, app: &mut AppState, ctx: &Context) {
        match &app.state_call {
            CallState::InCall
            | CallState::InCallSendingFile
            | CallState::WaitingResponseFile
            | CallState::InCallReceivingFile
            | CallState::RejectedFile
            | CallState::ReceiveFileComplete => {
                ui.heading(egui::RichText::new("En llamada").color(egui::Color32::BLACK));

                video_view(
                    ctx,
                    ui,
                    &app.media_state.remote_frame,
                    &mut app.media_state.remote_texture,
                    "video_remoto",
                );

                ui.separator();
                ui.label(egui::RichText::new("Tu cámara:").color(egui::Color32::BLACK));
                video_view_small(
                    ctx,
                    ui,
                    &app.media_state.local_frame,
                    &mut app.media_state.local_texture,
                    "video_local",
                );

                let text = if app.muted {
                    "🔇 Desmutear"
                } else {
                    "🔊 Mutear"
                };
                if ui.button(text).clicked() {
                    if app.muted {
                        app.send_event(Event::UnmuteAudio);
                    } else {
                        app.send_event(Event::MuteAudio);
                    }
                }

                if app.state_call.is_in_call() {
                    if ui.button("Seleccionar archivo").clicked() && !app.request_file_boolean {
                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                            let to = app.calling_to.clone();
                            if let Some(to) = to {
                                app.send_event(Event::UserDataFile(to, path));
                                app.state_call = CallState::WaitingResponseFile;
                            } else {
                                app.state_call =
                                    CallState::Error("Usuario destino desconocido".to_string());
                            }
                        }
                    } else if app.request_file_boolean && app.incoming_file_info.is_some() {
                        egui::Window::new("📁 Archivo entrante")
                            .collapsible(false)
                            .resizable(false)
                            .default_size(egui::vec2(260.0, 150.0))
                            .anchor(egui::Align2::LEFT_TOP, egui::vec2(10.0, 80.0))
                            .show(ctx, |ui| {
                                ui.label(
                                    egui::RichText::new("Solicitud de archivo entrante")
                                        .color(egui::Color32::WHITE),
                                );
                                ui.add_space(6.0);
                                if let Some((filename, size)) = &app.incoming_file_info {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} ({} bytes)",
                                            filename, size
                                        ))
                                        .color(egui::Color32::WHITE),
                                    );
                                }
                                ui.add_space(10.0);
                                if ui.button("Aceptar archivo").clicked() {
                                    let from = app.incoming_file_from.clone();
                                    if let Some(from) = from {
                                        app.send_event(Event::UserDataFileResponse(from, true));
                                        app.request_file_boolean = false;
                                    } else {
                                        app.state_call = CallState::Error(
                                            "Usuario origen desconocido".to_string(),
                                        );
                                    }
                                }
                                if ui.button("Rechazar archivo").clicked() {
                                    let from = app.incoming_file_from.clone();
                                    if let Some(from) = from {
                                        app.send_event(Event::UserDataFileResponse(from, false));
                                        app.state_call = CallState::InCall;
                                        app.request_file_boolean = false;
                                        app.incoming_file_info = None;
                                        app.incoming_file_from = None;
                                    } else {
                                        app.state_call = CallState::Error(
                                            "Usuario origen desconocido".to_string(),
                                        );
                                    }
                                }
                            });
                    }
                } else if app.state_call.is_waiting_response_file() {
                    ui.label(
                        egui::RichText::new("Esperando respuesta...").color(egui::Color32::BLACK),
                    );
                } else if app.state_call.is_sending_file() {
                    ui.label(
                        egui::RichText::new("Enviando archivo...").color(egui::Color32::BLACK),
                    );
                } else if app.state_call.is_receiving_file() {
                    ui.label(
                        egui::RichText::new("Recibiendo archivo...").color(egui::Color32::BLACK),
                    );
                } else if app.state_call.is_rejected_file() {
                    ui.label(
                        egui::RichText::new("Archivo rechazado por el receptor.")
                            .color(egui::Color32::RED),
                    );
                    if ui.button("Aceptar").clicked() {
                        app.state_call = CallState::InCall;
                        app.request_file_boolean = false;
                        app.pending_file = None;
                    }
                } else if app.state_call.is_receive_file_complete() {
                    ui.label(
                        egui::RichText::new("Archivo recibido correctamente.")
                            .color(egui::Color32::GREEN),
                    );
                    if ui.button("Aceptar").clicked() {
                        app.state_call = CallState::InCall;
                    }
                }

                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(" Salir 🔚📞")
                                .size(15.0)
                                .color(egui::Color32::WHITE),
                        )
                        .min_size(egui::vec2(100.0, 20.0)),
                    )
                    .clicked()
                {
                    app.send_event(Event::LeaveCall);
                }
            }
            CallState::Error(error) => {
                ui.label(
                    egui::RichText::new(format!("Error en la llamada: {}", error))
                        .color(egui::Color32::RED),
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("↩️Volver al inicio")
                                .size(15.0)
                                .color(egui::Color32::WHITE),
                        )
                        .min_size(egui::vec2(90.0, 20.0)),
                    )
                    .clicked()
                {
                    app.send_event(Event::LeaveCall);
                }
            }
            _ => {
                app.reset();
            }
        }
    }
}
