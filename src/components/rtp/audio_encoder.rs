use crate::components::rtp::errors::RtpEncodeError;
use crate::components::rtp::packet::RtpPacket;
use crate::config::RtpConfig;
use crate::log::prelude::*;
use std::sync::mpsc::Sender;

pub struct RtpAudioEncoder {
    sequence_number: u16,
    ssrc: u32,
    timestamp_increment: u32,
    timestamp: u32,
    first_packet: bool,
    log: Sender<LogMessage>,
    config: RtpConfig,
}

impl RtpAudioEncoder {
    pub fn new(
        log: Sender<LogMessage>,
        audio_ssrc: u32,
        config: RtpConfig,
    ) -> Result<Self, RtpEncodeError> {
        Ok(Self {
            sequence_number: 0,
            ssrc: audio_ssrc,
            // Opus RFC 7587 usa reloj de 48 kHz: 960 muestras = 20 ms por frame
            timestamp_increment: 960,
            timestamp: config.initial_timestamp,
            first_packet: true,
            log,
            config,
        })
    }

    pub fn encode_opus_frames(
        &mut self,
        frames: Vec<Vec<u8>>,
    ) -> Result<Vec<RtpPacket>, RtpEncodeError> {
        let mut packets = Vec::new();
        if frames.is_empty() {
            return Ok(packets);
        }
        for frame in frames {
            let marker = self.first_packet;
            self.first_packet = false;
            let packet = RtpPacket::new_for_opus(
                self.sequence_number,
                self.timestamp,
                self.ssrc,
                frame,
                marker,
                &self.config,
            )?;
            packets.push(packet);
            self.sequence_number = self.sequence_number.wrapping_add(1);
            self.timestamp = self.timestamp.wrapping_add(self.timestamp_increment);
        }
        log_debug(
            &self.log,
            &format!("Codificados {} paquetes RTP de audio", packets.len()),
        );
        Ok(packets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtp_audio_encoder() {
        let (logger_tx, _logger_rx) = std::sync::mpsc::channel();
        let test_config = RtpConfig::default();
        let mut encoder = RtpAudioEncoder::new(logger_tx, 67890, test_config.clone()).unwrap();
        let frames = vec![
            vec![0xFF; 20], // Un frame de audio Opus
            vec![0xFF; 30], // Otro frame de audio Opus
        ];
        let packets = encoder.encode_opus_frames(frames).unwrap();
        assert!(!packets.is_empty());
        assert_eq!(packets[0].header.sequence_number, 0);
        assert_eq!(
            packets.last().unwrap().header.sequence_number,
            (packets.len() - 1) as u16
        );
        assert_eq!(
            packets[0].header.payload_type,
            test_config.opus_payload_type
        ); // Verificar payload type de Opus
        assert_eq!(
            packets[1].header.payload_type,
            test_config.opus_payload_type
        );
        assert!(packets[0].header.marker);
        assert!(!packets[1].header.marker);
    }
}
