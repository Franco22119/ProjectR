use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::config::SessionHandlerConfig;
use crate::{
    app::ui_components::{
        main_ui::events::Event,
        managers::session_handler::receiver::{SessionReceiver, types::SessionReceiverEvent},
    },
    components::rtcp::packet::{RtcpBye, RtcpSdesItem, RtcpSourceDescription},
    log::prelude::*,
};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

/// Worker encargado de recibir datos RTP/RTCP y procesarlos.
/// Envia eventos al EventHandler principal para apagar la sesión ya sea por errores o por recepción de BYE.
/// Envia eventos al VideoPipeline para procesar los datos de video y estadísticas.
pub struct ReceiverWorker {
    session_receiver: SessionReceiver,
    main_tx: Sender<Event>,
    video_tx: Option<Sender<MediaEvent>>,
    log: Sender<LogMessage>,
    shutdown: bool,
    shutdown_rx: Receiver<()>,
    config: Arc<SessionHandlerConfig>,
}

impl ReceiverWorker {
    /// Crea un nuevo ReceiverWorker.
    /// # Argumentos
    /// * `session_receiver` - Instancia de SessionReceiver para manejar la recepción de datos.
    /// * `main_tx` - Canal para enviar eventos al EventHandler principal.
    /// * `log` - Canal para enviar mensajes de log.
    /// * `shutdown_rx` - Canal para recibir señales de apagado.
    /// * `config` - Configuración compartida del SessionHandler.
    /// # Retorna
    /// * `ReceiverWorker` - Nueva instancia de ReceiverWorker.
    ///
    pub fn new(
        session_receiver: SessionReceiver,
        main_tx: Sender<Event>,
        log: Sender<LogMessage>,
        shutdown_rx: Receiver<()>,
        config: Arc<SessionHandlerConfig>,
    ) -> Self {
        ReceiverWorker {
            session_receiver,
            main_tx,
            video_tx: None,
            log,
            shutdown: false,
            shutdown_rx,
            config,
        }
    }

    /// Inicia el ReceiverWorker en un hilo separado, pasando el canal de video a donde enviará los eventos.
    /// # Argumentos
    /// * `video_tx` - Canal para enviar eventos de video al VideoPipeline.
    /// # Retorna
    /// * `JoinHandle<()>` - Manejador del hilo donde se ejecuta el ReceiverWorker.
    ///
    pub fn start(mut self, video_tx: Sender<MediaEvent>) -> JoinHandle<()> {
        self.video_tx = Some(video_tx);
        thread::spawn(move || {
            self.run();
        })
    }

    /// Bucle principal del ReceiverWorker, que lee del socket y maneja los eventos.
    fn run(&mut self) {
        log_info(&self.log, "Iniciando ReceiverWorker");
        let mut last_report = Instant::now();
        while !self.shutdown {
            if self.shutdown_rx.try_recv().is_ok() {
                log_info(&self.log, "ReceiverWorker recibido señal de shutdown");
                break;
            }
            match self.session_receiver.read_from_socket_once() {
                Ok(event) => self.handle_session_event(event),
                Err(err) => {
                    log_error(&self.log, &format!("Error al leer del socket: {}", err));
                }
            }
            self.sender_report_periodico(&mut last_report);
        }
        log_info(&self.log, "Finalizando ReceiverWorker");
    }

