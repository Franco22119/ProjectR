use crate::app::ui_components::managers::connecting::errors::ConnectingManagerError;
use crate::app::ui_components::managers::media::audio::errors::AudioManagerError;
use crate::app::ui_components::managers::media::audio::errors::AudioPlayerError;
use crate::app::ui_components::managers::media::video::errors::VideoManagerError;
use crate::app::ui_components::managers::session_handler::errors::SesssionHandlerError;
use crate::app::ui_components::media_ui::errors::VideoPipelineError;

pub enum EventError {
    ConnectingManagerError(ConnectingManagerError),
    VideoManagerError(VideoManagerError),
    AudioManagerError(AudioManagerError),
    AudioPlayerError(AudioPlayerError),
    SessionHandlerError(SesssionHandlerError),
    VideoPipeLineError(VideoPipelineError),
    ConnectingManagerEmpty,
    VideoManagerEmpty,
    SessionManagerEmpty,
    ServerNotConnected,
    FileError(String),
    Other(String),
}

impl std::fmt::Display for EventError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EventError::ConnectingManagerError(e) => write!(f, "EventError: {}", e),
            EventError::Other(msg) => write!(f, "EventError: {}", msg),
            EventError::VideoManagerError(e) => write!(f, "EventError: {}", e),
            EventError::AudioManagerError(e) => write!(f, "EventError: {}", e),
            EventError::AudioPlayerError(e) => write!(f, "EventError: {}", e),
            EventError::SessionHandlerError(e) => write!(f, "EventError: {}", e),
            EventError::VideoPipeLineError(e) => write!(f, "VideoPipeLineError: {}", e),
            EventError::ConnectingManagerEmpty => {
                write!(f, "EventError: ConnectingManager no esta inicializado")
            }
            EventError::VideoManagerEmpty => {
                write!(f, "EventError: VideoManager no esta inicializado")
            }
            EventError::SessionManagerEmpty => {
                write!(f, "EventError: SessionManager no esta inicializado")
            }
            EventError::ServerNotConnected => {
                write!(f, "EventError: Servidor no conectado")
            }
            EventError::FileError(msg) => write!(f, "EventError: {}", msg),
        }
    }
}

impl From<ConnectingManagerError> for EventError {
    fn from(err: ConnectingManagerError) -> Self {
        EventError::ConnectingManagerError(err)
    }
}

impl From<VideoManagerError> for EventError {
    fn from(err: VideoManagerError) -> Self {
        EventError::VideoManagerError(err)
    }
}

impl From<SesssionHandlerError> for EventError {
    fn from(err: SesssionHandlerError) -> Self {
        EventError::SessionHandlerError(err)
    }
}

impl From<VideoPipelineError> for EventError {
    fn from(err: VideoPipelineError) -> Self {
        EventError::VideoPipeLineError(err)
    }
}

impl From<AudioManagerError> for EventError {
    fn from(err: AudioManagerError) -> Self {
        EventError::AudioManagerError(err)
    }
}

impl From<AudioPlayerError> for EventError {
    fn from(err: AudioPlayerError) -> Self {
        EventError::AudioPlayerError(err)
    }
}
