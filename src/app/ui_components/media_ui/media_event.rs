use crate::app::ui_components::main_ui::events::Event;
use crate::app::ui_components::managers::media::audio::decoder::AudioDecoderBuffer;
use crate::app::ui_components::managers::media::audio::encoder::AudioEncoderBuffer;
use crate::app::ui_components::managers::media::video::decoder::DecoderBuffer;
use crate::app::ui_components::managers::media::video::encoder::EncoderBuffer;
use crate::app::ui_components::managers::session_handler::sender::SenderCommand;
use crate::app::ui_components::media_ui::errors::VideoPipelineError;
use crate::{
    app::ui_components::media_ui::media_state::{AudioBuffer, FrameBuffer},
    components::rtcp::packet::RtcpReportBlock,
};
use std::sync::{
    Arc,
    mpsc::{Receiver, Sender, channel},
};
use std::thread::{self, JoinHandle};

/// Eventos que maneja el pipeline de video
#[derive(Debug)]
pub enum MediaEvent {
    // Capture Worker -> UI
    VideoLocalFrame(FrameBuffer),
    // Capture Worker -> Encoder Worker
    FrameToEncode(FrameBuffer),
    AudioToEncode(AudioBuffer),
    // Encoder Worker -> Sender Worker
    FrameToSend(Vec<Vec<u8>>),
    AudioToSend(Vec<Vec<u8>>),
    // Receiver Worker -> UI
    FrameToDecode(Vec<u8>, u32),
    AudioToDecode(Vec<u8>, u32),
    // Decoder Worker -> UI
    VideoRemoteFrame(FrameBuffer, u32),
    AudioRemoteFrame(AudioBuffer, u32),
    // RTCP Principales
    SendSRVideo(RtcpReportBlock),
    SendRRVideo(RtcpReportBlock),
    SendSRAudio(RtcpReportBlock),
    SendRRAudio(RtcpReportBlock),
    SendBYE(String),
    // Actualizar stats del sender
    UpdateFeedback(RtcpReportBlock),
    UpdateCname(String),
    // Reporte de stats
    StatsReport(String),
    // Apagado
    Shutdown,
}

/// Pipeline de video que maneja la comunicación entre Session, Video y UI
pub struct MediaPipeline {
    tx: Sender<MediaEvent>,
    rx: Option<Receiver<MediaEvent>>,
    join_handle: Option<JoinHandle<()>>,
}

impl Default for MediaPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaPipeline {
    /// Crea un nuevo pipeline de video con canales de comunicación internos.
    pub fn new() -> Self {
        let (tx, rx) = channel::<MediaEvent>();
        Self {
            tx,
            rx: Some(rx),
            join_handle: None,
        }
    }
    /// Inicia el pipeline de video en un hilo separado y conecta los buffers y canales necesarios.
    #[allow(clippy::too_many_arguments)]
    pub fn start_and_connect(
        &mut self,
        encoder_buffer: Arc<EncoderBuffer>,
        decoder_buffer: Arc<DecoderBuffer>,
        audio_encoder: Arc<AudioEncoderBuffer>,
        audio_decoder: Arc<AudioDecoderBuffer>,
        main_tx: Sender<Event>,
        session_sender_tx: Sender<SenderCommand>,
        audio_out_tx: Option<Sender<Vec<f32>>>,
    ) -> Result<(), VideoPipelineError> {
        let rx = self
            .rx
            .take()
            .ok_or(VideoPipelineError::VideoRxNotAvailable)?;
        self.join_handle = Some(thread::spawn(move || {
            Self::run(
                rx,
                encoder_buffer,
                decoder_buffer,
                audio_encoder,
                audio_decoder,
                main_tx,
                session_sender_tx,
                audio_out_tx,
            );
        }));
        Ok(())
    }

    /// Bucle principal del pipeline de video que procesa los eventos recibidos.
    #[allow(clippy::too_many_arguments)]
    fn run(
        rx: Receiver<MediaEvent>,
        encoder_buffer: Arc<EncoderBuffer>,
        decoder_buffer: Arc<DecoderBuffer>,
        audio_encoder: Arc<AudioEncoderBuffer>,
        audio_decoder: Arc<AudioDecoderBuffer>,
        main_tx: Sender<Event>,
        session_sender_tx: Sender<SenderCommand>,
        audio_out_tx: Option<Sender<Vec<f32>>>,
    ) {
        while let Ok(event) = rx.recv() {
            match event {
                MediaEvent::VideoLocalFrame(frame) => {
                    let _ = main_tx.send(Event::LocalFrame(frame));
                }
                MediaEvent::VideoRemoteFrame(frame, timestamp) => {
                    let _ = main_tx.send(Event::RemoteFrame(frame, timestamp));
                }
                MediaEvent::AudioRemoteFrame(frame, timestamp) => {
                    // Enviar audio decodificado directo al reproductor CPAL para no bloquearse con el hilo de UI
                    if let Some(tx) = &audio_out_tx {
                        let _ = tx.send(frame.data);
                    } else {
                        let _ = main_tx.send(Event::AudioFrame(frame, timestamp));
                    }
                }
                MediaEvent::FrameToEncode(frame) => {
                    let _ = encoder_buffer.push(frame);
                }
                MediaEvent::AudioToEncode(frame) => {
                    let _ = audio_encoder.push(frame);
                }
                MediaEvent::FrameToDecode(nalu, ts) => {
                    let _ = decoder_buffer.push(nalu, ts);
                }
                MediaEvent::AudioToDecode(data, ts) => {
                    let _ = audio_decoder.push(data, ts);
                }
                MediaEvent::FrameToSend(frames) => {
                    let _ = session_sender_tx.send(SenderCommand::SendFrames(frames));
                }
                MediaEvent::AudioToSend(frames) => {
                    let _ = session_sender_tx.send(SenderCommand::SendAudioFrames(frames));
                }
                MediaEvent::SendSRVideo(report) => {
                    let _ = session_sender_tx.send(SenderCommand::SendSRVideo(report));
                }
                MediaEvent::SendRRVideo(report) => {
                    let _ = session_sender_tx.send(SenderCommand::SendRRVideo(report));
                }
                MediaEvent::SendSRAudio(report) => {
                    let _ = session_sender_tx.send(SenderCommand::SendSRAudio(report));
                }
                MediaEvent::SendRRAudio(report) => {
                    let _ = session_sender_tx.send(SenderCommand::SendRRAudio(report));
                }
                MediaEvent::SendBYE(reason) => {
                    let _ = session_sender_tx.send(SenderCommand::SendBye(Some(reason)));
                }
                MediaEvent::UpdateFeedback(report) => {
                    let _ = session_sender_tx.send(SenderCommand::ReceiverFeedback(report));
                }
                MediaEvent::UpdateCname(cname) => {
                    let _ = session_sender_tx.send(SenderCommand::UpdateCname(cname));
                }
                MediaEvent::StatsReport(r) => {
                    let _ = main_tx.send(Event::StatsReport(r));
                }
                MediaEvent::Shutdown => {
                    break;
                }
            }
        }
    }

    /// Obtiene el canal de envío para enviar eventos al pipeline de video.
    pub fn sender(&self) -> Sender<MediaEvent> {
        self.tx.clone()
    }

    /// Apaga el pipeline de video enviando un evento de apagado y esperando a que el hilo termine.
    pub fn shutdown(mut self) -> Result<(), VideoPipelineError> {
        let _ = self.tx.send(MediaEvent::Shutdown);
        let _ = self
            .join_handle
            .take()
            .ok_or(VideoPipelineError::ThreadTaken)?
            .join();
        Ok(())
    }
}
