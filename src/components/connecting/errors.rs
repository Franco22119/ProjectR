use std::net::AddrParseError;
use std::num::ParseIntError;

#[derive(Debug)]
pub enum AgentError {
    ChecklistError(ChecklistError),
    ConnectivityCheckError(ConnectivityCheckError),
    ListenerError(ListenerError),
    ConfigError(ConfigError),
    AgentNotRunning,
    CandidatesError(CandidatesError),
    StateError(StateError),
    SDPError(String),
    RemoteCandidates(String),
    LocalCandidates(String),
    ChecklistEmpty,
    AgentNotControlling,
    ChannelError(String),
    AgentIsNotConnected,
    SocketError(String),
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentError::ChecklistError(e) => write!(f, "AgentError: {}", e),
            AgentError::ConnectivityCheckError(e) => {
                write!(f, "AgentError: {}", e)
            }
            AgentError::ListenerError(e) => write!(f, "AgentError: {}", e),
            AgentError::AgentNotRunning => write!(
                f,
                "AgentError: Agent no está en estado Running, puede que haya finalizado o fallado"
            ),
            AgentError::CandidatesError(e) => write!(f, "AgentError: {}", e),
            AgentError::SDPError(msg) => write!(f, "AgentError: {}", msg),
            AgentError::RemoteCandidates(msg) => write!(f, "AgentError Remote candidates: {}", msg),
            AgentError::LocalCandidates(msg) => write!(f, "AgentError Local candidates: {}", msg),
            AgentError::StateError(e) => write!(f, "AgentError: {}", e),
            AgentError::AgentNotControlling => write!(f, "AgentError: Agent no es el controlador"),
            AgentError::ChecklistEmpty => write!(f, "AgentError: Checklist vacía"),
            AgentError::ChannelError(msg) => write!(f, "AgentError: Error de canal: {}", msg),
            AgentError::AgentIsNotConnected => write!(f, "AgentError: Agente no está conectado"),
            AgentError::SocketError(msg) => write!(f, "AgentError: Error de socket: {}", msg),
            AgentError::ConfigError(msg) => {
                write!(f, "AgentError: Error de configuración: {}", msg)
            }
        }
    }
}

// -------------------------------------------------------------
// Errores de checklist: creación, manipulación, etc.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecklistError {
    PairNotFound(String),
    NoWaitingPairs,
    InvalidStateTransition(String),
}

impl std::fmt::Display for ChecklistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChecklistError::PairNotFound(msg) => write!(f, "Par no encontrado: {}", msg),
            ChecklistError::NoWaitingPairs => write!(f, "No hay pares en estado Waiting"),
            ChecklistError::InvalidStateTransition(msg) => {
                write!(f, "Transición de estado inválida: {}", msg)
            }
        }
    }
}

impl From<ChecklistError> for AgentError {
    fn from(error: ChecklistError) -> Self {
        AgentError::ChecklistError(error)
    }
}

// -------------------------------------------------------------
// Errores de connectivity checks: envío, recepción, parsing, etc.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectivityCheckError {
    Send(String),
    Receive(String),
    StunMessage(StunMessageError),
}

impl std::fmt::Display for ConnectivityCheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectivityCheckError::Send(msg) => write!(f, "Error al enviar: {}", msg),
            ConnectivityCheckError::Receive(msg) => write!(f, "Error al recibir: {}", msg),
            ConnectivityCheckError::StunMessage(e) => {
                write!(f, "Error de mensaje STUN: {}", e)
            }
        }
    }
}

impl From<ConnectivityCheckError> for AgentError {
    fn from(error: ConnectivityCheckError) -> Self {
        AgentError::ConnectivityCheckError(error)
    }
}

impl From<StunMessageError> for ConnectivityCheckError {
    fn from(error: StunMessageError) -> Self {
        ConnectivityCheckError::StunMessage(error)
    }
}

// -------------------------------------------------------------
// Errores del listener: socket, mensajes, etc.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListenerError {
    SocketError(String),
    AgentSend(String),
    ReceiveError(String),
    SendError(ConnectivityCheckError),
    CredencialesError(String),
    BindingRequestInvalido(ConnectivityCheckError),
    StunBindingResponseInvalido(ConnectivityCheckError),
    Shutdown,
}

impl std::fmt::Display for ListenerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ListenerError::SocketError(msg) => write!(f, "Error de socket: {}", msg),
            ListenerError::AgentSend(msg) => write!(f, "Error al enviar al agente: {}", msg),
            ListenerError::ReceiveError(msg) => write!(f, "Error al recibir: {}", msg),
            ListenerError::SendError(msg) => write!(f, "Error al enviar: {}", msg),
            ListenerError::CredencialesError(msg) => {
                write!(f, "Error credenciales remotas: {}", msg)
            }
            ListenerError::BindingRequestInvalido(msg) => {
                write!(f, "Error en Binding Request: {}", msg)
            }
            ListenerError::StunBindingResponseInvalido(msg) => {
                write!(f, "Error en Stun Binding Response: {}", msg)
            }
            ListenerError::Shutdown => write!(f, "Listener apagado"),
        }
    }
}

impl From<ListenerError> for AgentError {
    fn from(error: ListenerError) -> Self {
        AgentError::ListenerError(error)
    }
}

