use crate::app::ui_components::managers::session_handler::sender::stats_sender::SenderStats;
use crate::components::rtcp::packet::*;
use chrono::Utc;

/// Estructura para construir paquetes RTCP de diferentes tipos
pub struct RtcpBuilder;

impl Default for RtcpBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl RtcpBuilder {
    /// Crea una nueva instancia de RtcpBuilder
    pub fn new() -> Self {
        RtcpBuilder {}
    }

    /// Construye un paquete RTCP Sender Report (SR) basado en las estadisticas del emisor proporcionadas.
    /// # Argumentos
    /// * `stats` - Estadisticas del emisor que se utilizaran para construir el paquete SR.
    ///   Devuelve un paquete RTCP completo listo para ser enviado.
    pub fn build_sr(
        &mut self,
        stats: &SenderStats,
        report_block: Option<RtcpReportBlock>,
    ) -> RtcpPacket {
        let ssrc = stats.ssrc;
        let packets_enviados = stats.packets_sent;
        let bytes_enviados = stats.bytes_sent;

        // Calcular timestamps NTP y RTP
        let now = Utc::now();
        let ntp_frac = ((now.timestamp_subsec_micros() as u64) << 32) / 1_000_000;
        let ntp_timestamp = ((now.timestamp() as u64) << 32) | ntp_frac;
        let rtp_timestamp = stats.last_rtp_timestamp.unwrap_or_default();

        // En caso de haber un report block previo, lo usamos en el SR, sino no enviamos ninguno.
        let mut report_blocks = vec![];
        if let Some(block) = report_block {
            report_blocks.push(block);
        }

        let sender_report = RtcpSenderReport::new(
            ssrc,
            ntp_timestamp,
            rtp_timestamp,
            packets_enviados,
            bytes_enviados,
            report_blocks,
        );

        // Construir el paquete RTCP -> Header + Payload
        let header = RtcpHeader::new(2, false, sender_report.report_blocks.len() as u8, 200);
        let payload = RtcpPayload::SenderReport(sender_report);
        RtcpPacket::new(header, payload)
    }

    /// Construye un paquete RTCP Receiver Report (RR) basado en las estadisticas del emisor proporcionadas.
    /// # Argumentos
    /// * `stats` - Estadisticas del emisor que se utilizaran para construir el paquete RR.
    /// * `report_block` - Bloque de reporte que se incluirá en el paquete RR.
    ///   Devuelve un paquete RTCP completo listo para ser enviado.
    pub fn build_rr(&mut self, stats: &SenderStats, report_block: RtcpReportBlock) -> RtcpPacket {
        let ssrc = stats.ssrc;

        // En caso de haber un report block previo, lo usamos en el RR, sino no enviamos ninguno.
        let report_blocks = vec![report_block];

        // Construir el paquete RTCP -> Header + Payload
        let header = RtcpHeader::new(2, false, 1, 201);
        let receiver_report = RtcpReceiverReport::new(ssrc, report_blocks);
        let payload = RtcpPayload::ReceiverReport(receiver_report);
        RtcpPacket::new(header, payload)
    }

    /// Construye un paquete RTCP Source Description (SDES) basado en las estadisticas del emisor proporcionadas.
    /// # Argumentos
    /// * `stats` - Estadisticas del emisor que se utilizaran para construir el paquete SDES.
    ///   Devuelve un paquete RTCP completo listo para ser enviado.
    ///   A futuro se deben poder agregar mas items SDES segun sea necesario.
    pub fn build_sdes(&mut self, stats: &SenderStats) -> RtcpPacket {
        let ssrc = stats.ssrc;

        let chunk = RtcpSdesChunk::new(
            ssrc,
            vec![
                RtcpSdesItem::Cname("user@host".to_string()),
                // Se pueden añadir mas items SDES si es necesario
            ],
        );
        let sdes = RtcpSourceDescription::new(vec![chunk]);
        // Construir el paquete RTCP -> Header + Payload
        let header = RtcpHeader::new(2, false, 1, 202);
        let payload = RtcpPayload::SourceDescription(sdes);
        RtcpPacket::new(header, payload)
    }

    /// Construye un paquete RTCP BYE basado en las estadisticas del emisor proporcionadas.
    /// # Argumentos
    /// * `stats` - Estadisticas del emisor que se utilizaran para construir el paquete BYE.
    /// * `reason` - Razon opcional para la desconexion.
    ///   Devuelve un paquete RTCP completo listo para ser enviado.
    pub fn build_bye(&mut self, stats: &SenderStats, reason: Option<String>) -> RtcpPacket {
        let ssrc = stats.ssrc;

        let bye = RtcpBye::new(ssrc, reason);

        // Construir el paquete RTCP -> Header + Payload
        let header = RtcpHeader::new(2, false, 1, 203);
        let payload = RtcpPayload::Bye(bye);
        RtcpPacket::new(header, payload)
    }

    /// Construye un paquete RTCP APP basado en las estadisticas del emisor proporcionadas.
    /// # Argumentos
    /// * `stats` - Estadisticas del emisor que se utilizaran para construir el paquete APP.
    /// * `name` - Nombre de la aplicacion (4 bytes).
    /// * `data` - Datos personalizados de la aplicacion.
    ///   Devuelve un paquete RTCP completo listo para ser enviado.
    pub fn build_app(&mut self, stats: &SenderStats, name: [u8; 4], data: Vec<u8>) -> RtcpPacket {
        let ssrc = stats.ssrc;

        let app = RtcpApp::new(ssrc, name, data);

        // Construir el paquete RTCP -> Header + Payload
        let header = RtcpHeader::new(2, false, 1, 204);
        let payload = RtcpPayload::App(app);
        RtcpPacket::new(header, payload)
    }
}
