// Modulo para manejar el payload especifico del H.264 en RTP. De acuerdo al estandar RFC 6184.

use crate::components::rtp::errors::RtpPayloadError;
use crate::log::prelude::*;
use std::sync::mpsc::Sender;

#[derive(Debug)]
pub struct H264Payload {
    pub max_packet_size: usize,
    log: Sender<LogMessage>,
}

impl H264Payload {
    pub fn new(max_packet_size: usize, log: Sender<LogMessage>) -> Result<Self, RtpPayloadError> {
        // Ajustar el tamaño maximo de paquete para considerar headers RTP, FU-A y overhead SRTP.
        let overhead = 2 + 12 + 16;
        if max_packet_size <= overhead + 2 {
            return Err(RtpPayloadError::InvalidPacketSize);
        }
        let max_packet_size = max_packet_size - overhead;

        Ok(H264Payload {
            max_packet_size,
            log,
        })
    }

    /// # Descripcion
    ///
    /// Fragmenta un NALU H.264 en Single NALU (Caso 1) o Fragmentation Units (FU-A, Caso 2) segun el tamaño maximo de paquete.
    ///
    /// El caso 1 se usa cuando el NALU es menor o igual al tamaño maximo de paquete. Obtenido de la configuracion RTP.
    ///
    /// El caso 2 se usa cuando el NALU es mayor al tamaño maximo de paquete y se fragmenta en multiples paquetes.
    ///
    /// Cada fragmento FU-A incluye un indicador FU y un header FU que indican el inicio, fin y tipo de NALU.
    ///
    /// Para mas detalles, ver RFC 6184, Seccion 5.8.
    ///
    /// # Argumentos
    /// * `nalu`: El NALU H.264 a fragmentar.
    /// # Retorno
    /// Un vector de vectores de bytes, donde cada vector interno representa un paquete RTP con el payload.
    pub fn fragment_nalu(&self, nalu: &[u8]) -> Result<Vec<Vec<u8>>, RtpPayloadError> {
        if nalu.is_empty() {
            return Ok(Vec::new());
        }
        let nalu_size = nalu.len();
        let mut packets = Vec::new();

        if nalu_size <= self.max_packet_size {
            // Caso 1: Single NALU
            packets.push(nalu.to_vec());
        } else {
            // Caso 2: Fragmentation Units (FU-A)
            let nalu_header = nalu[0];
            let fu_indicator = (nalu_header & 0xE0) | 28; // FU-A NAL unit type es 28
            let nalu_type = nalu_header & 0x1F;

            let mut offset = 1; // Skip the original NALU header
            while offset < nalu_size {
                let remaining = nalu_size - offset;
                let fragment_size = if remaining + 2 > self.max_packet_size {
                    self.max_packet_size - 2
                } else {
                    remaining
                };

                let start = offset == 1;
                let end = remaining <= fragment_size;

                // Construir el FU header usando bits de start, end y el tipo de NALU,
                // estos se obtienen al hacer mascaras sobre el byte del header original.
                let fu_header =
                    (if start { 0x80 } else { 0x00 }) | (if end { 0x40 } else { 0x00 }) | nalu_type;

                let mut packet = Vec::with_capacity(fragment_size + 2);
                packet.push(fu_indicator);
                packet.push(fu_header);
                packet.extend_from_slice(&nalu[offset..offset + fragment_size]);
                packets.push(packet);

                offset += fragment_size;
            }
        }
        log_debug(
            &self.log,
            &format!(
                "Fragmentado NALU de tamaño {} en {} paquetes",
                nalu_size,
                packets.len()
            ),
        );
        Ok(packets)
    }
}

/// Separa un bitstream H.264 Annex-B en NALUs crudos (sin start codes `00 00 01` / `00 00 00 01`).
/// Si el slice no contiene start codes, lo devuelve íntegro como un único NALU.
pub fn split_annex_b_nalus(bitstream: &[u8]) -> Vec<&[u8]> {
    let mut nalus = Vec::new();
    let len = bitstream.len();
    let mut i = 0;
    let mut nalu_start: Option<usize> = None;

    while i + 3 <= len {
        let start_code_len = if i + 4 <= len
            && bitstream[i] == 0
            && bitstream[i + 1] == 0
            && bitstream[i + 2] == 0
            && bitstream[i + 3] == 1
        {
            4
        } else if bitstream[i] == 0 && bitstream[i + 1] == 0 && bitstream[i + 2] == 1 {
            3
        } else {
            0
        };

        if start_code_len > 0 {
            if let Some(start) = nalu_start
                && i > start
            {
                nalus.push(&bitstream[start..i]);
            }
            i += start_code_len;
            nalu_start = Some(i);
        } else {
            i += 1;
        }
    }

    if let Some(start) = nalu_start {
        if start < len {
            nalus.push(&bitstream[start..]);
        }
    } else if !bitstream.is_empty() {
        nalus.push(bitstream);
    }

    nalus
}

