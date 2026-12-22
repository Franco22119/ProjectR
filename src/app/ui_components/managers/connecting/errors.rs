use crate::components::connecting::errors::AgentError;
use crate::components::sdp::errors::SdpError;

pub enum ConnectingManagerError {
    IceAgentError(AgentError),
    SdpError(SdpError),
    GeneratingAnswerAsControlling,
    NoneLocalICESdp,
    CertError(String),
}

impl std::fmt::Display for ConnectingManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectingManagerError::IceAgentError(e) => write!(f, "ConnectingManagerError: {}", e),
            ConnectingManagerError::SdpError(e) => write!(f, "ConnectingManagerError: {}", e),
            ConnectingManagerError::GeneratingAnswerAsControlling => write!(
                f,
                "ConnectingManagerError: No se puede generar una respuesta siendo controlador"
            ),
            ConnectingManagerError::NoneLocalICESdp => {
                write!(f, "ConnectingManagerError: No hay SDP local del ICE")
            }
            ConnectingManagerError::CertError(msg) => {
                write!(f, "Certificate/Fingerprint error: {}", msg)
            }
        }
    }
}

impl From<AgentError> for ConnectingManagerError {
    fn from(err: AgentError) -> Self {
        ConnectingManagerError::IceAgentError(err)
    }
}

impl From<SdpError> for ConnectingManagerError {
    fn from(err: SdpError) -> Self {
        ConnectingManagerError::SdpError(err)
    }
}
