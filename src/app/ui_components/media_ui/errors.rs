pub enum VideoPipelineError {
    VideoRxNotAvailable,
    ThreadTaken,
}

impl std::fmt::Display for VideoPipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VideoPipelineError::VideoRxNotAvailable => {
                write!(f, "El receptor de eventos de video no está disponible")
            }
            VideoPipelineError::ThreadTaken => {
                write!(f, "El hilo de la tubería de video ya ha sido tomado")
            }
        }
    }
}
