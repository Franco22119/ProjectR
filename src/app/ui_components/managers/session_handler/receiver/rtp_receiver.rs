use crate::components::rtp::errors::RtpReceiverError;
use crate::components::rtp::packet::RtpPacket;
use crate::components::rtp::payload_h264::{rearmar_fragmentos_fua, sort_fua_fragments};
use crate::config::RtpConfig;
use crate::log::prelude::*;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Entrada para almacenar fragmentos FU-A junto con su tiempo de recepción.
#[derive(Debug)]
struct PacketEntry {
    fragmentos: Vec<(u16, Vec<u8>)>, // sequence_number, payload
    tiempo_recibido: Instant,
}

/// Receptor RTP para recibir y reensamblar NALUs H.264.
#[derive(Debug)]
pub struct RtpReceiver {
    fragmentos: HashMap<u32, PacketEntry>, // timestamp -> (sequence_number, payload)
    timeout: Duration,
    logger: Sender<LogMessage>,
    config: RtpConfig,
}

impl RtpReceiver {
    /// Crea un nuevo RtpReceiver con el socket UDP proporcionado y el buffer del tamaño configurado.
    ///
    /// # Argumentos
    /// * `listener`: Un UdpSocket ya vinculado y listo para recibir datos.
    ///
    /// # Retorno
    /// * `Result<RtpReceiver, RtpReceiverError>`: Devuelve una instancia de RtpReceiver si la creación fue exitosa, o un error de tipo RtpReceiverError en caso contrario.
    ///
    pub fn new(logger: Sender<LogMessage>, config: &RtpConfig) -> Result<Self, RtpReceiverError> {
        Ok(Self {
            fragmentos: HashMap::new(),
            timeout: config.hash_receiver_timeout,
            logger,
            config: config.clone(),
        })
    }

    /// Recibe paquetes RTP de audio y devuelve los frames completos.
    pub fn procesar_audio_packet(
        &mut self,
        packet: RtpPacket,
    ) -> Result<Vec<Vec<u8>>, RtpReceiverError> {
        if packet.payload.is_empty() {
            log_error(&self.logger, "Paquete RTP descartado por Payload Vacio");
            return Ok(Vec::new()); // Si el payload está vacío, retornamos una lista vacía
        }
        Ok(vec![packet.payload])
    }

    /// Recibe paquetes RTP y devuelve los NALUs completos reensamblados si es necesario.
    pub fn procesar_video_packet(
        &mut self,
        packet: RtpPacket,
    ) -> Result<Vec<Vec<u8>>, RtpReceiverError> {
        if packet.payload.is_empty() {
            log_error(&self.logger, "Paquete RTP descartado por Payload Vacio");
            return Ok(Vec::new()); // Si el payload está vacío, retornamos una lista vacía
        }
        self.log_nalu_info(&packet);
        let now = Instant::now();
        self.limpiar_fragmentos_viejos();
        self.procesar_fragmento_fu_a(packet, now)
    }

    /// Registra información del NALU recibido en el logger.
    fn log_nalu_info(&self, packet: &RtpPacket) {
        let nalu_type = packet.payload[0] & 0x1F;
        log_debug(
            &self.logger,
            &format!(
                "Recibido paquete RTP: Seq={}, Timestamp={}, NALU Type={}",
                packet.header.sequence_number, packet.header.timestamp, nalu_type
            ),
        );
    }

    /// Elimina fragmentos FU-A que han excedido el timeout configurado.
    fn limpiar_fragmentos_viejos(&mut self) {
        let now = Instant::now();
        self.fragmentos
            .retain(|_, entry| now.duration_since(entry.tiempo_recibido) < self.timeout);
    }

    /// Procesa un fragmento FU-A y reensambla NALUs completos si es necesario.
    fn procesar_fragmento_fu_a(
        &mut self,
        packet: RtpPacket,
        now: Instant,
    ) -> Result<Vec<Vec<u8>>, RtpReceiverError> {
        let payload = &packet.payload;
        let nalu_type = payload[0] & 0x1F;
        let mut frames = Vec::new();

        if nalu_type == 28 {
            // Fragmento FU-A: validar longitud mínima antes de indexar payload[1]
            if payload.len() < 2 {
                log_error(
                    &self.logger,
                    "Paquete FU-A descartado por longitud insuficiente (<2 bytes)",
                );
                return Ok(frames);
            }
            let fu_header = payload[1];
            let start = (fu_header & 0x80) != 0;
            let end = (fu_header & 0x40) != 0;

            let entry = self
                .fragmentos
                .entry(packet.header.timestamp)
                .or_insert_with(|| PacketEntry {
                    fragmentos: Vec::new(),
                    tiempo_recibido: now,
                });

            if !entry.fragmentos.is_empty() || start {
                entry
                    .fragmentos
                    .push((packet.header.sequence_number, payload.to_vec()));
                entry.tiempo_recibido = now;

                if end {
                    sort_fua_fragments(&mut entry.fragmentos);
                    let nalu = rearmar_fragmentos_fua(&entry.fragmentos)?;
                    self.fragmentos.remove(&packet.header.timestamp);
                    frames.push(nalu);
                }
            } else {
                // Fragmento inválido sin inicio previo
                log_error(
                    &self.logger,
                    &format!(
                        "Descartado fragmento FU-A sin inicio previo: Seq={}, Timestamp={}",
                        packet.header.sequence_number, packet.header.timestamp
                    ),
                );
            }
        } else {
            // NALU completo en un solo paquete
            frames.push(payload.to_vec());
        }
        Ok(frames)
    }

