use crate::app::ui::app::App;
use crate::app::ui_components::main_ui::call_state::CallState;
use crate::app::ui_components::main_ui::errors::EventError;
use crate::app::ui_components::main_ui::events::Event;
use crate::app::ui_components::main_ui::events::EventHandler;
use crate::app::ui_components::managers::connecting::connecting_manager::ConnectingManager;
use crate::app::ui_components::managers::media::audio::audio_manager::AudioManager;
use crate::app::ui_components::managers::media::audio::decoder::AudioDecoderBuffer;
use crate::app::ui_components::managers::media::audio::encoder::AudioEncoderBuffer;
use crate::app::ui_components::managers::media::audio::reproductor::AudioPlayer;
use crate::app::ui_components::managers::media::video::VideoManager;
use crate::app::ui_components::managers::media::video::decoder::DecoderBuffer;
use crate::app::ui_components::managers::media::video::encoder::EncoderBuffer;
use crate::app::ui_components::managers::session_handler::SessionHandler;
use crate::app::ui_components::managers::session_handler::sender::SenderCommand;
use crate::app::ui_components::media_ui::media_event::MediaPipeline;
use crate::app::ui_components::media_ui::media_state::{AudioBuffer, FrameBuffer};
use crate::app::ui_components::screens::screen::*;
use crate::components::protocol::message::Message;
use crate::components::security::dtls::DtlsConn;
use crate::components::srtp::context::SrtpContext;
use crate::log::prelude::*;
use std::net::UdpSocket;
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

impl EventHandler for App {
    /// Maneja el evento de inicio de host para una llamada.
    fn on_start_host(&mut self) -> Result<(), EventError> {
        // Inicializa el ConnectingManager como host
        self.connecting_manager = Some(ConnectingManager::new(
            true,
            &self.config.ice,
            &self.config.sdp,
            &self.config.client,
            self.logger.sender(),
        )?);
        if let Some(manager) = self.connecting_manager.as_mut() {
            match manager.generar_offer() {
                Ok(offer) => {
                    log_info(
                        &self.logger.sender(),
                        &format!("✓ Host: SDP offer generado ({} bytes)", offer.len()),
                    );
                    self.state.local_offer = offer;
                }
                Err(e) => {
                    log_error(
                        &self.logger.sender(),
                        &format!("✗ Host: Error generando SDP offer: {}", e),
                    );
                    return Err(e.into());
                }
            }
        }
        self.state.connecting(true);
        Ok(())
    }

    /// Maneja el evento de inicio de join para una llamada.
    fn on_start_join(&mut self) -> Result<(), EventError> {
        self.connecting_manager = Some(ConnectingManager::new(
            false,
            &self.config.ice,
            &self.config.sdp,
            &self.config.client,
            self.logger.sender(),
        )?);
        self.state.connecting(false);
        Ok(())
    }

