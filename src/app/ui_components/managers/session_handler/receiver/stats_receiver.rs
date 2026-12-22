use crate::components::rtcp::packet::RtcpReportBlock;
use crate::components::rtcp::packet::RtcpSenderReport;
use crate::config::RTCPConfig;
use chrono::Utc;
use std::sync::Arc;
use std::time::Instant;

/// Estadísticas del receptor de la sesión.
/// Contiene información variada sobre los datos recibidos en la sesión, incluyendo:
/// - Paquetes recibidos
/// - Bytes recibidos
/// - Paquetes perdidos
/// - Jitter
/// - Último timestamp NTP del Sender Report
/// - Delay desde el último Sender Report
/// - Último tiempo de llegada de un paquete RTP
/// - Último timestamp RTP recibido
/// - Último número de secuencia RTP recibido
/// - SSRC remoto
/// - Contador de ciclos para manejo de overflow en números de secuencia
#[derive(Debug, Clone)]
pub struct ReceiverStats {
    pub config: Arc<RTCPConfig>,
    pub base_seq: Option<u16>,
    pub packets_received: u32,
    pub bytes_received: u32,
    pub packets_lost: u32,
    pub jitter: u32,
    pub last_sr_timestamp: Option<u64>,
    pub delay_since_last_sr: Option<u32>,
    pub last_arrival_time: Option<Instant>,
    pub last_rtp_timestamp: Option<u32>,
    pub last_rtp_seq_number: Option<u16>,
    pub remote_ssrc: Option<u32>,
    pub cycles_count: u32,
}

impl ReceiverStats {
    /// Crea una nueva instancia de ReceiverStats
    pub fn new(config: &RTCPConfig) -> Self {
        ReceiverStats {
            config: Arc::new(config.clone()),
            base_seq: None,
            packets_received: 0,
            bytes_received: 0,
            packets_lost: 0,
            jitter: 0,
            last_sr_timestamp: None,
            delay_since_last_sr: None,
            last_arrival_time: None,
            last_rtp_timestamp: None,
            last_rtp_seq_number: None,
            remote_ssrc: None,
            cycles_count: 0,
        }
    }

    /// Valida si el SSRC remoto coincide con el esperado
    pub fn validate_remote_ssrc(&self, ssrc: u32) -> bool {
        match self.remote_ssrc {
            Some(expected_ssrc) => expected_ssrc == ssrc,
            None => true, // Si no hay SSRC esperado, aceptamos cualquiera
        }
    }

    pub fn set_remote_ssrc(&mut self, ssrc: u32) {
        self.remote_ssrc = Some(ssrc);
    }

    pub fn remote_ssrc_is_none(&self) -> bool {
        self.remote_ssrc.is_none()
    }

    /// Actualiza las estadísticas a partir de un Sender Report recibido
    pub fn update_from_sender_report(&mut self, sr: &RtcpSenderReport) {
        self.last_sr_timestamp = Some(sr.ntp_timestamp);
        self.last_rtp_timestamp = Some(sr.rtp_timestamp);

        // Vigilar que no sean None
        self.delay_since_last_sr = {
            let now = Utc::now();
            let ntp_frac = ((now.timestamp_subsec_micros() as u64) << 32) / 1_000_000;
            let current_ntp = ((now.timestamp() as u64) << 32) | ntp_frac;
            self.last_sr_timestamp
                .and_then(|last_sr| current_ntp.checked_sub(last_sr))
                .map(|delta| (delta >> 16) as u32)
        };

        for block in sr.report_blocks.iter() {
            self.packets_lost += block.cumulative_lost;
            self.jitter = block.jitter;
            self.last_rtp_seq_number = Some(block.highest_seq_no_received as u16);
        }
    }

    /// Actualiza las estadísticas a partir de un paquete RTP recibido
    pub fn update_from_rtp(
        &mut self,
        ssrc: u32,
        seq_number: u16,
        timestamp: u32,
        arrival_time: Instant,
        bytes: usize,
    ) {
        // Establecer SSRC remoto si no está definido
        if self.remote_ssrc.is_none() {
            self.remote_ssrc = Some(ssrc);
            self.base_seq = Some(seq_number);
        }

        // Detecta si hay overflow en el número de secuencia
        if let Some(last_seq) = self.last_rtp_seq_number
            && seq_number < last_seq
            && last_seq > 65000
            && seq_number < 500
        {
            self.cycles_count = self.cycles_count.wrapping_add(1);
        }

        self.packets_received = self.packets_received.wrapping_add(1);
        self.bytes_received = self.bytes_received.wrapping_add(bytes as u32);

        // Calculo de paquetes perdidos
        if let Some(base_seq) = self.base_seq {
            let extended_seq = (self.cycles_count << 16) | (seq_number as u32);
            let expected_packets = extended_seq.wrapping_sub(base_seq as u32).wrapping_add(1);
            if expected_packets > self.packets_received {
                self.packets_lost = expected_packets.wrapping_sub(self.packets_received);
            } else {
                self.packets_lost = 0;
            }
        }
        self.last_rtp_seq_number = Some(seq_number);

        // Calculo de Jitter
        if let (Some(last_arrival), Some(last_rtp_ts)) =
            (self.last_arrival_time, self.last_rtp_timestamp)
        {
            let clock = self.config.stats_clock_rate;
            let delta_rtp = (timestamp.wrapping_sub(last_rtp_ts) as f64) / (clock as f64);
            let delta_arrival = arrival_time.duration_since(last_arrival).as_secs_f64();
            let d = ((delta_arrival - delta_rtp).abs() * (clock as f64)) as u32;
            self.jitter = calc_jitter(self.jitter, d);
        }

        self.last_arrival_time = Some(arrival_time);
        self.last_rtp_timestamp = Some(timestamp);
    }

    /// Convierte las estadísticas del receptor en un bloque de reporte RTCP.
    pub fn receiver_stat_to_report_block(&self) -> RtcpReportBlock {
        RtcpReportBlock::new(
            self.remote_ssrc.unwrap_or(0),
            ((self.packets_lost as f32 / self.packets_received.max(1) as f32) * 256.0) as u8,
            self.packets_lost,
            self.last_rtp_seq_number.map_or(0, |n| n as u32),
            self.jitter,
            self.last_sr_timestamp.map_or(0, |t| t >> 16),
            self.delay_since_last_sr.map_or(0, |d| d >> 16),
        )
    }

    pub fn report(&self) -> String {
        format!(
            "ReceiverStats {{ packets_received: {}, bytes_received: {}, packets_lost: {}, jitter: {}, last_sr_timestamp: {:?}, delay_since_last_sr: {:?}, last_rtp_timestamp: {:?}, last_rtp_seq_number: {:?}, remote_ssrc: {:?} }}",
            self.packets_received,
            self.bytes_received,
            self.packets_lost,
            self.jitter,
            self.last_sr_timestamp,
            self.delay_since_last_sr,
            self.last_rtp_timestamp,
            self.last_rtp_seq_number,
            self.remote_ssrc,
        )
    }
}

// Calcula el jitter usando la fórmula estándar de RTP
fn calc_jitter(anterior: u32, d: u32) -> u32 {
    let diff = d as i64 - anterior as i64;
    if diff < 0 {
        anterior - ((-diff) / 16) as u32
    } else {
        anterior + (diff / 16) as u32
    }
}
