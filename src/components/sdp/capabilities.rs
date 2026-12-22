#[derive(Debug, Clone)]
pub struct CapacidadesLocales {
    pub video_codecs: Vec<VideoCodec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoCodec {
    H264,
}

impl Default for CapacidadesLocales {
    fn default() -> Self {
        Self {
            video_codecs: vec![VideoCodec::H264],
        }
    }
}
