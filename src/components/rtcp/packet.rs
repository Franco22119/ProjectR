// Informacion basica sobre los paquetes RTCP y sus componentes.
// Implementaciones simplificadas

use crate::components::rtcp::errors::RtcpError;

#[derive(Debug)]
pub struct RtcpPacket {
    pub header: RtcpHeader,
    pub payload: RtcpPayload,
}

#[derive(Debug)]
pub struct RtcpHeader {
    version: u8,         // 2 bits
    padding: bool,       // 1 bit
    report_count: u8,    // 5 bits
    pub packet_type: u8, // 8 bits
    length: u16,         // 16 bits
}

#[derive(Debug, PartialEq, Clone)]
pub enum RtcpPayload {
    SenderReport(RtcpSenderReport),
    ReceiverReport(RtcpReceiverReport),
    SourceDescription(RtcpSourceDescription),
    Bye(RtcpBye),
    App(RtcpApp),
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpSenderReport {
    pub ssrc: u32,
    pub ntp_timestamp: u64,
    pub rtp_timestamp: u32,
    pub sender_packet_count: u32,
    pub sender_octet_count: u32,
    pub report_blocks: Vec<RtcpReportBlock>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpReceiverReport {
    pub ssrc: u32,
    pub report_blocks: Vec<RtcpReportBlock>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpSourceDescription {
    pub chunks: Vec<RtcpSdesChunk>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpSdesChunk {
    pub ssrc: u32,
    pub items: Vec<RtcpSdesItem>,
}

#[derive(Debug, PartialEq, Clone)]
pub enum RtcpSdesItem {
    Cname(String),
    Name(String),
    Email(String),
    Phone(String),
    Location(String),
    Tool(String),
    Note(String),
    Priv { prefix: String, value: String },
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpBye {
    pub ssrc: u32,
    pub reason: Option<String>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpApp {
    pub ssrc: u32,
    pub name: [u8; 4],
    pub data: Vec<u8>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct RtcpReportBlock {
    pub ssrc: u32,
    pub fraction_lost: u8,
    pub cumulative_lost: u32,
    pub highest_seq_no_received: u32,
    pub jitter: u32,
    pub last_sr_timestamp: u64,
    pub delay_since_last_sr: u32,
}

// ------------------------------------------------------------------------------------------

impl RtcpHeader {
    pub fn new(version: u8, padding: bool, report_count: u8, packet_type: u8) -> Self {
        Self {
            version,
            padding,
            report_count,
            packet_type,
            length: 0, // Se calcula al serializar
        }
    }

    fn set_length(&mut self, length: u16) {
        self.length = length;
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(4);
        // Primer byte: V(2 bits), P(1 bit), RC(5 bits)
        let first_byte = ((self.version & 0x3) << 6)
            | ((self.padding as u8 & 0x1) << 5)
            | (self.report_count & 0x1F);
        bytes.push(first_byte);
        // Segundo byte: PT (8 bits)
        bytes.push(self.packet_type);
        // Tercer y cuarto byte: length (16 bits)
        bytes.extend_from_slice(&self.length.to_be_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 4 {
            return Err(RtcpError::InsufficientData(
                "RTCP header requiere 4 bytes".to_string(),
            ));
        }
        let first_byte = bytes[0];
        let version = (first_byte >> 6) & 0x3;
        let padding = ((first_byte >> 5) & 0x1) != 0;
        let report_count = first_byte & 0x1F;
        let packet_type = bytes[1];
        let length = u16::from_be_bytes([bytes[2], bytes[3]]);
        Ok(Self {
            version,
            padding,
            report_count,
            packet_type,
            length,
        })
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpPayload {
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            RtcpPayload::SenderReport(sr) => sr.to_bytes(),
            RtcpPayload::ReceiverReport(rr) => rr.to_bytes(),
            RtcpPayload::SourceDescription(sdes) => sdes.to_bytes(),
            RtcpPayload::Bye(bye) => bye.to_bytes(),
            RtcpPayload::App(app) => app.to_bytes(),
        }
    }

    pub fn from_bytes(packet_type: u8, bytes: &[u8]) -> Result<Self, RtcpError> {
        match packet_type {
            200 => Ok(RtcpPayload::SenderReport(RtcpSenderReport::from_bytes(
                bytes,
            )?)),
            201 => Ok(RtcpPayload::ReceiverReport(RtcpReceiverReport::from_bytes(
                bytes,
            )?)),
            202 => Ok(RtcpPayload::SourceDescription(
                RtcpSourceDescription::from_bytes(bytes)?,
            )),
            203 => Ok(RtcpPayload::Bye(RtcpBye::from_bytes(bytes)?)), // report_count se maneja en el header
            204 => Ok(RtcpPayload::App(RtcpApp::from_bytes(bytes)?)),
            _ => Err(RtcpError::InvalidPacketType),
        }
    }

    fn ssrc(&self) -> u32 {
        match self {
            RtcpPayload::SenderReport(sr) => sr.ssrc,
            RtcpPayload::ReceiverReport(rr) => rr.ssrc,
            RtcpPayload::SourceDescription(sdes) => {
                if let Some(chunk) = sdes.chunks.first() {
                    chunk.ssrc
                } else {
                    0
                }
            }
            RtcpPayload::Bye(bye) => bye.ssrc,
            RtcpPayload::App(app) => app.ssrc,
        }
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpSenderReport {
    pub fn new(
        ssrc: u32,
        ntp_timestamp: u64,
        rtp_timestamp: u32,
        sender_packet_count: u32,
        sender_octet_count: u32,
        report_blocks: Vec<RtcpReportBlock>,
    ) -> Self {
        Self {
            ssrc,
            ntp_timestamp,
            rtp_timestamp,
            sender_packet_count,
            sender_octet_count,
            report_blocks,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(28 + self.report_blocks.len() * 24);
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());
        bytes.extend_from_slice(&self.ntp_timestamp.to_be_bytes());
        bytes.extend_from_slice(&self.rtp_timestamp.to_be_bytes());
        bytes.extend_from_slice(&self.sender_packet_count.to_be_bytes());
        bytes.extend_from_slice(&self.sender_octet_count.to_be_bytes());
        for report in &self.report_blocks {
            bytes.extend_from_slice(&report.to_bytes());
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 24 {
            return Err(RtcpError::InsufficientData(
                "RTCP Sender Report requiere al menos 28 bytes".to_string(),
            ));
        }
        let ssrc = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let ntp_timestamp = u64::from_be_bytes([
            bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11],
        ]);
        let rtp_timestamp = u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let sender_packet_count = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let sender_octet_count = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let mut report_blocks = Vec::new();
        let mut offset = 24;
        while offset + 24 <= bytes.len() {
            let report = RtcpReportBlock::from_bytes(&bytes[offset..offset + 24])?;
            report_blocks.push(report);
            offset += 24;
        }
        Ok(Self {
            ssrc,
            ntp_timestamp,
            rtp_timestamp,
            sender_packet_count,
            sender_octet_count,
            report_blocks,
        })
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpReceiverReport {
    pub fn new(ssrc: u32, report_blocks: Vec<RtcpReportBlock>) -> Self {
        Self {
            ssrc,
            report_blocks,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(4 + self.report_blocks.len() * 24);
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());
        for report in &self.report_blocks {
            bytes.extend_from_slice(&report.to_bytes());
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 4 {
            return Err(RtcpError::InsufficientData(
                "RTCP Receiver Report requiere al menos 4 bytes".to_string(),
            ));
        }
        let ssrc = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let mut report_blocks = Vec::new();
        let mut offset = 4;
        while offset + 24 <= bytes.len() {
            let report = RtcpReportBlock::from_bytes(&bytes[offset..offset + 24])?;
            report_blocks.push(report);
            offset += 24;
        }
        Ok(Self {
            ssrc,
            report_blocks,
        })
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpReportBlock {
    pub fn new(
        ssrc: u32,
        fraction_lost: u8,
        cumulative_lost: u32,
        highest_seq_no_received: u32,
        jitter: u32,
        last_sr_timestamp: u64,
        delay_since_last_sr: u32,
    ) -> Self {
        Self {
            ssrc,
            fraction_lost,
            cumulative_lost,
            highest_seq_no_received,
            jitter,
            last_sr_timestamp,
            delay_since_last_sr,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(24);
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());
        bytes.push(self.fraction_lost);
        bytes.extend_from_slice(&self.cumulative_lost.to_be_bytes()[1..4]); // 24 bits
        bytes.extend_from_slice(&self.highest_seq_no_received.to_be_bytes());
        bytes.extend_from_slice(&self.jitter.to_be_bytes());
        bytes.extend_from_slice(&(self.last_sr_timestamp as u32).to_be_bytes());
        bytes.extend_from_slice(&self.delay_since_last_sr.to_be_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 24 {
            return Err(RtcpError::InsufficientData(
                "RTCP Report Block requiere al menos 24 bytes".to_string(),
            ));
        }
        let ssrc = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let fraction_lost = bytes[4];
        let cumulative_lost =
            ((bytes[5] as u32) << 16) | ((bytes[6] as u32) << 8) | (bytes[7] as u32);
        let highest_seq_no_received =
            u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let jitter = u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let last_sr_timestamp =
            u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as u64;
        let delay_since_last_sr = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        Ok(Self {
            ssrc,
            fraction_lost,
            cumulative_lost,
            highest_seq_no_received,
            jitter,
            last_sr_timestamp,
            delay_since_last_sr,
        })
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpBye {
    pub fn new(ssrc: u32, reason: Option<String>) -> Self {
        Self { ssrc, reason }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());
        if let Some(reason) = &self.reason {
            let reason_bytes = reason.as_bytes();
            bytes.push(reason_bytes.len() as u8);
            bytes.extend_from_slice(reason_bytes);
        }

        // Padding
        while bytes.len() % 4 != 0 {
            bytes.push(0);
        }

        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 4 {
            return Err(RtcpError::InsufficientData(
                "RTCP BYE requiere suficientes bytes para los SSRC".to_string(),
            ));
        }

        let ssrc = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);

        let mut reason = None;
        if bytes.len() > 4 {
            let reason_length = bytes[4] as usize;
            if bytes.len() < 5 + reason_length {
                return Err(RtcpError::InsufficientData(
                    "RTCP BYE requiere suficientes bytes para la razón".to_string(),
                ));
            }
            let reason_bytes = &bytes[5..5 + reason_length];
            reason = Some(
                String::from_utf8(reason_bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in BYE reason".to_string()))?,
            );
        }
        Ok(Self { ssrc, reason })
    }
}
// ------------------------------------------------------------------------------------------

impl RtcpApp {
    pub fn new(ssrc: u32, name: [u8; 4], data: Vec<u8>) -> Self {
        Self { ssrc, name, data }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());
        bytes.extend_from_slice(&self.name);
        bytes.extend_from_slice(&self.data);
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 8 {
            return Err(RtcpError::InsufficientData(
                "RTCP APP requiere al menos 8 bytes".to_string(),
            ));
        }
        let ssrc = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let name = [bytes[4], bytes[5], bytes[6], bytes[7]];
        let data = bytes[8..].to_vec();
        Ok(Self { ssrc, name, data })
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpSourceDescription {
    pub fn new(chunks: Vec<RtcpSdesChunk>) -> Self {
        Self { chunks }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for chunk in &self.chunks {
            bytes.extend_from_slice(&chunk.to_bytes());
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        let mut chunks = Vec::new();
        let mut offset = 0;
        while offset < bytes.len() {
            let chunk = RtcpSdesChunk::from_bytes(&bytes[offset..])?;
            let chunk_size = chunk.to_bytes().len();
            chunks.push(chunk);
            offset += chunk_size;
        }
        Ok(Self { chunks })
    }
}

impl RtcpSdesChunk {
    pub fn new(ssrc: u32, items: Vec<RtcpSdesItem>) -> Self {
        Self { ssrc, items }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.ssrc.to_be_bytes());
        for item in &self.items {
            let item_type = item.item_type();
            let item_bytes = item.to_bytes();
            bytes.push(item_type);
            bytes.push(item_bytes.len() as u8);
            bytes.extend_from_slice(&item_bytes);
        }
        bytes.push(0); // End of items

        // Padding a 4 bytes
        while bytes.len() % 4 != 0 {
            bytes.push(0);
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        if bytes.len() < 4 {
            return Err(RtcpError::InsufficientData(
                "RTCP SDES Chunk requiere al menos 4 bytes".to_string(),
            ));
        }
        let ssrc = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let mut items = Vec::new();
        let mut offset = 4;
        while offset < bytes.len() && bytes[offset] != 0 {
            let item_type = bytes[offset];
            offset += 1;
            if offset >= bytes.len() {
                return Err(RtcpError::InsufficientData(
                    "RTCP SDES item length byte faltante".to_string(),
                ));
            }
            let item_length = bytes[offset] as usize;
            offset += 1;
            if offset + item_length > bytes.len() {
                return Err(RtcpError::InsufficientData(
                    "RTCP SDES item data incompleto".to_string(),
                ));
            }
            let item_bytes = &bytes[offset..offset + item_length];
            let item = RtcpSdesItem::from_bytes(item_type, item_bytes)?;
            items.push(item);
            offset += item_length;
        }
        Ok(Self { ssrc, items })
    }
}

impl RtcpSdesItem {
    pub fn item_type(&self) -> u8 {
        match self {
            RtcpSdesItem::Cname(_) => 1,
            RtcpSdesItem::Name(_) => 2,
            RtcpSdesItem::Email(_) => 3,
            RtcpSdesItem::Phone(_) => 4,
            RtcpSdesItem::Location(_) => 5,
            RtcpSdesItem::Tool(_) => 6,
            RtcpSdesItem::Note(_) => 7,
            RtcpSdesItem::Priv { .. } => 8,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            RtcpSdesItem::Cname(value)
            | RtcpSdesItem::Name(value)
            | RtcpSdesItem::Email(value)
            | RtcpSdesItem::Phone(value)
            | RtcpSdesItem::Location(value)
            | RtcpSdesItem::Tool(value)
            | RtcpSdesItem::Note(value) => value.as_bytes().to_vec(),
            RtcpSdesItem::Priv { prefix, value } => {
                let mut priv_bytes = Vec::new();
                priv_bytes.extend_from_slice(prefix.as_bytes());
                priv_bytes.push(0); // Null separator
                priv_bytes.extend_from_slice(value.as_bytes());
                priv_bytes
            }
        }
    }

    pub fn from_bytes(item_type: u8, bytes: &[u8]) -> Result<Self, RtcpError> {
        match item_type {
            1 => Ok(RtcpSdesItem::Cname(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in CNAME".to_string()))?,
            )),
            2 => Ok(RtcpSdesItem::Name(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in NAME".to_string()))?,
            )),
            3 => Ok(RtcpSdesItem::Email(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in EMAIL".to_string()))?,
            )),
            4 => Ok(RtcpSdesItem::Phone(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in PHONE".to_string()))?,
            )),
            5 => Ok(RtcpSdesItem::Location(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in LOCATION".to_string()))?,
            )),
            6 => Ok(RtcpSdesItem::Tool(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in TOOL".to_string()))?,
            )),
            7 => Ok(RtcpSdesItem::Note(
                String::from_utf8(bytes.to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in NOTE".to_string()))?,
            )),
            8 => {
                let parts: Vec<&[u8]> = bytes.splitn(2, |&b| b == 0).collect();
                if parts.len() != 2 {
                    return Err(RtcpError::Invalid("Invalid PRIV item format".to_string()));
                }
                let prefix = String::from_utf8(parts[0].to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in PRIV prefix".to_string()))?;
                let value = String::from_utf8(parts[1].to_vec())
                    .map_err(|_| RtcpError::Invalid("Invalid UTF-8 in PRIV value".to_string()))?;
                Ok(RtcpSdesItem::Priv { prefix, value })
            }
            _ => Err(RtcpError::InvalidPacketType),
        }
    }
}

// ------------------------------------------------------------------------------------------

impl RtcpPacket {
    pub fn new(header: RtcpHeader, payload: RtcpPayload) -> Self {
        Self { header, payload }
    }

    pub fn to_bytes(&mut self) -> Vec<u8> {
        let payload_bytes = &self.payload.to_bytes();
        let total_len = payload_bytes.len() + 4; // 4 bytes del header
        let padded_len = (total_len + 3) & !3; // Alinear a 4 bytes
        let length = ((padded_len / 4) - 1) as u16;
        self.header.set_length(length);
        let mut bytes = self.header.to_bytes();
        bytes.extend_from_slice(payload_bytes);
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RtcpError> {
        let header = RtcpHeader::from_bytes(bytes)?;
        let payload_bytes = &bytes[4..];
        let payload = RtcpPayload::from_bytes(header.packet_type, payload_bytes)?;
        Ok(Self { header, payload })
    }

    pub fn ssrc(&self) -> u32 {
        self.payload.ssrc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtcp_header_serialization() {
        let mut header = RtcpHeader::new(2, false, 5, 200);
        header.set_length(1234);
        let bytes = header.to_bytes();
        let parsed_header = RtcpHeader::from_bytes(&bytes).unwrap();
        assert_eq!(header.version, parsed_header.version);
        assert_eq!(header.padding, parsed_header.padding);
        assert_eq!(header.report_count, parsed_header.report_count);
        assert_eq!(header.packet_type, parsed_header.packet_type);
        assert_eq!(header.length, parsed_header.length);
    }

    #[test]
    fn test_rtcp_sender_report_serialization() {
        let report_block = RtcpReportBlock {
            ssrc: 12345,
            fraction_lost: 0,
            cumulative_lost: 0,
            highest_seq_no_received: 54321,
            jitter: 100,
            last_sr_timestamp: 200,
            delay_since_last_sr: 300,
        };
        let sender_report = RtcpSenderReport::new(
            67890,
            0x1234567890ABCDEF,
            11111,
            22222,
            33333,
            vec![report_block],
        );
        let bytes = sender_report.to_bytes();
        let parsed_report = RtcpSenderReport::from_bytes(&bytes).unwrap();
        assert_eq!(sender_report.ssrc, parsed_report.ssrc);
        assert_eq!(sender_report.ntp_timestamp, parsed_report.ntp_timestamp);
        assert_eq!(sender_report.rtp_timestamp, parsed_report.rtp_timestamp);
        assert_eq!(
            sender_report.sender_packet_count,
            parsed_report.sender_packet_count
        );
        assert_eq!(
            sender_report.sender_octet_count,
            parsed_report.sender_octet_count
        );
        assert_eq!(
            sender_report.report_blocks.len(),
            parsed_report.report_blocks.len()
        );
    }

    #[test]
    fn test_rtcp_receiver_report_serialization() {
        let report_block = RtcpReportBlock {
            ssrc: 12345,
            fraction_lost: 0,
            cumulative_lost: 0,
            highest_seq_no_received: 54321,
            jitter: 100,
            last_sr_timestamp: 200,
            delay_since_last_sr: 300,
        };
        let receiver_report = RtcpReceiverReport::new(67890, vec![report_block]);
        let bytes = receiver_report.to_bytes();
        let parsed_report = RtcpReceiverReport::from_bytes(&bytes).unwrap();
        assert_eq!(receiver_report.ssrc, parsed_report.ssrc);
        assert_eq!(
            receiver_report.report_blocks.len(),
            parsed_report.report_blocks.len()
        );
    }

    #[test]
    fn test_rtcp_source_description_serialization() {
        let item = RtcpSdesItem::Cname("test_user".into());
        let chunk = RtcpSdesChunk::new(12345, vec![item]);
        let sdes = RtcpSourceDescription::new(vec![chunk]);
        let bytes = sdes.to_bytes();
        let parsed_sdes = RtcpSourceDescription::from_bytes(&bytes).unwrap();
        assert_eq!(sdes.chunks.len(), parsed_sdes.chunks.len());
        assert_eq!(
            sdes.chunks[0].items.len(),
            parsed_sdes.chunks[0].items.len()
        );
        assert_eq!(sdes.chunks[0].items[0], parsed_sdes.chunks[0].items[0]);
    }

    #[test]
    fn test_rtcp_bye_serialization() {
        let bye = RtcpBye::new(1000000, Some("shutdown".into()));
        let bytes = bye.to_bytes();
        let parsed_bye = RtcpBye::from_bytes(&bytes).unwrap();
        assert_eq!(bye.ssrc, parsed_bye.ssrc);
        assert_eq!(bye.reason, parsed_bye.reason);
    }

    #[test]
    fn test_rtcp_packet_bye_serialization() {
        let bye = RtcpBye::new(1, Some("shutdown".into()));
        let mut header = RtcpHeader::new(2, false, 32, 203);
        header.set_length(9);
        let mut packet = RtcpPacket::new(header, RtcpPayload::Bye(bye));
        let bytes = packet.to_bytes();
        let mut parsed_packet = RtcpPacket::from_bytes(&bytes).unwrap();
        assert_eq!(packet.header.version, parsed_packet.header.version);
        assert_eq!(packet.header.packet_type, parsed_packet.header.packet_type);
        assert_eq!(packet.header.length, parsed_packet.header.length);
        assert_eq!(packet.payload, parsed_packet.payload);
        assert_eq!(packet.to_bytes(), parsed_packet.to_bytes());
    }

    #[test]
    fn test_rtcp_report_block_serialization() {
        let report_block = RtcpReportBlock {
            ssrc: 12345,
            fraction_lost: 0,
            cumulative_lost: 0,
            highest_seq_no_received: 54321,
            jitter: 100,
            last_sr_timestamp: 200,
            delay_since_last_sr: 300,
        };
        let bytes = report_block.to_bytes();
        let parsed_block = RtcpReportBlock::from_bytes(&bytes).unwrap();
        assert_eq!(report_block.ssrc, parsed_block.ssrc);
        assert_eq!(report_block.fraction_lost, parsed_block.fraction_lost);
        assert_eq!(report_block.cumulative_lost, parsed_block.cumulative_lost);
        assert_eq!(
            report_block.highest_seq_no_received,
            parsed_block.highest_seq_no_received
        );
        assert_eq!(report_block.jitter, parsed_block.jitter);
        assert_eq!(
            report_block.last_sr_timestamp,
            parsed_block.last_sr_timestamp
        );
        assert_eq!(
            report_block.delay_since_last_sr,
            parsed_block.delay_since_last_sr
        );
    }

    #[test]
    fn test_rtcp_app_serialization() {
        let app = RtcpApp::new(12345, *b"TEST", vec![1, 2, 3, 4, 5]);
        let bytes = app.to_bytes();
        let parsed_app = RtcpApp::from_bytes(&bytes).unwrap();
        assert_eq!(app.ssrc, parsed_app.ssrc);
        assert_eq!(app.name, parsed_app.name);
        assert_eq!(app.data, parsed_app.data);
    }

    #[test]
    fn test_rtcp_packet_serialization() {
        let report_block = RtcpReportBlock {
            ssrc: 12345,
            fraction_lost: 0,
            cumulative_lost: 0,
            highest_seq_no_received: 54321,
            jitter: 100,
            last_sr_timestamp: 200,
            delay_since_last_sr: 300,
        };
        let sender_report = RtcpSenderReport::new(
            67890,
            0x1234567890ABCDEF,
            11111,
            22222,
            33333,
            vec![report_block],
        );
        let mut header = RtcpHeader::new(2, false, 1, 200);
        header.set_length(12);
        let mut packet = RtcpPacket::new(header, RtcpPayload::SenderReport(sender_report));
        let bytes = packet.to_bytes();
        let mut parsed_packet = RtcpPacket::from_bytes(&bytes).unwrap();
        assert_eq!(packet.header.version, parsed_packet.header.version);
        assert_eq!(packet.header.packet_type, parsed_packet.header.packet_type);
        assert_eq!(packet.header.length, parsed_packet.header.length);
        assert_eq!(packet.payload, parsed_packet.payload);
        assert_eq!(packet.to_bytes(), parsed_packet.to_bytes());
    }
}
