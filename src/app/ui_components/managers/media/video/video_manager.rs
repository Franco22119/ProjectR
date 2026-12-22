use crate::app::ui_components::managers::media::video::capture::CaptureThread;
use crate::app::ui_components::managers::media::video::decoder::{DecoderBuffer, DecoderThread};
use crate::app::ui_components::managers::media::video::encoder::{EncoderBuffer, EncoderThread};
use crate::app::ui_components::managers::media::video::errors::VideoManagerError;
use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::config::{DecoderConfig, EncoderConfig};
use crate::log::prelude::*;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, mpsc::Sender};

/// Manager encargado de manejar la captura, codificación y decodificación de video.
/// Contiene los hilos necesarios para cada tarea y los buffers compartidos.
/// También maneja la comunicación con el resto de la aplicación a través de eventos de video.
pub struct VideoManager {
    decoder_buffer: Arc<DecoderBuffer>,
    encoder_buffer: Arc<EncoderBuffer>,

    log: Sender<LogMessage>,
    video_tx: Sender<MediaEvent>,
    cam_config: EncoderConfig,
    decoder_config: DecoderConfig,

    cam_thread: Option<CaptureThread>,
    encoder_thread: Option<EncoderThread>,
    decoder_thread: Option<DecoderThread>,
}

impl VideoManager {
    /// Crea un nuevo VideoManager con las configuraciones dadas y los canales de comunicación.
    /// # Argumentos
    /// * `cam_config` - Configuración del encoder de video.
    /// * `decoder_config` - Configuración del decoder de video.
    /// * `log` - Canal para enviar mensajes de log.
    /// * `video_event_tx` - Canal para enviar eventos de video.
    /// * `encoder_buffer` - Buffer compartido para la codificación de video.
    /// * `decoder_buffer` - Buffer compartido para la decodificación de video.
    ///
    pub fn new(
        cam_config: &EncoderConfig,
        decoder_config: &DecoderConfig,
        log: Sender<LogMessage>,
        video_event_tx: Sender<MediaEvent>,
        encoder_buffer: Arc<EncoderBuffer>,
        decoder_buffer: Arc<DecoderBuffer>,
    ) -> Self {
        Self {
            decoder_buffer,
            encoder_buffer,
            log,
            video_tx: video_event_tx,
            cam_config: cam_config.clone(),
            decoder_config: decoder_config.clone(),
            cam_thread: None,
            encoder_thread: None,
            decoder_thread: None,
        }
    }

    /// Inicia los hilos de captura, codificación y decodificación de video.
    /// # Argumentos
    /// * `notify_decoder` - Canal para notificar al hilo de decodificación.
    /// * `notify_encoder` - Canal para notificar al hilo de codificación.
    /// # Errores
    /// Devuelve un `VideoManagerError` si ocurre algún error al iniciar los hilos.
    ///
    pub fn start_video(
        &mut self,
        notify_decoder: Receiver<()>,
        notify_encoder: Receiver<()>,
    ) -> Result<(), VideoManagerError> {
        let video_event = self.video_tx.clone();
        let log = self.log.clone();

        let cam_thread = CaptureThread::new_and_capture(&self.cam_config, video_event, log)?;
        self.cam_thread = Some(cam_thread);

        let encoder_thread = EncoderThread::new(
            self.encoder_buffer.clone(),
            self.video_tx.clone(),
            self.log.clone(),
            self.cam_config.clone(),
            notify_encoder,
        );
        self.encoder_thread = Some(encoder_thread);

        let decoder_thread = DecoderThread::new(
            self.decoder_buffer.clone(),
            self.video_tx.clone(),
            self.log.clone(),
            notify_decoder,
            self.decoder_config.clone(),
        );
        self.decoder_thread = Some(decoder_thread);

        Ok(())
    }

    /// Apaga los hilos de captura, codificación y decodificación de video.
    /// Puede tardar en completarse ya que cada thread hace su propio apagado con Join.
    pub fn shutdown_video(&mut self) {
        if let Some(capture) = &mut self.cam_thread.take() {
            capture.shutdown();
        }
        if let Some(encoder) = &mut self.encoder_thread.take() {
            encoder.shutdown();
        }
        if let Some(decoder) = &mut self.decoder_thread.take() {
            decoder.shutdown();
        }

        log_info(&self.log, "[VIDEO] VideoManager se está apagando.");
    }
}
