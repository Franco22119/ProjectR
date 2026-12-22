use crate::app::ui_components::managers::session_handler::sender::stats_feedback::StatsFeedback;
use crate::components::rtcp::packet::RtcpReportBlock;

/// Stats del Sesssion_Sender
/// Contiene información variada sobre los datos enviados en la session, incluye:
/// - SSRC local
/// - CNAME
/// - Paquetes enviados
/// - Bytes enviados
/// - Último timestamp RTP enviado
/// - Último timestamp NTP enviado
#[derive(Debug)]
pub struct SenderStats {
    pub ssrc: u32,
    pub cname: Option<String>,
    pub packets_sent: u32,
    pub bytes_sent: u32,
    pub last_rtp_timestamp: Option<u32>,
    pub last_ntp_timestamp: Option<u64>,
    pub feedback_stats: StatsFeedback,
}

impl SenderStats {
    /// Crea una nueva instancia de SenderStats
    pub fn new(ssrc: u32, cname: Option<String>) -> Self {
        SenderStats {
            ssrc,
            cname,
            packets_sent: 0,
            bytes_sent: 0,
            last_rtp_timestamp: None,
            last_ntp_timestamp: None,
            feedback_stats: StatsFeedback::new(),
        }
    }

    /// Establece el CNAME del sender
    pub fn set_cname(&mut self, cname: String) {
        self.cname = Some(cname);
    }

    /// Actualiza el conteo de paquetes y bytes enviados
    /// # Argumentos
    /// * `packets` - Número de paquetes enviados a agregar.
    /// * `bytes` - Número de bytes enviados a agregar.
    ///
    pub fn update_packets_bytes(&mut self, packets: u32, bytes: u32) {
        self.packets_sent += packets;
        self.bytes_sent += bytes;
    }

    /// Actualiza los últimos timestamps NTP y RTP
    /// # Argumentos
    /// * `rtp_timestamp` - Último timestamp RTP enviado.
    pub fn update_last_rtp_timestamp(&mut self, rtp_timestamp: u32) {
        self.last_ntp_timestamp = Some(Self::generate_ntp_timestamp());
        self.last_rtp_timestamp = Some(rtp_timestamp);
    }

    /// Actualiza las estadísticas de feedback recibidas del Session Receiver
    /// # Argumentos
    /// * `report_block` - Bloque de reporte RTCP recibido.
    ///
    pub fn update_feedback_stats(&mut self, report_block: RtcpReportBlock) {
        if self.feedback_stats.is_empty_ssrc() {
            self.feedback_stats.set_ssrc(report_block.ssrc);
        }
        self.feedback_stats.update(
            report_block.fraction_lost,
            report_block.cumulative_lost,
            report_block.highest_seq_no_received,
            report_block.jitter,
            report_block.last_sr_timestamp,
            report_block.delay_since_last_sr,
        );
    }

    /// Genera un reporte de las estadísticas del sender en formato string.
    /// # Retorna
    /// * `String` - Reporte de estadísticas en formato string.
    ///
    pub fn report(&self) -> String {
        format!(
            "SenderStats {{ ssrc: {}, cname: {:?}, packets_sent: {}, bytes_sent: {}, last_rtp_timestamp: {:?}, last_ntp_timestamp: {:?}, feedback_stats: {:?} }}",
            self.ssrc,
            self.cname,
            self.packets_sent,
            self.bytes_sent,
            self.last_rtp_timestamp,
            self.last_ntp_timestamp,
            self.feedback_stats.report(),
        )
    }

    pub fn generate_ntp_timestamp() -> u64 {
        const NTP_UNIX_EPOCH_DIFF: i64 = 2_208_988_800;
        let now = chrono::Utc::now();
        let seconds = now.timestamp() + NTP_UNIX_EPOCH_DIFF;
        let fractional = ((now.timestamp_subsec_nanos() as u64) << 32) / 1_000_000_000;
        ((seconds as u64) << 32) | fractional
    }
}
