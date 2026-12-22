use crate::components::srtp::context::SrtpContext;
use crate::{
    app::ui_components::managers::session_handler::receiver::{
        errors::SessionReceiverError, rtcp_receiver::RtcpReceiver, rtp_receiver::RtpReceiver,
        stats_receiver::ReceiverStats, types::SessionReceiverEvent,
    },
    components::rtcp::packet::{RtcpPacket, RtcpReportBlock},
    components::rtp::packet::RtpPacket,
    config::SessionHandlerConfig,
    log::prelude::*,
};
use std::sync::Mutex;
use std::time::Duration;
use std::{net::UdpSocket, sync::Arc, time::Instant};

/// Receptor de sesión que maneja la recepción de paquetes RTP y RTCP.
/// Utiliza RtpReceiver y RtcpReceiver para procesar los paquetes recibidos.
/// Mantiene estadísticas de recepción mediante ReceiverStats.
/// Maneja un socket UDP para la recepción de datos.
pub struct SessionReceiver {
    receiver_socket: UdpSocket,
    rtp_receiver: RtpReceiver,
    rtcp_receiver: RtcpReceiver,
    pub video_receiver_stats: ReceiverStats,
    pub audio_receiver_stats: ReceiverStats,
    srtp_ctx: Arc<Mutex<SrtpContext>>,
    started_at: Instant,
    iniciated_period: Duration,
}

impl SessionReceiver {
    /// Crea un nuevo SessionReceiver con el socket UDP proporcionado y la configuración dada.
    /// # Argumentos
    /// * `receiver_socket` - Un UdpSocket ya conectado y listo para recibir datos.
    /// * `config` - Configuración de la sesión que incluye parámetros para RTP y RTCP.
    /// * `log` - Canal para enviar mensajes de log.
    /// # Retorno
    /// * `Result<SessionReceiver, SessionReceiverError>` - Devuelve una instancia de SessionReceiver si la creación fue exitosa, o un error en caso contrario.
    ///
    pub fn new(
        receiver_socket: UdpSocket,
        config: Arc<SessionHandlerConfig>,
        log: Sender<LogMessage>,
        srtp_ctx: Arc<Mutex<SrtpContext>>,
    ) -> Result<Self, SessionReceiverError> {
        log_info(
            &log,
            &format!("Socket receiver creado en {:?}", receiver_socket.local_addr()),
        );
        // Socket bloqueante con lectura timeout
        receiver_socket.set_nonblocking(false).map_err(|e| {
            SessionReceiverError::SocketError(format!("Fallo al fijar socket non-blocking: {}", e))
        })?;
        receiver_socket
            .set_read_timeout(Some(config.session_config.session_receiver_socket_timeout))
            .map_err(|e| {
                SessionReceiverError::SocketError(format!("Fallo al fijar socket timeout: {}", e))
            })?;

        let rtp_receiver = RtpReceiver::new(log.clone(), &config.rtp_config)?;
        let rtcp_receiver = RtcpReceiver::new(log.clone());
        let stats_receiver = ReceiverStats::new(&config.rtcp_config);

        Ok(SessionReceiver {
            receiver_socket,
            rtp_receiver,
            rtcp_receiver,
            video_receiver_stats: stats_receiver.clone(),
            audio_receiver_stats: stats_receiver,
            srtp_ctx,
            started_at: Instant::now(),
            iniciated_period: Duration::from_secs(5),
        })
    }

    /// Lee datos del socket una vez, procesando ya sea un paquete RTP, RTCP o DTLS.
    /// Devuelve un evento correspondiente al paquete procesado o un error si ocurre algún problema.
    pub fn read_from_socket_once(&mut self) -> Result<SessionReceiverEvent, SessionReceiverError> {
        let mut buffer = vec![0u8; 1500];
        let size = match self.receiver_socket.recv(&mut buffer) {
            Ok(size) => size,
            Err(e) => {
                match e.kind() {
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
                        return Ok(SessionReceiverEvent::None);
                    }
                    std::io::ErrorKind::ConnectionRefused => {
                        if self.started_at.elapsed() < self.iniciated_period {
                            return Ok(SessionReceiverEvent::None);
                        }
                        return Ok(SessionReceiverEvent::SocketDisconnected);
                    }
                    _ => {
                        if self.started_at.elapsed() < self.iniciated_period {
                            return Ok(SessionReceiverEvent::None);
                        }
                        return Ok(SessionReceiverEvent::Error(e.to_string()));
                    }
                }
            }
        };

