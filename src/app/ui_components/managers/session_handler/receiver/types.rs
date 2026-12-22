use crate::components::rtcp::packet::*;
/// Eventos generados por el receptor de la sesión al procesar paquetes RTP/RTCP.
/// Estos eventos son utilizados para comunicar el estado y los datos recibidos a otros componentes del receiver.
///
#[derive(Debug)]
pub enum SessionReceiverEvent {
    RtpVideo {
        frames: Vec<Vec<u8>>,
        timestamp: u32,
    },
    RtpAudio {
        frames: Vec<Vec<u8>>,
        timestamp: u32,
    },
    RtcpSRVideo,
    RtcpSRAudio,
    RtcpRR(RtcpReceiverReport),
    RtcpSDES(RtcpSourceDescription),
    RtcpBYE(RtcpBye),
    RtcpAPP(RtcpApp),
    DtlsPacket(Vec<u8>),
    SocketDisconnected,
    None,
    Error(String),
}
