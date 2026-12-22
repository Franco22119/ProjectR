use crate::app::ui_components::managers::session_handler::sender::errors::SessionSenderError;
use crate::app::ui_components::managers::session_handler::sender::{
    rtcp_builder::RtcpBuilder, stats_sender::SenderStats,
};
use crate::components::rtcp::packet::{RtcpPacket, RtcpReportBlock};
use crate::components::rtp::{audio_encoder::RtpAudioEncoder, h264_encoder::H264Encoder};
use crate::config::SessionHandlerConfig;
use crate::log::prelude::*;
use rand::Rng;
use std::sync::{Arc, mpsc::Sender};
/// Estructura encargada de construir paquetes RTP y RTCP para el envío.
pub struct SessionSender {
    h264_encoder: H264Encoder,
    opus_encoder: RtpAudioEncoder,
    rtcp_builder: RtcpBuilder,
    video_stats: SenderStats,
    audio_stats: SenderStats,
}

impl SessionSender {
    /// Crea una nueva instancia de SessionSender.
    /// # Argumentos
    /// * `log` - Canal para enviar mensajes de log.
    /// * `cname` - Nombre para RTCP SDES.
    /// * `config` - Configuración del SessionHandler.
    /// # Retorna
    /// * `Result<Self, SessionSenderError>` - Nueva instancia de SessionSender o error
    ///
    pub fn new(
        log: Sender<LogMessage>,
        cname: Option<String>,
        config: Arc<SessionHandlerConfig>,
    ) -> Result<Self, SessionSenderError> {
        let video_ssrc = generate_local_ssrc();
        let audio_ssrc = generate_local_ssrc();
        let h264_encoder = H264Encoder::new(log.clone(), video_ssrc, config.rtp_config.clone())?;
        let opus_encoder =
            RtpAudioEncoder::new(log.clone(), audio_ssrc, config.rtp_config.clone())?;
        Ok(Self {
            h264_encoder,
            opus_encoder,
            rtcp_builder: RtcpBuilder::new(),
            video_stats: SenderStats::new(video_ssrc, cname.clone()),
            audio_stats: SenderStats::new(audio_ssrc, cname),
        })
    }

    /// Construye paquetes RTP a partir de los frames proporcionados.
    /// # Argumentos
    /// * `frames` - Vector de frames de video a codificar en paquetes RTP.
    /// # Retorna
    /// * `Result<Vec<Vec<u8>>, SessionSenderError>` - Vector de paquetes RTP codificados o error.
    ///
    pub fn build_rtp_video(
        &mut self,
        frames: Vec<Vec<u8>>,
    ) -> Result<Vec<Vec<u8>>, SessionSenderError> {
        let packets = self.h264_encoder.encode_frames(frames)?;

        let mut rtp_bytes = Vec::new();
        for packet in packets {
            let bytes = packet.to_bytes();

            self.video_stats.update_packets_bytes(1, bytes.len() as u32);
            self.video_stats
                .update_last_rtp_timestamp(packet.header.timestamp);
            rtp_bytes.push(bytes);
        }
        Ok(rtp_bytes)
    }

    /// Construye paquetes RTP a partir de los frames de audio proporcionados.
    /// # Argumentos
    /// * `audio` - Vector de frames de audio a codificar en paquetes RTP.
    /// # Retorna
    /// * `Result<Vec<Vec<u8>>, SessionSenderError>` - Vector de paquetes RTP codificados o error.
    ///
    pub fn build_rtp_audio(
        &mut self,
        audio: Vec<Vec<u8>>,
    ) -> Result<Vec<Vec<u8>>, SessionSenderError> {
        let packets = self.opus_encoder.encode_opus_frames(audio)?;

        let mut rtp_bytes = Vec::new();
        for packet in packets {
            let bytes = packet.to_bytes();

            self.audio_stats.update_packets_bytes(1, bytes.len() as u32);
            self.audio_stats
                .update_last_rtp_timestamp(packet.header.timestamp);
            rtp_bytes.push(bytes);
        }
        Ok(rtp_bytes)
    }