        buffer.truncate(size);

        if is_stun_packet(&buffer) {
            // Ignorar paquetes STUN tardíos o keepalives post-ICE
            return Ok(SessionReceiverEvent::None);
        }

        if is_dtls_packet(&buffer) {
            return Ok(SessionReceiverEvent::DtlsPacket(buffer));
        }

        if is_rtcp_packet(&buffer) {
            {
                let mut ctx = self
                    .srtp_ctx
                    .lock()
                    .map_err(|_| SessionReceiverError::SrtpLockError)?;
                ctx.unprotect_rtcp(&mut buffer)
                    .map_err(|e| SessionReceiverError::SrtpUnprotectError(format!("{:?}", e)))?;
            }
            self.process_rtcp(&buffer)
        } else if is_rtp_packet(&buffer) {
            {
                let mut ctx = self
                    .srtp_ctx
                    .lock()
                    .map_err(|_| SessionReceiverError::SrtpLockError)?;
                ctx.unprotect(&mut buffer)
                    .map_err(|e| SessionReceiverError::SrtpUnprotectError(format!("{:?}", e)))?;
            }
            self.process_rtp(&buffer)
        } else {
            Err(SessionReceiverError::SocketError(
                "Paquete recibido no es RTP ni RTCP ni DTLS".into(),
            ))
        }
    }

    /// Procesa un paquete RTP recibido.
    fn process_rtp(&mut self, data: &[u8]) -> Result<SessionReceiverEvent, SessionReceiverError> {
        if data.len() < 12 || data.is_empty() {
            return Err(SessionReceiverError::PacketProcessingError(
                "Paquete RTP recibido es demasiado pequeño o vacío".to_string(),
            ));
        }

        // Parsear el paquete RTP
        let packet = RtpPacket::from_bytes(data)?;

        if self.video_receiver_stats.remote_ssrc_is_none()
            && self.rtp_receiver.is_rtp_video(&packet)
        {
            self.video_receiver_stats
                .set_remote_ssrc(packet.header.ssrc);
            return self.process_rtp_video(packet, data.len());
        }

        if self.audio_receiver_stats.remote_ssrc_is_none()
            && self.rtp_receiver.is_rtp_audio(&packet)
        {
            self.audio_receiver_stats
                .set_remote_ssrc(packet.header.ssrc);
            return self.process_rtp_audio(packet, data.len());
        }

        // Revisar si es video o audio segun SSRC en caso de ambos dar false deberia
        // llamar a una funcion para que revise segun packet type y asignarle el SSRC
        if self.is_video_stream(packet.header.ssrc) {
            // Es paquete de video
            self.process_rtp_video(packet, data.len())
        } else if self.is_audio_stream(packet.header.ssrc) {
            // Es paquete de audio
            self.process_rtp_audio(packet, data.len())
        } else {
            // Si llegamos aca es porque el SSRC no coincide con ninguno
            Err(SessionReceiverError::PacketProcessingError(
                "SSRC del paquete RTP no coincide con audio ni video".to_string(),
            ))
        }
    }

    /// Procesa un paquete RTP recibido.
    fn process_rtp_video(
        &mut self,
        packet: RtpPacket,
        data_len: usize,
    ) -> Result<SessionReceiverEvent, SessionReceiverError> {
        let arrival = Instant::now();

        // Actualizamos las video_receiver_stats del receiver
        self.video_receiver_stats.update_from_rtp(
            packet.header.ssrc,
            packet.header.sequence_number,
            packet.header.timestamp,
            arrival,
            data_len,
        );

        let timestamp = packet.header.timestamp;
        let frames = self.rtp_receiver.procesar_video_packet(packet)?;

        Ok(SessionReceiverEvent::RtpVideo { frames, timestamp })
    }

    /// Procesa un paquete RTP recibido.
    fn process_rtp_audio(
        &mut self,
        packet: RtpPacket,
        data_len: usize,
    ) -> Result<SessionReceiverEvent, SessionReceiverError> {
        let arrival = Instant::now();

        // Actualizamos las video_receiver_stats del receiver
        self.audio_receiver_stats.update_from_rtp(
            packet.header.ssrc,
            packet.header.sequence_number,
            packet.header.timestamp,
            arrival,
            data_len,
        );

        let timestamp = packet.header.timestamp;
        let frames = self.rtp_receiver.procesar_audio_packet(packet)?;

        Ok(SessionReceiverEvent::RtpAudio { frames, timestamp })
    }

    /// Procesa un paquete RTCP recibido.
    fn process_rtcp(&mut self, data: &[u8]) -> Result<SessionReceiverEvent, SessionReceiverError> {
        let packet = RtcpPacket::from_bytes(data).map_err(|e| {
            SessionReceiverError::PacketProcessingError(format!(
                "Error al parsear paquete RTCP: {:?}",
                e
            ))
        })?;

        if self.is_video_stream(packet.ssrc()) {
            let event = self
                .rtcp_receiver
                .receive_rtcp_video(packet, &mut self.video_receiver_stats)?;
            Ok(event)
        } else if self.is_audio_stream(packet.ssrc()) {
            let event = self
                .rtcp_receiver
                .receive_rtcp_audio(packet, &mut self.audio_receiver_stats)?;
            Ok(event)
        } else {
            // Si llegamos aca es porque el SSRC no coincide con ninguno
            Err(SessionReceiverError::PacketProcessingError(
                "SSRC del paquete RTCP no coincide con audio ni video".to_string(),
            ))
        }
    }

    /// Convierte las estadísticas del receptor de video en un bloque de reporte RTCP.
    pub fn video_receiver_stat_to_report_block(&self) -> RtcpReportBlock {
        self.video_receiver_stats.receiver_stat_to_report_block()
    }

    /// Convierte las estadísticas del receptor de audio en un bloque de reporte RTCP.
    pub fn audio_receiver_stat_to_report_block(&self) -> RtcpReportBlock {
        self.audio_receiver_stats.receiver_stat_to_report_block()
    }

    /// Verifica si el paquete recibido es un paquete RTP de video.
    fn is_video_stream(&self, ssrc: u32) -> bool {
        if let Some(video_ssrc) = self.video_receiver_stats.remote_ssrc {
            ssrc == video_ssrc
        } else {
            false
        }
    }

    /// Verifica si el paquete recibido es un paquete RTP de audio.
    fn is_audio_stream(&self, ssrc: u32) -> bool {
        if let Some(audio_ssrc) = self.audio_receiver_stats.remote_ssrc {
            ssrc == audio_ssrc
        } else {
            false
        }
    }
}

fn is_stun_packet(packet: &[u8]) -> bool {
    !packet.is_empty() && packet[0] <= 3
}

fn is_dtls_packet(packet: &[u8]) -> bool {
    if packet.is_empty() {
        return false;
    }
    let content_type = packet[0];
    // RFC 7983: DTLS content type está en 20..=63
    matches!(content_type, 20..=63)
}

/// Verifica si el paquete recibido es un paquete RTCP válido.
fn is_rtcp_packet(packet: &[u8]) -> bool {
    if packet.len() < 2 {
        return false;
    }
    let version = (packet[0] >> 6) & 0x03;
    let packet_type = packet[1];
    version == 2 && (200..=210).contains(&packet_type) && packet.len() >= 4
}

/// Verifica si el paquete recibido es un paquete RTP válido.
fn is_rtp_packet(packet: &[u8]) -> bool {
    if packet.len() < 2 {
        return false;
    }
    let version = (packet[0] >> 6) & 0x03;
    let packet_type = packet[1] & 0x7F; // Payload type
    version == 2 && (96..=127).contains(&packet_type) && packet.len() >= 12
}
