use egui::TextureHandle;

/// Buffer que contiene un frame de video con sus dimensiones y datos.
#[derive(Debug)]
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub struct AudioBuffer {
    pub data: Vec<f32>,
}

/// Estado del video en la UI, incluyendo texturas y frames locales y remotos.
#[derive(Default)]
pub struct MediaState {
    pub local_texture: Option<TextureHandle>,
    pub local_frame: Option<FrameBuffer>,
    pub remote_texture: Option<TextureHandle>,
    pub remote_frame: Option<FrameBuffer>,
    pub audio_frame: Option<AudioBuffer>,
}

impl MediaState {
    /// Limpia las texturas y frames almacenados en el estado de video.
    pub fn clear(&mut self) {
        self.local_texture = None;
        self.local_frame = None;
        self.remote_texture = None;
        self.remote_frame = None;
    }

    /// Establece un nuevo frame local en el estado de video.
    pub fn set_local_frame(&mut self, width: usize, height: usize, data: Vec<u8>) {
        let frame = FrameBuffer::new(width, height, data);
        self.local_frame = Some(frame);
    }

    /// Establece un nuevo frame remoto en el estado de video.
    pub fn set_remote_frame(&mut self, width: usize, height: usize, data: Vec<u8>) {
        let frame = FrameBuffer::new(width, height, data);
        self.remote_frame = Some(frame);
    }

    pub fn set_audio_frame(&mut self, data: Vec<f32>, _ts: u32) {
        let frame = AudioBuffer { data };
        self.audio_frame = Some(frame);
    }
}

impl FrameBuffer {
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            data,
        }
    }
}
