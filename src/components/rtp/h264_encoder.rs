// Codifica los paquetes RTP para H.264

use crate::components::rtp::errors::RtpEncodeError;
use crate::components::rtp::packet::RtpPacket;
use crate::components::rtp::payload_h264::{H264Payload, split_annex_b_nalus};
use crate::config::RtpConfig;
use crate::log::prelude::*;
use std::sync::mpsc::Sender;

/// Estructura para codificar frames H.264 en paquetes RTP.
#[derive(Debug)]
pub struct H264Encoder {
    sequence_number: u16,
    ssrc: u32,
    timestamp_increment: u32,
    timestamp: u32,
    h264_payload: H264Payload,
    log: Sender<LogMessage>,
    config: RtpConfig,
}

impl H264Encoder {
    /// Crea un nuevo H264Encoder con la configuración RTP predeterminada.
    /// # Argumentos
    /// * `log`: Canal para enviar mensajes de log.
    /// # Retorno
    /// * `Result<H264Encoder, RtpEncodeError>`: Devuelve una instancia de H264Encoder si la creación fue exitosa, o un error de tipo RtpEncodeError
    pub fn new(
        log: Sender<LogMessage>,
        video_ssrc: u32,
        config: RtpConfig,
    ) -> Result<Self, RtpEncodeError> {
        let h264_payload = H264Payload::new(config.max_packet_size, log.clone())?;
        Ok(Self {
            sequence_number: 0,
            ssrc: video_ssrc,
            timestamp_increment: config.timestamp_increment,
            timestamp: config.initial_timestamp,
            h264_payload,
            log,
            config,
        })
    }

    /// Codifica una serie de frames H.264 en paquetes RTP.
    /// # Argumentos
    /// * `frames`: Un vector de vectores de bytes, donde cada vector interno representa un frame H.264. Formato NALU.
    /// # Retorno
    /// * `Result<Vec<RtpPacket>, RtpEncodeError>`: Devuelve un vector de paquetes RTP si la codificación fue exitosa, o un error de tipo RtpEncode
    pub fn encode_frames(
        &mut self,
        frames: Vec<Vec<u8>>,
    ) -> Result<Vec<RtpPacket>, RtpEncodeError> {
        let mut packets = Vec::new();
        if frames.is_empty() {
            return Ok(packets);
        }
        let mut raw_nalus = Vec::new();
        for frame in &frames {
            for nalu in split_annex_b_nalus(frame) {
                raw_nalus.push(nalu);
            }
        }
        let total_nalus = raw_nalus.len();
        for (nalu_idx, nalu) in raw_nalus.into_iter().enumerate() {
            let fragmentos = self.h264_payload.fragment_nalu(nalu)?;
            let last_frag = fragmentos.len().saturating_sub(1);
            let is_last_nalu = nalu_idx + 1 == total_nalus;
            for (i, fragmento) in fragmentos.into_iter().enumerate() {
                let marker = is_last_nalu && i == last_frag;
                let packet = RtpPacket::new_for_h264(
                    self.sequence_number,
                    self.timestamp,
                    self.ssrc,
                    fragmento,
                    marker,
                    &self.config,
                )?;
                packets.push(packet);
                self.sequence_number = self.sequence_number.wrapping_add(1);
            }
        }
        self.timestamp = self.timestamp.wrapping_add(self.timestamp_increment);
        log_debug(
            &self.log,
            &format!("Codificados {} paquetes RTP", packets.len()),
        );
        Ok(packets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn test_rtp_encoder() {
        let (logger_tx, _logger_rx) = channel();
        let test_config = RtpConfig::default();
        let mut encoder = H264Encoder::new(logger_tx, 12345, test_config).unwrap();
        let frames = vec![
            vec![0x65; 10], // Un frame pequeño
            vec![0x65; 50], // Un frame grande que requiere fragmentación
        ];
        let packets = encoder.encode_frames(frames).unwrap();
        assert!(!packets.is_empty());
        assert_eq!(packets[0].header.sequence_number, 0);
        assert_eq!(
            packets.last().unwrap().header.sequence_number,
            (packets.len() - 1) as u16
        );
    }

    #[test]
    fn test_empty_frames() {
        let (logger_tx, _logger_rx) = channel();
        let test_config = RtpConfig::default();

        let mut encoder = H264Encoder::new(logger_tx, 12345, test_config).unwrap();
        let frames: Vec<Vec<u8>> = vec![];
        let packets = encoder.encode_frames(frames).unwrap();
        assert!(packets.is_empty());
    }

    #[test]
    fn test_marker_bit_set_on_last_packet() {
        let (logger_tx, _logger_rx) = channel();
        let test_config = RtpConfig::default();

        let mut encoder = H264Encoder::new(logger_tx, 12345, test_config).unwrap();
        let frame = vec![0x65; 50]; // grande, se fragmenta
        let packets = encoder.encode_frames(vec![frame]).unwrap();
        assert!(packets.last().unwrap().header.marker);
        for p in &packets[..packets.len() - 1] {
            assert!(!p.header.marker);
        }
    }
}
