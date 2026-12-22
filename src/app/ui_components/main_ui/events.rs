use crate::app::ui_components::main_ui::errors::EventError;
use crate::app::ui_components::media_ui::media_state::{AudioBuffer, FrameBuffer};
use crate::components::security::dtls::DtlsConn;
use crate::components::srtp::context::SrtpContext;
use std::path::PathBuf;
use std::{
    net::UdpSocket,
    sync::mpsc::{Receiver, Sender, channel},
};
// Definición de eventos para la comunicación entre componentes
pub enum Event {
    // UI -> APP
    StartHost,
    StartJoin,
    Registrar,
    IniciarSesion,
    YaLoggeeado,
    SubmitOffer(String),
    SubmitAnswer(String),
    StartICE,
    WaitingConnect, // Inicia el ICE y espera conexión
    Connected(UdpSocket, SrtpContext, SrtpContext, DtlsConn),
    FailedConnect(String),
    LeaveCall,
    // Manager -> UI
    LocalFrame(FrameBuffer),
    RemoteFrame(FrameBuffer, u32), // u32 timestamp
    AudioFrame(AudioBuffer, u32),
    MuteAudio,
    UnmuteAudio,
    // Sender Worker -> UI
    ShutdownMaxRetries,
    BeginSendFile(PathBuf),
    BeginReceiveFile,
    FileSendComplete,
    FileReceivedComplete,
    DtlsPacketReceived(Vec<u8>),

    // Receiver Worker -> UI
    ReceivedBye(Option<String>),
    StatsReport(String),

    // User Actions -> Server (eventos que el usuario genera hacia el servidor)
    UserLogin(String, String),    // (username, password)
    UserRegister(String, String), // (username, password)
    UserLogout,
    UserListUsers,
    UserCallRequest(String),            // target username
    UserCallResponse(String, bool),     // (from username, accepted)
    UserCallEnd(String),                // target username
    UserSdpOffer(String, String),       // (to, sdp)
    UserSdpAnswer(String, String),      // (to, sdp)
    UserDataFile(String, PathBuf),      // (to, size)
    UserDataFileResponse(String, bool), // (from, accepted)

    // Server -> APP (eventos de mensajes del servidor)
    ServerLoginResponse(bool, Option<String>), // (éxito, mensaje de error)
    ServerRegisterResponse(bool, Option<String>),
    ServerLogoutResponse(bool),
    ServerListUsersResponse(Vec<(String, String)>), // Vec<(username, estado)>
    ServerUserStateChanged(String, String),         // (username, nuevo_estado)
    ServerCallIncoming(String),                     // username que llama
    ServerCallRequestResponse(bool, Option<String>), // (aceptado, mensaje)
    ServerCallResponseResult(bool, Option<String>), // (aceptado, mensaje)
    ServerCallEndResponse(bool),
    ServerSdpOffer(String, String),        // (from, sdp)
    ServerSdpAnswer(String, String),       // (from, sdp)
    ServerDataFile(String, String, usize), // (from, filename, size)
    ServerDataFileResponse(String, bool),  // (to, accepted)

    LogError(String),
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Event::StartHost => write!(f, "Event::StartHost"),
            Event::StartJoin => write!(f, "Event::StartJoin"),
            Event::Registrar => write!(f, "Event::Registrar"),
            Event::IniciarSesion => write!(f, "Event::IniciarSesion"),
            Event::YaLoggeeado => write!(f, "Event::YaLoggeeado"),
            Event::SubmitOffer(_) => write!(f, "Event::SubmitOffer(...)"),
            Event::SubmitAnswer(_) => write!(f, "Event::SubmitAnswer(...)"),
            Event::StartICE => write!(f, "Event::StartICE"),
            Event::WaitingConnect => write!(f, "Event::WaitingConnect"),
            Event::Connected(_, _, _, _) => write!(f, "Event::Connected(...)"),
            Event::FailedConnect(err) => write!(f, "Event::FailedConnect({})", err),
            Event::LeaveCall => write!(f, "Event::LeaveCall"),
            Event::LocalFrame(_) => write!(f, "Event::LocalFrame(...)"),
            Event::RemoteFrame(_, _) => write!(f, "Event::RemoteFrame(...)"),
            Event::AudioFrame(_, _) => write!(f, "Event::AudioFrame(...)"),
            Event::MuteAudio => write!(f, "Event::MuteAudio"),
            Event::UnmuteAudio => write!(f, "Event::UnmuteAudio"),
            Event::ServerDataFile(from, filename, size) => {
                write!(f, "Event::ServerDataFile({}, {}, {})", from, filename, size)
            }
            Event::ServerDataFileResponse(from, accepted) => {
                write!(f, "Event::ServerDataFileResponse({}, {})", from, accepted)
            }
            Event::UserListUsers => write!(f, "Event::UserListUsers"),
            Event::ServerListUsersResponse(_) => write!(f, "Event::ServerListUsersResponse(...)"),
            Event::BeginSendFile(_) => write!(f, "Event::BeginSendFile(...)"),
            _ => write!(f, "Event::<other>"),
        }
    }
}

