use crate::app::ui_components::managers::media::audio::capture::AudioCaptureThread;
use crate::app::ui_components::managers::media::audio::decoder::{
    AudioDecodeThread, AudioDecoderBuffer,
};
use crate::app::ui_components::managers::media::audio::encoder::{
    AudioEncodeThread, AudioEncoderBuffer,
};
use crate::app::ui_components::managers::media::audio::errors::AudioManagerError;
use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::config::AudioConfig;
use crate::log::prelude::*;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

/// Manager encargado de manejar la captura, codificación y decodificación de audio.
/// Contiene los hilos necesarios para cada tarea y los buffers compartidos.
/// También maneja la comunicación con el resto de la aplicación a través de eventos de audio.
pub struct AudioManager {
    // Encoder
    enc_buffer: Arc<AudioEncoderBuffer>,
    enc_handle: Option<AudioEncodeThread>,
    // Decoder
    dec_buffer: Arc<AudioDecoderBuffer>,
    dec_handle: Option<AudioDecodeThread>,
    // Capture
    capture: Option<AudioCaptureThread>,
    // Comunicación
    tx_media: Sender<MediaEvent>,
    log: Sender<LogMessage>,
}

impl AudioManager {
    /// Crea un nuevo AudioManager con los buffers y canales dados
    pub fn new(
        enc_buffer: Arc<AudioEncoderBuffer>,
        dec_buffer: Arc<AudioDecoderBuffer>,
        tx_media: Sender<MediaEvent>,
        log: Sender<LogMessage>,
    ) -> Self {
        Self {
            enc_buffer,
            enc_handle: None,
            dec_buffer,
            dec_handle: None,
            capture: None,
            tx_media,
            log,
        }
    }

    /// Inicia todos los hilos de audio: captura, codificación y decodificación
    /// # Argumentos
    /// * `notify_rx_encoder` - Canal para recibir notificaciones de nuevos datos para codificar
    /// * `notify_rx_decoder` - Canal para recibir notificaciones de nuevos datos para decodificar
    /// * `config` - Configuración de audio
    /// # Errores
    /// Devuelve un `AudioManagerError` si ocurre algún error al iniciar los hilos de audio.
    ///
    pub fn start_audio(
        &mut self,
        notify_rx_encoder: Receiver<()>,
        notify_rx_decoder: Receiver<()>,
        config: &AudioConfig,
    ) -> Result<(), AudioManagerError> {
        // Iniciar captura de audio
        let capture_thread = AudioCaptureThread::new_and_capture(
            self.tx_media.clone(),
            self.log.clone(),
            config.sample_rate,
            config.channels,
        )?;
        self.capture = Some(capture_thread);

        // Iniciar hilo de codificación de audio
        let enc_buffer = self.enc_buffer.clone();
        let tx_media_enc = self.tx_media.clone();
        let log_enc = self.log.clone();
        let encoder_thread = AudioEncodeThread::new(
            enc_buffer,
            notify_rx_encoder,
            tx_media_enc,
            log_enc,
            config.clone(),
        );
        self.enc_handle = Some(encoder_thread);

        // Iniciar hilo de decodificación de audio
        let dec_buffer = self.dec_buffer.clone();
        let tx_media_dec = self.tx_media.clone();
        let log_dec = self.log.clone();
        let decoder_thread = AudioDecodeThread::new(
            dec_buffer,
            notify_rx_decoder,
            tx_media_dec,
            log_dec,
            config.clone(),
        );
        self.dec_handle = Some(decoder_thread);

        Ok(())
    }

    /// Apagar todos los hilos de audio
    pub fn shutdown(&mut self) {
        if let Some(capture) = self.capture.take() {
            capture.shutdown();
        }
        log_info(
            &self.log,
            "AudioManager: Hilo de captura de audio detenido.",
        );

        if let Some(mut enc) = self.enc_handle.take() {
            enc.shutdown();
        }
        log_info(
            &self.log,
            "AudioManager: Hilo de codificación de audio detenido.",
        );

        if let Some(mut dec) = self.dec_handle.take() {
            dec.shutdown();
        }
        log_info(
            &self.log,
            "AudioManager: Hilo de decodificación de audio detenido.",
        );
    }

    /// Mutea la captura de audio
    pub fn mute(&mut self) {
        if let Some(capture) = &mut self.capture {
            capture.set_muted(true);
        }
    }

    /// Desmutea la captura de audio
    pub fn un_mute(&mut self) {
        if let Some(capture) = &mut self.capture {
            capture.set_muted(false);
        }
    }
}