/// Compara números de secuencia RTP de 16 bits manejando wrap-around (65535 -> 0).
pub fn sort_fua_fragments(packets: &mut [(u16, Vec<u8>)]) {
    if packets.len() <= 1 {
        return;
    }
    let anchor = packets
        .iter()
        .find(|(_, p)| p.len() >= 2 && (p[1] & 0x80) != 0)
        .map(|(seq, _)| *seq)
        .unwrap_or(packets[0].0);
    packets.sort_by_key(|&(seq, _)| seq.wrapping_sub(anchor));
}

/// Rearma los fragmentos FU-A en el NALU original.
pub fn rearmar_fragmentos_fua(packets: &[(u16, Vec<u8>)]) -> Result<Vec<u8>, RtpPayloadError> {
    if packets.is_empty() {
        return Err(RtpPayloadError::EmptyFragmentList);
    }
    let mut ordenar_packets: Vec<(u16, Vec<u8>)> = packets
        .iter()
        .filter(|(_, p)| p.len() >= 2)
        .cloned()
        .collect();
    if ordenar_packets.is_empty() {
        return Err(RtpPayloadError::EmptyFragmentList);
    }
    sort_fua_fragments(&mut ordenar_packets);
    let mut nalu_reconstruido = Vec::new();

    // Reconstruir el header original del NALU a partir del primer fragmento FU-A
    let fu_indicator = ordenar_packets[0].1[0]; // F y NRI
    let fu_header = ordenar_packets[0].1[1]; // Tipo de NALU y bits de start/end
    let f_bit = fu_indicator & 0x80; // Bit F
    let nri_bit = fu_indicator & 0x60; // Bits NRI
    let nalu_type = fu_header & 0x1F; // Tipo de NALU original

    // Construir el header del NALU original
    let nalu_header = f_bit | nri_bit | nalu_type;
    nalu_reconstruido.push(nalu_header);

    for (_, packet) in ordenar_packets {
        if packet.len() > 2 {
            nalu_reconstruido.extend_from_slice(&packet[2..]);
        }
    }

    Ok(nalu_reconstruido)
}

#[cfg(test)]
mod tests {

    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn test_fragment_nalu_fua() {
        let nalu = vec![0x65; 150];
        let (logger_tx, _logger_rx) = channel();
        let h264_payload = H264Payload::new(50, logger_tx).unwrap();
        // El tamaño real de los paquetes es de 50 - 2 - 12 - 16 = 20 bytes de payload
        println!("Max packet size ajustado: {}", h264_payload.max_packet_size);
        let packets = h264_payload.fragment_nalu(&nalu).unwrap();
        // Por lo tanto, el NALU de 150 bytes se fragmenta en 9 paquetes FU-A, ya que cada paquete lleva 20 bytes de payload
        // y consideramos todos los indicadores y headers que se le suman.
        assert_eq!(packets.len(), 9);
    }

    #[test]
    fn test_fragment_nalu_single() {
        let nalu = vec![0x65; 20];
        let (logger_tx, _logger_rx) = channel();
        let h264_payload = H264Payload::new(50, logger_tx).unwrap();
        let packets = h264_payload.fragment_nalu(&nalu).unwrap();
        // Deberia ser un solo paquete ya que el NALU es menor al maximo
        assert_eq!(packets.len(), 1);
    }

    #[test]
    fn test_fragment_nalu_exact_size() {
        let nalu = vec![0x65; 20];
        // El tamaño real de los paquetes es de 50 - 2 - 12 - 16 = 20 bytes de payload
        let (logger_tx, _logger_rx) = channel();
        let h264_payload = H264Payload::new(50, logger_tx).unwrap();
        let packets = h264_payload.fragment_nalu(&nalu).unwrap();
        // Deberia ser un solo paquete ya que el NALU es igual al maximo
        assert_eq!(packets.len(), 1);
    }

    // Test para verificar los bits de start y end en los headers FU
    #[test]
    fn test_fu_header_bits() {
        let nalu = vec![0x65; 120];
        let (logger_tx, _logger_rx) = channel();
        let h264_payload = H264Payload::new(80, logger_tx).unwrap();
        let packets = h264_payload.fragment_nalu(&nalu).unwrap();

        // Verificar los bits de start y end en los headers FU
        for (i, packet) in packets.iter().enumerate() {
            let fu_header = packet[1];
            let is_start = (fu_header & 0x80) != 0;
            let is_end = (fu_header & 0x40) != 0;

            if i == 0 {
                assert!(is_start);
                assert!(!is_end);
            } else if i == packets.len() - 1 {
                assert!(!is_start);
                assert!(is_end);
            } else {
                assert!(!is_start);
                assert!(!is_end);
            }
        }
    }

    // Test para verificar que se pueda rearmar el NALU original a partir de los fragmentos FU-A
    #[test]
    fn test_rearmar_fragmentos() {
        let nalu = vec![0x65; 50];
        let (logger_tx, _logger_rx) = channel();
        let h264_payload = H264Payload::new(50, logger_tx).unwrap();

        let packets = h264_payload.fragment_nalu(&nalu).unwrap();
        let packets_with_seq: Vec<(u16, Vec<u8>)> = packets
            .into_iter()
            .enumerate()
            .map(|(i, pkt)| (i as u16, pkt))
            .collect();
        let nalu_reconstruido = rearmar_fragmentos_fua(&packets_with_seq).unwrap();
        assert_eq!(nalu, nalu_reconstruido);
    }
}