    pub fn is_rtp_video(&self, packet: &RtpPacket) -> bool {
        packet.header.payload_type == self.config.h264_payload_type
    }

    pub fn is_rtp_audio(&self, packet: &RtpPacket) -> bool {
        packet.header.payload_type == self.config.opus_payload_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_rtp_receiver_single_nalu() {
        let (tx, _rx) = mpsc::channel();
        let mut receiver = RtpReceiver::new(tx, &RtpConfig::default()).unwrap();

        // Paquete RTP con NALU completo
        let nalu_payload = vec![0x65, 0x88, 0x84, 0x21]; // NALU tipo 5 (IDR)
        let fake_packet = RtpPacket::new_for_h264(
            1,    // sequence_number
            1234, // timestamp
            9999, // ssrc
            nalu_payload.clone(),
            true,
            &RtpConfig::default(),
        )
        .unwrap();

        let result = receiver.procesar_video_packet(fake_packet);
        assert!(result.is_ok());
        let frames = result.unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0], nalu_payload);
    }

    #[test]
    fn test_rtp_receiver_reesamblar_fua() {
        let (tx, _rx) = mpsc::channel();
        let test_config = RtpConfig::default();
        let mut receiver = RtpReceiver::new(tx, &test_config).unwrap();

        // Fragmento FU-A de inicio
        let fua_start = vec![
            0x7C, // FU-A indicator
            0x85, // FU header (Start bit set)
            0xAA, 0xBB, 0xCC,
        ];
        let pk1 = RtpPacket::new_for_h264(1, 7777, 8888, fua_start, false, &test_config).unwrap();

        // Fragmento FU-A intermedio
        let fua_middle = vec![
            0x7C, // FU-A indicator
            0x05, // FU header
            0xDD, 0xEE, 0xFF,
        ];
        let pk2 = RtpPacket::new_for_h264(2, 7777, 8888, fua_middle, false, &test_config).unwrap();

        // Fragmento FU-A de fin
        let fua_end = vec![
            0x7C, // FU-A indicator
            0x45, // FU header (End bit set)
            0x11, 0x22, 0x33,
        ];
        let pk3 = RtpPacket::new_for_h264(3, 7777, 8888, fua_end, true, &test_config).unwrap();

        // Procesar los fragmentos
        let res1 = receiver.procesar_video_packet(pk1);
        assert!(res1.is_ok());
        assert!(res1.unwrap().is_empty());

        let res2 = receiver.procesar_video_packet(pk2);
        assert!(res2.is_ok());
        assert!(res2.unwrap().is_empty());

        let res3 = receiver.procesar_video_packet(pk3);
        assert!(res3.is_ok());
        let frames = res3.unwrap();
        assert_eq!(frames.len(), 1);

        // Verificar el NALU reensamblado
        let expected_nalu = vec![
            0x65, // NALU header (reconstruido)
            0xAA, 0xBB, 0xCC, // Payload del primer fragmento
            0xDD, 0xEE, 0xFF, // Payload del segundo fragmento
            0x11, 0x22, 0x33, // Payload del tercer fragmento
        ];
        assert_eq!(frames[0], expected_nalu);
    }

    #[test]
    fn test_rtp_receiver_timeout_fragmentos() {
        let (tx, _rx) = mpsc::channel();
        let test_config = RtpConfig::default();
        let mut receiver = RtpReceiver::new(tx, &test_config).unwrap();

        // Fragmento FU-A de inicio
        let fua_start = vec![
            0x7C, // FU-A indicator
            0x85, // FU header (Start bit set)
            0xAA, 0xBB, 0xCC,
        ];
        let pk1 = RtpPacket::new_for_h264(1, 7777, 8888, fua_start, false, &test_config).unwrap();

        // Procesar el primer fragmento
        let res1 = receiver.procesar_video_packet(pk1);
        assert!(res1.is_ok());
        assert!(res1.unwrap().is_empty());

        // Esperar más tiempo que el timeout configurado
        thread::sleep(receiver.timeout + Duration::from_millis(100));

        // Fragmento FU-A de fin (debería ser descartado por timeout)
        let fua_end = vec![
            0x7C, // FU-A indicator
            0x45, // FU header (End bit set)
            0x11, 0x22, 0x33,
        ];
        let pk2 = RtpPacket::new_for_h264(2, 7777, 8888, fua_end, true, &test_config).unwrap();

        // Procesar el segundo fragmento
        let res2 = receiver.procesar_video_packet(pk2);
        assert!(res2.is_ok());
        let frames = res2.unwrap();
        assert!(frames.is_empty()); // No se debe reensamblar ningún NALU
    }
}
