use crate::app::ui_components::main_ui::{events::Event, events::EventBus, state::AppState};
use crate::app::ui_components::managers::connecting::connecting_manager::ConnectingManager;
use crate::app::ui_components::managers::media::audio::audio_manager::AudioManager;
use crate::app::ui_components::managers::media::video::VideoManager;
use crate::app::ui_components::managers::server::server_manager::ServerManager;
use crate::app::ui_components::managers::session_handler::handler::SessionHandler;
use crate::app::ui_components::media_ui::media_event::MediaPipeline;
use crate::components::protocol::message::Message;
use crate::config::Config;
use crate::log::logger::Logger;
use crate::log::prelude::*;
use eframe::egui::{CentralPanel, Context, Frame, Margin, ScrollArea};
use std::time::Instant;

/// Estructura principal de la aplicación
/// Contiene el estado de la aplicación, el bus de eventos y los managers principales.
pub struct App {
    pub state: AppState,
    pub bus: EventBus,
    pub connecting_manager: Option<ConnectingManager>,
    pub session_manager: Option<SessionHandler>,
    pub video_manager: Option<VideoManager>,
    pub audio_manager: Option<AudioManager>,
    pub media_pipeline: Option<MediaPipeline>,
    pub server_manager: Option<ServerManager>,
    pub config: Config,
    pub logger: Logger,
}

impl App {
    /// Crea una nueva instancia de la aplicación con la configuración proporcionada.
    pub fn new(config: Config) -> Self {
        let bus = EventBus::new();
        let logger = Logger::new(&config.log);
        let server = ServerManager::connect(&config.client, logger.sender());
        let mut state = AppState::new(bus.sender(), &config.client);
        let sv = match server {
            Ok(sm) => Some(sm),
            Err(e) => {
                eprintln!("Error conectando al servidor: {:?}", e);
                state.error_message = Some(format!("No se pudo conectar al servidor: {}", e));
                None
            }
        };

        Self {
            state,
            bus,
            logger,
            connecting_manager: None,
            session_manager: None,
            video_manager: None,
            audio_manager: None,
            media_pipeline: None,
            server_manager: sv,
            config,
        }
    }

    /// Apaga todos los componentes de la aplicación de manera ordenada.
    pub fn shutdown_call_components(&mut self) {
        let log = self.logger.sender();
        log_info(&log, "Apagando todos los componentes de la aplicación");
        if let Some(mut session) = self.session_manager.take() {
            session.shutdown();
            log_info(&log, "Session manager detenido");
        }
        if let Some(mut audio) = self.audio_manager.take() {
            audio.shutdown();
            log_info(&log, "Audio manager detenido");
        }
        if let Some(mut video) = self.video_manager.take() {
            video.shutdown_video();
            log_info(&log, "Video manager detenido");
        }
        if let Some(pipeline) = self.media_pipeline.take() {
            let _ = pipeline.shutdown();
            log_info(&log, "Video pipeline detenido");
        }
        self.state.reproductor = None;
        self.state.tx_audio = None;
    }

    /// Refresca la lista de usuarios si ha pasado el intervalo definido.
    fn refresh_user_list(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.state.last_user_list_update)
            >= self.state.user_list_update_interval
            && (self.state.logged_in)
        {
            self.state.last_user_list_update = now;
            // Enviar evento para solicitar actualización de la lista de usuarios
            self.state.send_event(Event::UserListUsers);
        }
    }
}

impl eframe::App for App {
    /// Método principal de actualización de la aplicación.
    /// Procesa eventos, actualiza el estado y renderiza la UI.
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.refresh_user_list();
        while let Ok(ev) = self.bus.rx.try_recv() {
            if let Err(e) = ev.dispatch(self) {
                log_error(&self.logger.sender(), &format!("{}", e));
            }
        }

        if let Some(server) = self.server_manager.as_ref() {
            while let Some(msg) = server.try_recv_message() {
                if let Some(event) = ServerManager::message_to_event(msg) {
                    let _ = self.bus.sender().send(event);
                }
            }
        }

        CentralPanel::default()
            .frame(Frame::NONE.inner_margin(Margin::symmetric(40, 60)))
            .frame(Frame::default().fill(egui::Color32::from_rgb(187, 196, 189)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(30.0);
                            ui.heading(
                                egui::RichText::new("ProjectR")
                                    .size(32.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(10, 10, 10)),
                            );

                            ui.heading(
                                egui::RichText::new("ProjectR")
                                    .size(32.0)
                                    .strong()
                                    .color(egui::Color32::from_rgba_unmultiplied(10, 10, 10, 50)),
                            );
                            self.state.render_current_screen(ui, ctx);
                            ui.add_space(30.0);
                        });
                    });
            });
        //Solicita repintar la UI después de 16 ms (~60 FPS) para no saturar la CPU.
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

impl Drop for App {
    /// Método llamado al cerrar la aplicación.
    fn drop(&mut self) {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::logout();
            server.send(msg);
        }

        self.shutdown_call_components();
    }
}
