use crate::components::audio_decoder::errors::AudioDecoderError;
use opus::{Channels, Decoder as OpusDecoder};

pub struct AudioDecoder {
    dec: OpusDecoder,
    frame_size: usize,
    channels: usize,
}

impl AudioDecoder {
    pub fn new(
        sample_rate: u32,
        channels: u8,
        frame_size: usize,
    ) -> Result<Self, AudioDecoderError> {
        let ch = match channels {
            1 => Channels::Mono,
            2 => Channels::Stereo,
            _ => return Err(AudioDecoderError::InvalidChannels),
        };

        let dec = OpusDecoder::new(sample_rate, ch)
            .map_err(|_| AudioDecoderError::DecoderCreationFailed)?;

        Ok(Self {
            dec,
            frame_size,
            channels: channels as usize,
        })
    }

    pub fn decode(&mut self, packet: &[u8]) -> Result<Vec<f32>, AudioDecoderError> {
        let mut buf = vec![0f32; self.frame_size * self.channels];
        let samples_per_channel = self
            .dec
            .decode_float(packet, &mut buf, false)
            .map_err(|_| AudioDecoderError::DecodingFailed)?;
        buf.truncate(samples_per_channel * self.channels);
        Ok(buf)
    }
}
