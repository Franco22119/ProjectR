use crate::app::ui_components::main_ui::events::Event;
use crate::app::ui_components::{
    managers::session_handler::sender::{SenderCommand, SessionSender, errors::SenderWorkerError},
    media_ui::media_event::MediaEvent,
};
use crate::components::rtcp::packet::RtcpPacket;
use crate::components::srtp::context::SrtpContext;
use crate::config::SessionHandlerConfig;
use crate::log::prelude::*;
use std::sync::Mutex;
use std::thread::{self, JoinHandle};
use std::{
    net::UdpSocket,
    sync::{
        Arc,
        mpsc::{Receiver, Sender},
    },
};

/// Worker encargado de enviar paquetes RTP y RTCP a través de un socket UDP.
pub struct SenderWorker {
    socket_sender: UdpSocket,
    pub session_sender: SessionSender,
    rx: Receiver<SenderCommand>,
    main_tx: Sender<Event>,
    video_tx: Option<Sender<MediaEvent>>,
    log: Sender<LogMessage>,
    shutdown: bool,
    config: Arc<SessionHandlerConfig>,
    srtp_ctx: Arc<Mutex<SrtpContext>>,
}
impl SenderWorker {
    /// Crea un nuevo SenderWorker.
    /// # Argumentos
    /// * `socket_sender` - Socket UDP para enviar los paquetes.
    /// * `session_sender` - Instancia de SessionSender para construir los paquetes RTP y RTCP.
    /// * `log` - Canal para enviar mensajes de log.
    /// * `main_tx` - Canal para enviar eventos al main event.
    /// * `rx` - Canal para recibir comandos de envío.
    /// * `config` - Configuración del SessionHandler.
    /// # Retorna
    /// * `Result<Self, SenderWorkerError>` - Nuevo SenderWorker o error si falla la configuración del socket.
    ///
    pub fn new(
        socket_sender: UdpSocket,
        session_sender: SessionSender,
        log: Sender<LogMessage>,
        main_tx: Sender<Event>,
        rx: Receiver<SenderCommand>,
        config: Arc<SessionHandlerConfig>,
        srtp_ctx: Arc<Mutex<SrtpContext>>,
    ) -> Result<Self, SenderWorkerError> {
        socket_sender
            .set_write_timeout(Some(config.session_config.write_timeout))
            .map_err(|e| {
                SenderWorkerError::ConfigSocketError(format!(
                    "Error set socket write timeout: {}",
                    e
                ))
            })?;
        Ok(Self {
            socket_sender,
            session_sender,
            rx,
            main_tx,
            video_tx: None,
            log,
            shutdown: false,
            config,
            srtp_ctx,
        })
    }