impl Event {
    /// Despacha el evento al manejador correspondiente.
    pub fn dispatch<H: EventHandler + EventClientHandler + EventServerHandler>(
        self,
        handler: &mut H,
    ) -> Result<(), EventError> {
        match self {
            // Ui Events
            Event::StartHost => handler.on_start_host(),
            Event::StartJoin => handler.on_start_join(),
            Event::SubmitOffer(offer) => handler.on_submit_offer(offer),
            Event::SubmitAnswer(answer) => handler.on_submit_answer(answer),
            Event::StartICE => handler.on_start_ice(),
            Event::WaitingConnect => handler.on_waiting_connect(),
            Event::Connected(socket, srtp_send, srtp_recv, dtls) => {
                handler.on_connected(socket, srtp_send, srtp_recv, dtls)
            }
            Event::FailedConnect(error) => handler.on_failed_connect(error),
            Event::LeaveCall => handler.on_leave_call(),
            Event::LocalFrame(frame) => handler.on_local_frame(frame),
            Event::RemoteFrame(frame, timestamp) => handler.on_remote_frame(frame, timestamp),
            Event::AudioFrame(frame, timestamp) => handler.on_audio_frame(frame, timestamp),
            Event::MuteAudio => handler.on_mute_audio(),
            Event::UnmuteAudio => handler.on_unmute_audio(),
            Event::StatsReport(report) => handler.on_stats_report(report),
            Event::BeginSendFile(path) => handler.on_begin_send_file(path),
            Event::BeginReceiveFile => handler.on_begin_receive_file(),
            Event::FileReceivedComplete => handler.on_receive_file_complete(),
            Event::FileSendComplete => handler.on_send_file_complete(),
            Event::DtlsPacketReceived(packet) => handler.on_dtls_packet_received(packet),

            // User Event
            Event::Registrar => handler.on_registrar(),
            Event::IniciarSesion => handler.on_iniciar_sesion(),
            Event::YaLoggeeado => handler.on_ya_loggeado(),
            Event::UserLogin(username, password) => handler.on_user_login(username, password),
            Event::UserRegister(username, password) => handler.on_user_register(username, password),
            Event::UserLogout => handler.on_user_logout(),
            Event::UserListUsers => handler.on_user_list_users(),
            Event::UserCallRequest(target) => handler.on_user_call_request(target),
            Event::UserCallResponse(from, accepted) => {
                handler.on_user_call_response(from, accepted)
            }
            Event::UserCallEnd(target) => handler.on_user_call_end(target),
            Event::UserSdpOffer(to, sdp) => handler.on_user_sdp_offer(to, sdp),
            Event::UserSdpAnswer(to, sdp) => handler.on_user_sdp_answer(to, sdp),
            Event::UserDataFile(to, path) => handler.on_user_data_file(to, path),
            Event::UserDataFileResponse(from, accepted) => {
                handler.on_user_data_file_response(from, accepted)
            }

            // Server Event
            Event::ServerLoginResponse(success, msg) => {
                handler.on_server_login_response(success, msg)
            }
            Event::ServerRegisterResponse(success, msg) => {
                handler.on_server_register_response(success, msg)
            }
            Event::ServerLogoutResponse(success) => handler.on_server_logout_response(success),
            Event::ServerListUsersResponse(users) => handler.on_server_list_users_response(users),
            Event::ServerUserStateChanged(user, state) => {
                handler.on_server_user_state_changed(user, state)
            }
            Event::ServerCallIncoming(from) => handler.on_server_call_incoming(from),
            Event::ServerCallRequestResponse(accepted, msg) => {
                handler.on_server_call_request_response(accepted, msg)
            }
            Event::ServerCallResponseResult(accepted, msg) => {
                handler.on_server_call_response_result(accepted, msg)
            }
            Event::ServerCallEndResponse(success) => handler.on_server_call_end_response(success),
            Event::ServerSdpOffer(from, sdp) => handler.on_server_sdp_offer(from, sdp),
            Event::ServerSdpAnswer(from, sdp) => handler.on_server_sdp_answer(from, sdp),
            Event::ServerDataFile(from, filename, size) => {
                handler.on_server_data_file(from, filename, size)
            }
            Event::ServerDataFileResponse(to, accepted) => {
                handler.on_server_data_file_response(to, accepted)
            }

            Event::LogError(error) => handler.on_log_error(error),

            // SenderWorker -> UI
            Event::ShutdownMaxRetries => handler.on_leave_call(),
            // ReceiverWorker -> UI
            Event::ReceivedBye(reason) => handler.on_received_bye(reason),
        }
    }
}

/// Bus de eventos para comunicación entre componentes
pub struct EventBus {
    tx: Sender<Event>,
    pub rx: Receiver<Event>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    /// Crea un nuevo EventBus con canales de comunicación.
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx }
    }

    /// Obtiene el sender para enviar eventos.
    pub fn sender(&self) -> Sender<Event> {
        self.tx.clone()
    }

    /// Envía un evento a través del bus.
    pub fn send_event(&self, event: Event) {
        let _ = self.tx.send(event);
    }
}

