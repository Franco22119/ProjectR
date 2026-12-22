use crate::components::rtp::errors::RtpError;
use crate::config::RtpConfig;

#[derive(Debug, Clone)]
pub struct RtpHeader {
    pub version: u8, // Siempre 2
    pub padding: bool,
    pub extension: bool,
    pub csrc_count: u8,
    pub marker: bool,
    pub payload_type: u8,
    pub sequence_number: u16,
    pub timestamp: u32,
    pub ssrc: u32,
}

#[derive(Debug, Clone)]
pub struct RtpPacket {
    pub header: RtpHeader,
    pub payload: Vec<u8>, // Bytes de los frames de video
}

impl RtpPacket {
    /// Crea un nuevo paquete RTP para H.264
    pub fn new_for_h264(
        sequence_number: u16,
        timestamp: u32,
        ssrc: u32,
        payload: Vec<u8>,
        marker: bool,
        config: &RtpConfig,
    ) -> Result<Self, RtpError> {
        Ok(Self {
            header: RtpHeader {
                version: config.version,
                padding: false,
                extension: false,
                csrc_count: 0,
                marker,
                payload_type: config.h264_payload_type,
                sequence_number,
                timestamp,
                ssrc,
            },
            payload,
        })
    }

    /// Crea un nuevo paquete RTP para Opus
    pub fn new_for_opus(
        sequence_number: u16,
        timestamp: u32,
        ssrc: u32,
        payload: Vec<u8>,
        marker: bool,
        config: &RtpConfig,
    ) -> Result<Self, RtpError> {
        Ok(Self {
            header: RtpHeader {
                version: config.version,
                padding: false,
                extension: false,
                csrc_count: 0,
                marker,
                payload_type: config.opus_payload_type,
                sequence_number,
                timestamp,
                ssrc,
            },
            payload,
        })
    }

    /// Convierte el paquete RTP a bytes para su transmisión por el socket.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(12 + self.payload.len());

        let b0 = (self.header.version << 6)
            | ((self.header.padding as u8) << 5)
            | ((self.header.extension as u8) << 4)
            | (self.header.csrc_count & 0x0F);
        let b1 = ((self.header.marker as u8) << 7) | (self.header.payload_type & 0x7F);

        bytes.push(b0);
        bytes.push(b1);
        bytes.extend_from_slice(&self.header.sequence_number.to_be_bytes());
        bytes.extend_from_slice(&self.header.timestamp.to_be_bytes());
        bytes.extend_from_slice(&self.header.ssrc.to_be_bytes());
        bytes.extend_from_slice(&self.payload);

        bytes
    }

    /// Parsea bytes recibidos en un paquete RTP.
    pub fn from_bytes(data: &[u8]) -> Result<Self, RtpError> {
        if data.len() < 12 {
            return Err(RtpError::InvalidPacket);
        }

        let version = (data[0] >> 6) & 0x03;
        if version != 2 {
            return Err(RtpError::InvalidVersion);
        }
        let padding = (data[0] >> 5) & 0x01 != 0;
        let extension = (data[0] >> 4) & 0x01 != 0;
        let csrc_count = data[0] & 0x0F;

        let marker = (data[1] >> 7) & 0x01 != 0;
        let payload_type = data[1] & 0x7F;

        let sequence_number = u16::from_be_bytes([data[2], data[3]]);
        let timestamp = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        let ssrc = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);

        let payload = data[12..].to_vec();

        Ok(Self {
            header: RtpHeader {
                version,
                padding,
                extension,
                csrc_count,
                marker,
                payload_type,
                sequence_number,
                timestamp,
                ssrc,
            },
            payload,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtp_to_from_bytes() {
        let original_packet = RtpPacket::new_for_h264(
            42,
            98765,
            54321,
            vec![0xAA, 0xBB, 0xCC],
            false,
            &RtpConfig::default(),
        )
        .unwrap();
        let bytes = original_packet.to_bytes();
        let parsed_packet = RtpPacket::from_bytes(&bytes).unwrap();

        assert_eq!(original_packet.header.version, parsed_packet.header.version);
        assert_eq!(
            original_packet.header.payload_type,
            parsed_packet.header.payload_type
        );
        assert_eq!(
            original_packet.header.sequence_number,
            parsed_packet.header.sequence_number
        );
        assert_eq!(
            original_packet.header.timestamp,
            parsed_packet.header.timestamp
        );
        assert_eq!(original_packet.header.ssrc, parsed_packet.header.ssrc);
        assert_eq!(original_packet.payload, parsed_packet.payload);
    }

    #[test]
    fn test_rtp_packet_invalid() {
        let invalid_data = vec![0; 10]; // Datos inválidos (demasiado cortos)
        let result = RtpPacket::from_bytes(&invalid_data);
        assert!(result.is_err());
        assert_eq!(result.err().unwrap(), RtpError::InvalidPacket);
    }
}
