use crate::components::audio_encoder::errors::AudioEncoderError;
use opus::{Application, Channels, Encoder as OpusEncoder};

pub struct AudioEncoder {
    enc: OpusEncoder,
}

impl AudioEncoder {
    pub fn new(sample_rate: u32, channels: u8) -> Result<Self, AudioEncoderError> {
        let ch = match channels {
            1 => Channels::Mono,
            2 => Channels::Stereo,
            _ => return Err(AudioEncoderError::InvalidChannels),
        };

        let enc = OpusEncoder::new(sample_rate, ch, Application::Voip)
            .map_err(|_| AudioEncoderError::EncoderCreationFailed)?;

        Ok(Self { enc })
    }

    pub fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>, AudioEncoderError> {
        let mut buf = vec![0u8; 4000];
        let len = self
            .enc
            .encode_float(pcm, &mut buf)
            .map_err(|_| AudioEncoderError::EncodingFailed)?;
        Ok(buf[..len].to_vec())
    }
}
