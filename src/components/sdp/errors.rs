#[derive(Debug)]
pub enum SdpError {
    SinCapacidades(String),
    Vacio,
    LineaIncorrecta(String),
    Config(String),
    ErrorIO(String),
    Fingerprint(String),
}

impl std::fmt::Display for SdpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SdpError::SinCapacidades(msg) => write!(f, "SDP Error - Sin capacidades: {}", msg),
            SdpError::Vacio => write!(f, "SDP Error - SDP vacío"),
            SdpError::LineaIncorrecta(line) => write!(f, "SDP Error - Línea incorrecta: {}", line),
            SdpError::Config(msg) => write!(f, "SDP Error - Configuración inválida: {}", msg),
            SdpError::ErrorIO(msg) => write!(f, "SDP Error - Error de I/O: {}", msg),
            SdpError::Fingerprint(msg) => write!(f, "SDP Error - Fingerprint inválido: {}", msg),
        }
    }
}