    fn send_bytes(&mut self, bytes: &[u8], is_rtcp: bool) -> Result<(), SenderWorkerError> {
        let mut buf = bytes.to_vec();

        {
            let mut ctx = self
                .srtp_ctx
                .lock()
                .map_err(|_| SenderWorkerError::SrtpLockError)?;

            let res = if is_rtcp {
                ctx.protect_rtcp(&mut buf)
            } else {
                ctx.protect(&mut buf)
            };
            res.map_err(|e| SenderWorkerError::SrtpProtectError(format!("{:?}", e)))?;
        }

        let max_retries = self.config.session_config.max_reintentos;
        let mut intentos = 0;

        while intentos < max_retries {
            match self.socket_sender.send(&buf) {
                Ok(_) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                    log_info(
                        &self.log,
                        "Socket desconectado en SenderWorker, finalizando...",
                    );
                    self.shutdown = true;
                    return Err(SenderWorkerError::SocketDisconnected);
                }
                Err(e) => {
                    intentos += 1;
                    log_error(
                        &self.log,
                        &format!(
                            "Error enviando bytes (intento {} de {}): {}.",
                            intentos, max_retries, e
                        ),
                    );
                }
            }
        }
        Err(SenderWorkerError::MaxRetriesExceeded)
    }

    /// Construye y envía los paquetes RTP.
    fn send_rtp_video_packets(&mut self, frames: Vec<Vec<u8>>) -> Result<(), SenderWorkerError> {
        let packets = self.session_sender.build_rtp_video(frames)?;
        for packet in packets {
            self.send_bytes(&packet, false)?;
        }
        Ok(())
    }

    /// Construye y envía los paquetes RTP de audio.
    fn send_rtp_audio_packets(&mut self, frames: Vec<Vec<u8>>) -> Result<(), SenderWorkerError> {
        let packets = self.session_sender.build_rtp_audio(frames)?;
        for packet in packets {
            self.send_bytes(&packet, false)?;
        }
        Ok(())
    }

    /// Envía los paquetes RTCP.
    fn send_rtcp(&mut self, mut packet: RtcpPacket) -> Result<(), SenderWorkerError> {
        let bytes = packet.to_bytes();
        self.send_bytes(&bytes, true)
    }

    /// Función bucle del sender worker, se queda escuchando los comandos entrantes y los maneja.
    /// Puede cerrarse desde el shutdown o por error en el socket.
    fn run(&mut self) {
        while !self.shutdown {
            match self
                .rx
                .recv_timeout(self.config.session_config.session_sender_rx_timeout)
            {
                Ok(command) => {
                    if let Err(e) = self.handle_command(command) {
                        log_error(
                            &self.log,
                            &format!("Error en SenderWorker al manejar comando: {}", e),
                        );
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    // No hay comando recibido en el tiempo especificado, continuar esperando
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    log_error(&self.log, "SenderWorker channel desconectado, cerrando.");
                    self.shutdown = true;
                    let _ = self.main_tx.send(Event::FailedConnect(
                        "Sender socket desconectado".to_string(),
                    ));
                }
            }
        }
    }

    /// Maneja los distintos comandos posibles
    fn handle_command(&mut self, command: SenderCommand) -> Result<(), SenderWorkerError> {
        match command {
            SenderCommand::SendFrames(frames) => {
                self.send_rtp_video_packets(frames)?;
            }
            SenderCommand::SendAudioFrames(frames) => {
                self.send_rtp_audio_packets(frames)?;
            }
            SenderCommand::SendSRVideo(report_block) => {
                let rtcp_packet = self.session_sender.build_sr_video(report_block);
                self.send_rtcp(rtcp_packet)?;
            }
            SenderCommand::SendRRVideo(report_block) => {
                let rtcp_packet = self.session_sender.build_rr_video(report_block);
                self.send_rtcp(rtcp_packet)?;
            }
            SenderCommand::SendSRAudio(report_block) => {
                let rtcp_packet = self.session_sender.build_sr_audio(report_block);
                self.send_rtcp(rtcp_packet)?;
            }
            SenderCommand::SendRRAudio(report_block) => {
                let rtcp_packet = self.session_sender.build_rr_audio(report_block);
                self.send_rtcp(rtcp_packet)?;
            }
            SenderCommand::SendSdes => {
                let rtcp_packet = self.session_sender.build_sdes();
                self.send_rtcp(rtcp_packet)?;
            }
            SenderCommand::SendApp(name, data) => {
                let rtcp_packet = self.session_sender.build_app(name, data);
                self.send_rtcp(rtcp_packet)?;
            }
            SenderCommand::SendBye(reason) => {
                log_info(&self.log, &format!("Enviando BYE: {:?}", reason));
                let rtcp_packet = self.session_sender.build_bye(reason);
                self.send_rtcp(rtcp_packet)?;
                self.shutdown = true;
            }
            SenderCommand::UpdateCname(string) => {
                self.session_sender.update_cname(string);
            }
            SenderCommand::ReceiverFeedback(report_block) => {
                log_debug(
                    &self.log,
                    "[STATS] Recibido mensaje de feedback del SessionReceiver",
                );
                self.session_sender.apply_feedback(report_block);
                let report = self.session_sender.stats_report();
                if let Some(tx) = &self.video_tx {
                    let _ = tx.send(MediaEvent::StatsReport(report));
                }
            }
            SenderCommand::Shutdown => {
                log_info(&self.log, "Shutdown recibido, cerrando SenderWorker.");
                self.shutdown = true;
            }
        }
        Ok(())
    }

    /// Inicia el hilo de envío
    /// # Argumentos
    /// * `video_tx` - Canal para enviar eventos de video.
    /// # Retorna
    /// * `JoinHandle<()>` - Manejador del hilo iniciado.
    ///
    pub fn start(mut self, video_tx: Sender<MediaEvent>) -> JoinHandle<()> {
        self.video_tx = Some(video_tx);
        thread::spawn(move || {
            self.run();
        })
    }
}