    /// Maneja los diferentes eventos recibidos del SessionReceiver.
    fn handle_session_event(&mut self, event: SessionReceiverEvent) {
        match event {
            SessionReceiverEvent::RtpVideo { frames, timestamp } => {
                self.handle_rtp_video_event(frames, timestamp);
            }
            SessionReceiverEvent::RtpAudio { frames, timestamp } => {
                self.handle_rtp_audio_event(frames, timestamp);
            }
            SessionReceiverEvent::RtcpSRVideo => {
                self.handle_rtcp_sr_video();
            }
            SessionReceiverEvent::RtcpSRAudio => {
                self.handle_rtcp_sr_audio();
            }
            SessionReceiverEvent::RtcpRR(packet) => {
                self.handle_rtcp_rr(packet);
            }
            SessionReceiverEvent::RtcpSDES(packet) => {
                self.handle_rtcp_sdes(packet);
            }
            SessionReceiverEvent::RtcpBYE(packet) => {
                self.handle_rtcp_bye(packet);
            }
            SessionReceiverEvent::RtcpAPP(_) => {
                // De momento lo ignoramos, logueamos pero no hacemos nada.
                log_debug(&self.log, "Recibido paquete RTCP APP");
            }
            SessionReceiverEvent::DtlsPacket(packet) => {
                let _ = self.main_tx.send(Event::DtlsPacketReceived(packet));
            }
            SessionReceiverEvent::SocketDisconnected => {
                log_info(
                    &self.log,
                    "Socket desconectado en ReceiverWorker, finalizando...",
                );
                let _ = self.main_tx.send(Event::FailedConnect(
                    "Socket desconectado en el ReceiverWorker".to_string(),
                ));
                self.shutdown = true;
            }
            SessionReceiverEvent::None => {}
            SessionReceiverEvent::Error(err) => {
                log_error(&self.log, &format!("Error en ReceiverWorker: {}", err));
                let _ = self.main_tx.send(Event::FailedConnect(format!(
                    "Error en ReceiverWorker {}",
                    err
                )));
                self.shutdown = true;
            }
        }
    }

    /// Maneja el paquete RTP recibido, enviando los frames al VideoPipeline.
    fn handle_rtp_video_event(&mut self, frames: Vec<Vec<u8>>, timestamp: u32) {
        log_debug(
            &self.log,
            &format!(
                "Recibido paquete RTP con {} frames y timestamp {}",
                frames.len(),
                timestamp
            ),
        );
        for nalu in frames {
            if let Some(video_tx) = &self.video_tx
                && let Err(e) = video_tx.send(MediaEvent::FrameToDecode(nalu, timestamp))
            {
                log_error(
                    &self.log,
                    &format!("Error al enviar evento RTP al VideoPipeline: {}", e),
                );
            }
        }
    }

    /// Maneja el paquete RTP de audio recibido, enviando los frames al VideoPipeline.
    fn handle_rtp_audio_event(&mut self, frames: Vec<Vec<u8>>, timestamp: u32) {
        log_debug(
            &self.log,
            &format!(
                "Recibido paquete RTP de audio con {} frames y timestamp {}",
                frames.len(),
                timestamp
            ),
        );
        for frame in frames {
            if let Some(video_tx) = &self.video_tx
                && let Err(e) = video_tx.send(MediaEvent::AudioToDecode(frame, timestamp))
            {
                log_error(
                    &self.log,
                    &format!(
                        "Error al enviar evento RTP de audio al VideoPipeline: {}",
                        e
                    ),
                );
            }
        }
    }

    /// Maneja el paquete RTCP SR, enviando el reporte al VideoPipeline.
    fn handle_rtcp_sr_video(&mut self) {
        log_debug(&self.log, "Recibido paquete RTCP SR de video");
        let _ = self.main_tx.send(Event::StatsReport(
            self.session_receiver.video_receiver_stats.report(),
        ));
    }

    /// Maneja el paquete RTCP SR, enviando el reporte al VideoPipeline.
    fn handle_rtcp_sr_audio(&mut self) {
        log_debug(&self.log, "Recibido paquete RTCP SR de audio");
        let _ = self.main_tx.send(Event::StatsReport(
            self.session_receiver.audio_receiver_stats.report(),
        ));
    }

    /// Maneja el paquete RTCP RR, enviando los report blocks al VideoPipeline para actualizar las stats del sender.
    fn handle_rtcp_rr(&mut self, packet: crate::components::rtcp::packet::RtcpReceiverReport) {
        log_debug(&self.log, "Recibido paquete RTCP RR");
        for report_block in packet.report_blocks {
            if let Some(video_tx) = &self.video_tx
                && let Err(e) = video_tx.send(MediaEvent::UpdateFeedback(report_block))
            {
                log_error(
                    &self.log,
                    &format!("Error al enviar evento RTCP RR al VideoPipeline: {}", e),
                );
            }
        }
    }

