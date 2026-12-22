use projectr::app::ui_components::media_ui::media_event::MediaEvent;
use projectr::app::ui_components::media_ui::media_state::AudioBuffer;
use projectr::log::prelude::*;
use projectr::{
    app::ui_components::managers::media::audio::{
        decoder::{AudioDecodeThread, AudioDecoderBuffer},
        encoder::{AudioEncodeThread, AudioEncoderBuffer},
    },
    config::AudioConfig,
};
use std::sync::mpsc::channel;

#[test]
fn audio_pipeline_integration() {
    let (enc_buffer, enc_notify_rx) = AudioEncoderBuffer::new(10);

    let (tx_enc_media, rx_enc_media) = channel::<MediaEvent>();

    let (log_tx, _log_rx) = channel::<LogMessage>();

    let config = AudioConfig::default();

    // Encoder
    let mut encode_thread = AudioEncodeThread::new(
        enc_buffer.clone(),
        enc_notify_rx,
        tx_enc_media.clone(),
        log_tx.clone(),
        config.clone(),
    );

    // Decoder
    let (dec_buffer, dec_notify_rx) = AudioDecoderBuffer::new(10);

    let (tx_dec_media, rx_dec_media) = channel::<MediaEvent>();

    let mut decode_thread = AudioDecodeThread::new(
        dec_buffer.clone(),
        dec_notify_rx,
        tx_dec_media.clone(),
        log_tx.clone(),
        config.clone(),
    );

    // Simular Capture
    let pcm = vec![0.1_f32; config.frame_size * config.channels as usize];
    enc_buffer.push(AudioBuffer { data: (pcm) }).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));

    // Procesar encoding
    let encoded_event = rx_enc_media
        .recv_timeout(std::time::Duration::from_millis(500))
        .expect("No se recibió evento del encoder");
    let opus_packet = match encoded_event {
        MediaEvent::AudioToSend(packet) => packet[0].clone(),
        _ => panic!("Evento inesperado del encoder"),
    };

    // Enviar al decoder
    dec_buffer.push(opus_packet, 10).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));

    // Leer del decoder
    let decoded_event = rx_dec_media
        .recv_timeout(std::time::Duration::from_millis(500))
        .expect("No se recibió evento del decoder");
    match decoded_event {
        MediaEvent::AudioRemoteFrame(buf, _ts) => {
            assert_eq!(buf.data.len(), config.frame_size * config.channels as usize);
            let expected = 0.1_f32;
            let mut mse = 0.0;

            for &s in buf.data.iter() {
                let err = (s - expected).abs();
                println!("sample = {s}, err = {err}");
                mse += err * err;
            }

            let rms = (mse / buf.data.len() as f32).sqrt();
            println!("RMS error = {rms}");
        }
        _ => panic!("Evento inesperado del decoder"),
    }
    encode_thread.shutdown();
    decode_thread.shutdown();
}