// -------------------------------------------------------------
// Errores de mensajes STUN: creación, parsing, etc.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StunMessageError {
    DataLengthTooShort,
    LengthError,
    AttributeError(String),
    MagicCookieError,
    MessageTypeError,
    UsernameParseError,
    MessageTypeNotBindingRequest,
    MessageTypeNotBindingResponse,
    UnknownMessageType,
    XorMappedAddressLengthInvalid,
    XorMappedAddressFamilyInvalid,
    HmacError,
    IntegrityCheckFailed(String),
}

impl std::fmt::Display for StunMessageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StunMessageError::DataLengthTooShort => write!(
                f,
                "Datos recibidos demasiado cortos para ser un mensaje STUN valido"
            ),
            StunMessageError::LengthError => write!(f, "Error de longitud en header"),
            StunMessageError::AttributeError(msg) => write!(f, "Error de atributo: {}", msg),
            StunMessageError::MagicCookieError => write!(f, "Error de magic cookie"),
            StunMessageError::MessageTypeError => write!(f, "Error de tipo de mensaje"),
            StunMessageError::UsernameParseError => {
                write!(f, "Error de Username, no es UTF-8 valido")
            }
            StunMessageError::MessageTypeNotBindingRequest => write!(f, "No es un Binding Request"),
            StunMessageError::MessageTypeNotBindingResponse => {
                write!(f, "No es un Binding Response")
            }
            StunMessageError::UnknownMessageType => write!(f, "Tipo de mensaje STUN desconocido"),
            StunMessageError::XorMappedAddressLengthInvalid => {
                write!(f, "Longitud de XOR-MAPPED-ADDRESS invalida")
            }
            StunMessageError::XorMappedAddressFamilyInvalid => {
                write!(f, "Solo se soporta familia IPv4")
            }
            StunMessageError::HmacError => write!(f, "Error de HMAC"),
            StunMessageError::IntegrityCheckFailed(msg) => {
                write!(f, "Fallo en la verificación de integridad: {}", msg)
            }
        }
    }
}

// -------------------------------------------------------------
// Errores de candidatos: creación, parsing, etc.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidatesError {
    LocalCandidateError(String),
    STUNCandidateError(String),
    ParsingInt(ParseIntError),
    ParsingIp(AddrParseError),
    SocketLocalCandidateError(String),
    InvalidCandidateFormat(String),
    CandidateNotFound(String),
}

impl std::fmt::Display for CandidatesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CandidatesError::LocalCandidateError(msg) => {
                write!(f, "Error al obtener candidatos locales: {}", msg)
            }
            CandidatesError::STUNCandidateError(msg) => {
                write!(f, "Error al obtener candidato STUN: {}", msg)
            }
            CandidatesError::SocketLocalCandidateError(msg) => {
                write!(f, "Error al bindear socket para candidato local: {}", msg)
            }
            CandidatesError::ParsingInt(e) => write!(f, "Error al parsear entero: {}", e),
            CandidatesError::ParsingIp(e) => write!(f, "Error al parsear IP: {}", e),
            CandidatesError::InvalidCandidateFormat(msg) => {
                write!(f, "Formato de candidato inválido: {}", msg)
            }
            CandidatesError::CandidateNotFound(msg) => {
                write!(f, "Candidato no encontrado: {}", msg)
            }
        }
    }
}

impl From<ParseIntError> for CandidatesError {
    fn from(error: ParseIntError) -> Self {
        CandidatesError::ParsingInt(error)
    }
}
impl From<AddrParseError> for CandidatesError {
    fn from(error: AddrParseError) -> Self {
        CandidatesError::ParsingIp(error)
    }
}

impl From<CandidatesError> for AgentError {
    fn from(error: CandidatesError) -> Self {
        AgentError::CandidatesError(error)
    }
}

// -------------------------------------------------------------
// Errores de pares candidatos: cambios de estado inválidos.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidatePairError {
    InvalidStateTransition(String),
}

impl std::fmt::Display for CandidatePairError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CandidatePairError::InvalidStateTransition(msg) => {
                write!(f, "Transición de estado inválida: {}", msg)
            }
        }
    }
}

impl From<CandidatePairError> for ChecklistError {
    fn from(error: CandidatePairError) -> Self {
        ChecklistError::InvalidStateTransition(format!("{}", error))
    }
}

// -------------------------------------------------------------
// Estado del agente ICE y validación de transiciones de estado.
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    InvalidStateTransition(String),
}

impl std::fmt::Display for StateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StateError::InvalidStateTransition(msg) => {
                write!(f, "Transición de estado inválida: {}", msg)
            }
        }
    }
}

impl From<StateError> for AgentError {
    fn from(error: StateError) -> Self {
        AgentError::StateError(error)
    }
}

// -------------------------------------------------------------
// Errores de Configuracion
// -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    FileReadError(String),
    ParseError(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::FileReadError(msg) => {
                write!(f, "Error al leer el archivo de configuración: {}", msg)
            }
            ConfigError::ParseError(msg) => write!(f, "Error al parsear la configuración: {}", msg),
        }
    }
}

impl From<ConfigError> for AgentError {
    fn from(error: ConfigError) -> Self {
        AgentError::ConfigError(error)
    }
}