    /// Maneja el paquete RTCP SDES, extrayendo el CNAME y enviándolo al VideoPipeline.
    fn handle_rtcp_sdes(&mut self, packet: RtcpSourceDescription) {
        log_debug(&self.log, "Recibido paquete RTCP SDES");
        if let Some(cname) = get_item_description_cname(packet) {
            log_info(
                &self.log,
                &format!("CNAME recibido en RTCP SDES: {}", cname),
            );
            if let Some(video_tx) = &self.video_tx
                && let Err(e) = video_tx.send(MediaEvent::UpdateCname(cname))
            {
                log_error(
                    &self.log,
                    &format!("Error al enviar evento RTCP SDES al VideoPipeline: {}", e),
                );
            }
        } else {
            log_error(&self.log, "No se encontró CNAME en RTCP SDES");
        }
    }

    /// Maneja el paquete RTCP BYE, enviando un evento de cierre y marcando el shutdown.
    fn handle_rtcp_bye(&mut self, packet: RtcpBye) {
        log_debug(&self.log, "Recibido paquete RTCP BYE");
        self.shutdown = true;
        let _ = self.main_tx.send(Event::ReceivedBye(packet.reason));
        if let Some(video_tx) = &self.video_tx
            && let Err(e) =
                video_tx.send(MediaEvent::SendBYE("Received BYE from remote".to_string()))
        {
            log_error(
                &self.log,
                &format!("Error al enviar evento RTCP BYE al VideoPipeline: {}", e),
            );
        }
    }

    /// Envia periódicamente Sender Reports y Receiver Reports basados en los report blocks de las estadísticas actuales.
    fn sender_report_periodico(&mut self, last_report: &mut Instant) {
        if last_report.elapsed() >= self.config.session_config.session_receiver_report_interval {
            log_debug(&self.log, "Enviando Sender Report periódico");

            let report_block_sr_video = self.session_receiver.video_receiver_stat_to_report_block();
            let report_block_sr_audio = self.session_receiver.audio_receiver_stat_to_report_block();

            if let Some(video_tx) = &self.video_tx {
                if let Err(video_e) = video_tx.send(MediaEvent::SendSRVideo(report_block_sr_video))
                {
                    log_error(
                        &self.log,
                        &format!(
                            "Error al enviar evento RTCP SendSR al VideoPipeline: {}",
                            video_e
                        ),
                    );
                }
                if let Err(audio_e) = video_tx.send(MediaEvent::SendSRAudio(report_block_sr_audio))
                {
                    log_error(
                        &self.log,
                        &format!(
                            "Error al enviar evento RTCP SendSR al AudioPipeline: {}",
                            audio_e
                        ),
                    );
                }
            }

            let report_block_rr_video = self.session_receiver.video_receiver_stat_to_report_block();
            let report_block_rr_audio = self.session_receiver.audio_receiver_stat_to_report_block();
            if let Some(video_tx) = &self.video_tx {
                if let Err(video_e) = video_tx.send(MediaEvent::SendRRVideo(report_block_rr_video))
                {
                    log_error(
                        &self.log,
                        &format!(
                            "Error al enviar evento RTCP SendRR al VideoPipeline: {}",
                            video_e
                        ),
                    );
                }
                if let Err(audio_e) = video_tx.send(MediaEvent::SendRRAudio(report_block_rr_audio))
                {
                    log_error(
                        &self.log,
                        &format!(
                            "Error al enviar evento RTCP SendRR al AudioPipeline: {}",
                            audio_e
                        ),
                    );
                }
            }
            *last_report = Instant::now();
        }
    }
}

fn get_item_description_cname(sdes: RtcpSourceDescription) -> Option<String> {
    for chunk in sdes.chunks {
        for item in chunk.items {
            if let RtcpSdesItem::Cname(cname) = item {
                return Some(cname);
            }
        }
    }
    None
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_sdes_cname_found() {
        use crate::components::rtcp::packet::{RtcpSdesItem, RtcpSourceDescription};

        let sdes = RtcpSourceDescription {
            chunks: vec![crate::components::rtcp::packet::RtcpSdesChunk {
                ssrc: 12345,
                items: vec![
                    RtcpSdesItem::Cname("test_cname".to_string()),
                    RtcpSdesItem::Name("test_name".to_string()),
                ],
            }],
        };
        let cname = get_item_description_cname(sdes);
        assert_eq!(cname, Some("test_cname".to_string()));
    }
}