/// Trait para manejar eventos ui
pub trait EventHandler {
    fn on_start_host(&mut self) -> Result<(), EventError>;
    fn on_start_join(&mut self) -> Result<(), EventError>;
    fn on_submit_offer(&mut self, offer: String) -> Result<(), EventError>;
    fn on_submit_answer(&mut self, answer: String) -> Result<(), EventError>;
    fn on_start_ice(&mut self) -> Result<(), EventError>;
    fn on_waiting_connect(&mut self) -> Result<(), EventError>;
    fn on_connected(
        &mut self,
        socket: UdpSocket,
        srtp_send: SrtpContext,
        srtp_recv: SrtpContext,
        conn: DtlsConn,
    ) -> Result<(), EventError>;
    fn on_failed_connect(&mut self, error: String) -> Result<(), EventError>;
    fn on_leave_call(&mut self) -> Result<(), EventError>;
    fn on_local_frame(&mut self, frame: FrameBuffer) -> Result<(), EventError>;
    fn on_remote_frame(&mut self, frame: FrameBuffer, timestamp: u32) -> Result<(), EventError>;
    fn on_audio_frame(&mut self, frame: AudioBuffer, timestamp: u32) -> Result<(), EventError>;
    fn on_received_bye(&mut self, reason: Option<String>) -> Result<(), EventError>;
    fn on_mute_audio(&mut self) -> Result<(), EventError>;
    fn on_unmute_audio(&mut self) -> Result<(), EventError>;
    fn on_begin_send_file(&mut self, path: PathBuf) -> Result<(), EventError>;
    fn on_begin_receive_file(&mut self) -> Result<(), EventError>;
    fn on_receive_file_complete(&mut self) -> Result<(), EventError>;
    fn on_send_file_complete(&mut self) -> Result<(), EventError>;
    fn on_dtls_packet_received(&mut self, packet: Vec<u8>) -> Result<(), EventError>;
    fn on_stats_report(&mut self, report: String) -> Result<(), EventError>;
    fn on_log_error(&mut self, error: String) -> Result<(), EventError>;
}

/// Trait del manejador de eventos para el cliente
pub trait EventClientHandler {
    fn on_user_login(&mut self, username: String, password: String) -> Result<(), EventError>;
    fn on_user_register(&mut self, username: String, password: String) -> Result<(), EventError>;
    fn on_user_logout(&mut self) -> Result<(), EventError>;
    fn on_user_list_users(&mut self) -> Result<(), EventError>;
    fn on_user_call_request(&mut self, target: String) -> Result<(), EventError>;
    fn on_user_call_response(&mut self, from: String, accepted: bool) -> Result<(), EventError>;
    fn on_user_call_end(&mut self, target: String) -> Result<(), EventError>;
    fn on_user_sdp_offer(&mut self, to: String, sdp: String) -> Result<(), EventError>;
    fn on_user_sdp_answer(&mut self, to: String, sdp: String) -> Result<(), EventError>;
    fn on_registrar(&mut self) -> Result<(), EventError>;
    fn on_iniciar_sesion(&mut self) -> Result<(), EventError>;
    fn on_ya_loggeado(&mut self) -> Result<(), EventError>;
    fn on_user_data_file(&mut self, to: String, path: PathBuf) -> Result<(), EventError>;
    fn on_user_data_file_response(
        &mut self,
        from: String,
        accepted: bool,
    ) -> Result<(), EventError>;
}

/// Trait del manejador de eventos para el servidor
pub trait EventServerHandler {
    fn on_server_login_response(
        &mut self,
        success: bool,
        msg: Option<String>,
    ) -> Result<(), EventError>;
    fn on_server_register_response(
        &mut self,
        success: bool,
        msg: Option<String>,
    ) -> Result<(), EventError>;
    fn on_server_logout_response(&mut self, success: bool) -> Result<(), EventError>;
    fn on_server_list_users_response(
        &mut self,
        users: Vec<(String, String)>,
    ) -> Result<(), EventError>;
    fn on_server_user_state_changed(
        &mut self,
        user: String,
        state: String,
    ) -> Result<(), EventError>;
    fn on_server_call_incoming(&mut self, from: String) -> Result<(), EventError>;
    fn on_server_call_request_response(
        &mut self,
        accepted: bool,
        msg: Option<String>,
    ) -> Result<(), EventError>;
    fn on_server_call_response_result(
        &mut self,
        accepted: bool,
        msg: Option<String>,
    ) -> Result<(), EventError>;
    fn on_server_call_end_response(&mut self, success: bool) -> Result<(), EventError>;
    fn on_server_sdp_offer(&mut self, from: String, sdp: String) -> Result<(), EventError>;
    fn on_server_sdp_answer(&mut self, from: String, sdp: String) -> Result<(), EventError>;
    fn on_server_data_file(
        &mut self,
        from: String,
        filename: String,
        size: usize,
    ) -> Result<(), EventError>;
    fn on_server_data_file_response(
        &mut self,
        to: String,
        accepted: bool,
    ) -> Result<(), EventError>;
}