    /// Maneja el evento de envío de oferta SDP.
    fn on_submit_offer(&mut self, offer: String) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            "✓ Receptor: on_submit_offer generando answer...",
        );
        let offer_clone = offer.clone();
        if let Some(manager) = self.connecting_manager.as_mut() {
            match manager.generar_answer(offer_clone) {
                Ok(answer) => {
                    self.state.remote_offer = offer.clone();
                    self.state.host_answer = answer;
                }
                Err(e) => {
                    log_error(
                        &self.logger.sender(),
                        &format!("✗ Receptor: Error generando answer: {}", e),
                    );
                    return Err(e.into());
                }
            }
            manager.remote_from_offer(&offer)?;
        }
        self.state.state_call = CallState::AnswerReady;
        Ok(())
    }

    /// Maneja el evento de envío de respuesta SDP.
    fn on_submit_answer(&mut self, answer: String) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            "✓ Host: on_submit_answer procesando respuesta...",
        );
        let manager = self
            .connecting_manager
            .as_mut()
            .ok_or(EventError::ConnectingManagerEmpty)?;
        manager.remote_from_offer(&answer)?;
        self.state.state_call = CallState::Connect;
        self.state.screen = Screen::EsperandoConexion;
        Ok(())
    }

    /// Maneja el evento de inicio de ICE para establecer la conexión.
    fn on_start_ice(&mut self) -> Result<(), EventError> {
        log_info(&self.logger.sender(), "→ ICE: Iniciando conexión...");

        let mut manager = self
            .connecting_manager
            .take()
            .ok_or(EventError::ConnectingManagerEmpty)?;

        let tx_event = self.bus.sender();
        let logger = self.logger.sender();

        thread::spawn(move || match manager.start_connection() {
            Ok((socket, srtp_send, srtp_recv, conn)) => {
                log_info(&logger, "✓ ICE: Conexión establecida!");
                let _ = tx_event.send(Event::Connected(socket, srtp_send, srtp_recv, conn));
            }
            Err(e) => {
                log_error(&logger, &format!("✗ ICE: Fallo al conectar: {}", e));
                let _ = tx_event.send(Event::LogError(format!("Fallo al conectar: {}", e)));
                let _ = tx_event.send(Event::FailedConnect(format!("Fallo al conectar: {}", e)));
            }
        });

        self.state.state_call = CallState::WaitingConnect;
        Ok(())
    }

    /// Maneja el evento de espera de conexión.
    fn on_waiting_connect(&mut self) -> Result<(), EventError> {
        Ok(())
    }

    /// Maneja el evento de conexión establecida.
    fn on_connected(
        &mut self,
        socket: UdpSocket,
        srtp_send: SrtpContext,
        srtp_recv: SrtpContext,
        dtls: DtlsConn,
    ) -> Result<(), EventError> {
        let srtp_send_ctx = Arc::new(Mutex::new(srtp_send));
        let srtp_recv_ctx = Arc::new(Mutex::new(srtp_recv));
        // Setup SessionHandler
        let mut session = SessionHandler::new(
            &self.config.session,
            self.bus.sender(),
            self.logger.sender(),
            self.config.usuario.cname.clone(),
            Arc::new(Mutex::new(dtls)),
        );
        session.create_session(socket, srtp_send_ctx, srtp_recv_ctx)?;
        let mut media_pipeline = MediaPipeline::new();
        session.connect_and_run(media_pipeline.sender())?;

        // Setup AudioPlayer primero para enrutar audio decodificado directo sin pasar por UI
        let (tx_audio, rx_audio) = std::sync::mpsc::channel();
        self.state.tx_audio = Some(tx_audio.clone());
        let player = AudioPlayer::new(
            rx_audio,
            self.config.audio.sample_rate,
            self.config.audio.channels as u16,
            self.logger.sender(),
        )?;
        self.state.reproductor = Some(player);

        // Setup Pipeline
        let (encoder_b, notify_rx_encoder) = EncoderBuffer::new(&self.config.encoder);
        let (decoder_b, notify_rx_decoder) = DecoderBuffer::new(&self.config.decoder);
        let (audio_encoder_b, notify_rx_audio_encoder) =
            AudioEncoderBuffer::new(self.config.audio.encoder_max_buffer_size as usize);
        let (audio_decoder_b, notify_rx_audio_decoder) =
            AudioDecoderBuffer::new(self.config.audio.decoder_max_buffer_size as usize);
        media_pipeline.start_and_connect(
            encoder_b.clone(),
            decoder_b.clone(),
            audio_encoder_b.clone(),
            audio_decoder_b.clone(),
            self.bus.sender(),
            session.sender()?,
            Some(tx_audio),
        )?;
        self.session_manager = Some(session);

        // Setup VideoManager
        let mut video_manager = VideoManager::new(
            &self.config.encoder,
            &self.config.decoder,
            self.logger.sender(),
            media_pipeline.sender(),
            encoder_b.clone(),
            decoder_b.clone(),
        );
        video_manager.start_video(notify_rx_decoder, notify_rx_encoder)?;
        self.video_manager = Some(video_manager);

        // Setup AudioManager
        let mut audio_manager = AudioManager::new(
            audio_encoder_b.clone(),
            audio_decoder_b.clone(),
            media_pipeline.sender(),
            self.logger.sender(),
        );
        audio_manager.start_audio(
            notify_rx_audio_encoder,
            notify_rx_audio_decoder,
            &self.config.audio,
        )?;
        self.audio_manager = Some(audio_manager);

        self.media_pipeline = Some(media_pipeline);

        self.state.enter_call();
        Ok(())
    }

    fn on_mute_audio(&mut self) -> Result<(), EventError> {
        if let Some(audio_manager) = self.audio_manager.as_mut() {
            audio_manager.mute();
            self.state.muted = true;
        }
        Ok(())
    }

    fn on_unmute_audio(&mut self) -> Result<(), EventError> {
        if let Some(audio_manager) = self.audio_manager.as_mut() {
            audio_manager.un_mute();
            self.state.muted = false;
        }
        Ok(())
    }

    /// Maneja el evento de fallo en la conexión.
    fn on_failed_connect(&mut self, error: String) -> Result<(), EventError> {
        self.state.state_call = CallState::Error(error);
        self.shutdown_call_components();
        Ok(())
    }

    /// Maneja el evento de salida de una llamada.
    fn on_leave_call(&mut self) -> Result<(), EventError> {
        if let Some(session) = self.session_manager.as_mut() {
            session.send_command(SenderCommand::SendBye(Some("leave call".to_string())))?;
        }

        if let Some(server) = self.server_manager.as_ref()
            && let Some(target) = self.state.calling_to.as_ref()
        {
            let msg = Message::call_end(target);
            server.send(msg);
        }

        self.shutdown_call_components();
        self.state.leave_call();
        Ok(())
    }

    /// Maneja el evento de recepción de un frame local.
    fn on_local_frame(&mut self, frame: FrameBuffer) -> Result<(), EventError> {
        self.state.update_local_frame(frame);
        Ok(())
    }

    /// Maneja el evento de recepción de un frame remoto.
    fn on_remote_frame(&mut self, frame: FrameBuffer, timestamp: u32) -> Result<(), EventError> {
        self.state.update_remote_frame(frame, timestamp);
        Ok(())
    }

    // Recibe apagado del receiver
    fn on_received_bye(&mut self, reason: Option<String>) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref()
            && let Some(target) = self.state.calling_to.as_ref()
        {
            let msg = Message::call_end(target);
            server.send(msg);
        }

        self.shutdown_call_components();
        self.state.leave_call();
        log_info(
            &self.logger.sender(),
            &format!("Received BYE con motivo {:?}", reason),
        );
        Ok(())
    }

    /// Maneja el evento de registro exitoso.
    fn on_log_error(&mut self, error: String) -> Result<(), EventError> {
        log_error(&self.logger.sender(), &error);
        Ok(())
    }

    fn on_audio_frame(&mut self, frame: AudioBuffer, _ts: u32) -> Result<(), EventError> {
        self.state.tx_audio.as_ref().map(|tx| tx.send(frame.data));
        Ok(())
    }

    fn on_begin_send_file(&mut self, path: PathBuf) -> Result<(), EventError> {
        if let Some(session) = self.session_manager.as_mut() {
            session.begin_send_file(path)?;
        }
        Ok(())
    }

    fn on_begin_receive_file(&mut self) -> Result<(), EventError> {
        if let Some(session) = self.session_manager.as_mut() {
            let dir = PathBuf::from(&self.config.usuario.dir_received_file);
            let (filename, size) = self
                .state
                .incoming_file_info
                .take()
                .ok_or(EventError::FileError("No hay file pendiente".to_string()))?;

            let clean_file = Path::new(&filename)
                .file_name()
                .ok_or(EventError::FileError(
                    "Nombre de archivo inválido".to_string(),
                ))?;

            let fullpath = dir.join(clean_file);
            log_info(
                &self.logger.sender(),
                &format!(
                    "✓ Preparándose para recibir archivo '{}' de tamaño {} bytes en el directorio {:?}",
                    clean_file.to_string_lossy(),
                    size,
                    dir
                ),
            );
            self.state.state_call = CallState::InCallReceivingFile;
            session.begin_receive_file(fullpath, size)?;
        }
        Ok(())
    }

    fn on_receive_file_complete(&mut self) -> Result<(), EventError> {
        log_info(&self.logger.sender(), "✓ Recepción de archivo completada");
        if let Some(session) = self.session_manager.as_mut() {
            session.shutdown_file_transfer();
        }
        // Restaurar estado de la UI para permitir recibir otro archivo
        self.state.state_call = CallState::ReceiveFileComplete;
        self.state.request_file_boolean = false;
        self.state.pending_file = None;
        self.state.incoming_file_info = None;
        self.state.incoming_file_from = None;
        Ok(())
    }

    fn on_send_file_complete(&mut self) -> Result<(), EventError> {
        log_info(&self.logger.sender(), "✓ Envío de archivo completado");
        if let Some(session) = self.session_manager.as_mut() {
            session.shutdown_file_transfer();
        }

        // Restaurar estado de la UI para permitir enviar otro archivo
        self.state.state_call = CallState::InCall;
        self.state.request_file_boolean = false;
        self.state.incoming_file_info = None;
        self.state.incoming_file_from = None;
        self.state.pending_file = None;
        Ok(())
    }

    fn on_dtls_packet_received(&mut self, packet: Vec<u8>) -> Result<(), EventError> {
        if let Some(session) = self.session_manager.as_mut() {
            session.dtls_process_packet(packet)?;
        }
        Ok(())
    }

    fn on_stats_report(&mut self, report: String) -> Result<(), EventError> {
        log_debug(&self.logger.sender(), &format!("Stats Report: {}", report));
        Ok(())
    }
}