    /// Construye un paquete RTCP Sender Report (SR) con el bloque de reporte proporcionado.
    /// # Argumentos
    /// * `report_block` - Bloque de reporte RTCP.
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP SR construido.
    ///
    pub fn build_sr_video(&mut self, mut report_block: RtcpReportBlock) -> RtcpPacket {
        report_block.ssrc = self.video_stats.ssrc;
        self.rtcp_builder
            .build_sr(&self.video_stats, Some(report_block))
    }

    /// Construye un paquete RTCP Sender Report (SR) para audio con el bloque de reporte proporcionado.
    /// # Argumentos
    /// * `report_block` - Bloque de reporte RTCP.
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP SR construido.
    ///
    pub fn build_sr_audio(&mut self, mut report_block: RtcpReportBlock) -> RtcpPacket {
        report_block.ssrc = self.audio_stats.ssrc;
        self.rtcp_builder
            .build_sr(&self.audio_stats, Some(report_block))
    }

    /// Construye un paquete RTCP Receiver Report (RR) con el bloque de reporte proporcionado.
    /// # Argumentos
    /// * `report_block` - Bloque de reporte RTCP.
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP RR construido.
    ///
    pub fn build_rr_video(&mut self, mut report_block: RtcpReportBlock) -> RtcpPacket {
        report_block.ssrc = self.video_stats.ssrc;
        self.rtcp_builder.build_rr(&self.video_stats, report_block)
    }

    /// Construye un paquete RTCP Receiver Report (RR) para audio con el bloque de reporte proporcionado.
    /// # Argumentos
    /// * `report_block` - Bloque de reporte RTCP.
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP RR construido.
    ///
    pub fn build_rr_audio(&mut self, mut report_block: RtcpReportBlock) -> RtcpPacket {
        report_block.ssrc = self.audio_stats.ssrc;
        self.rtcp_builder.build_rr(&self.audio_stats, report_block)
    }

    /// Construye un paquete RTCP Source Description (SDES).
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP SDES construido.
    pub fn build_sdes(&mut self) -> RtcpPacket {
        self.rtcp_builder.build_sdes(&self.video_stats)
    }

    /// Construye un paquete RTCP BYE con una razón opcional.
    /// # Argumentos
    /// * `reason` - Razón opcional para el paquete BYE.
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP BYE construido.
    ///
    pub fn build_bye(&mut self, reason: Option<String>) -> RtcpPacket {
        self.rtcp_builder.build_bye(&self.video_stats, reason)
    }

    /// Construye un paquete RTCP APP con el nombre y datos proporcionados.
    /// # Argumentos
    /// * `name` - Nombre de 4 bytes para el paquete APP.
    /// * `data` - Datos para el paquete APP.
    /// # Retorna
    /// * `RtcpPacket` - Paquete RTCP APP construido.
    ///
    pub fn build_app(&mut self, name: [u8; 4], data: Vec<u8>) -> RtcpPacket {
        self.rtcp_builder.build_app(&self.video_stats, name, data)
    }

    /// Aplica feedback basado en el bloque de reporte RTCP proporcionado.
    /// # Argumentos
    /// * `report_block` - Bloque de reporte RTCP para actualizar las estadísticas.
    pub fn apply_feedback(&mut self, report_block: RtcpReportBlock) {
        self.video_stats.update_feedback_stats(report_block);
    }

    /// Actualiza el CNAME utilizado en los paquetes RTCP SDES.
    /// # Argumentos
    /// * `cname` - Nuevo CNAME para establecer.
    pub fn update_cname(&mut self, cname: String) {
        self.video_stats.set_cname(cname);
    }

    /// Genera un reporte de estadísticas del sender.
    /// # Retorna
    /// * `String` - Reporte de estadísticas en formato string.
    ///
    pub fn stats_report(&self) -> String {
        self.video_stats.report()
    }
}

// Genera un SSRC local aleatorio.
fn generate_local_ssrc() -> u32 {
    let mut rng = rand::rng();
    rng.random::<u32>()
}
