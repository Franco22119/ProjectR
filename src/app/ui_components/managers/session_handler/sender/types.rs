use crate::components::rtcp::packet::RtcpReportBlock;
/// Comandos que el SenderWorker puede recibir para realizar acciones específicas.
#[derive(Debug)]
pub enum SenderCommand {
    // Video Stream
    SendFrames(Vec<Vec<u8>>),
    SendSRVideo(RtcpReportBlock),
    SendRRVideo(RtcpReportBlock),
    SendSdes,
    SendBye(Option<String>),
    SendApp([u8; 4], Vec<u8>),
    UpdateCname(String),
    ReceiverFeedback(RtcpReportBlock),

    // Audio Stream
    SendAudioFrames(Vec<Vec<u8>>),
    SendSRAudio(RtcpReportBlock),
    SendRRAudio(RtcpReportBlock),

    Shutdown,
}
