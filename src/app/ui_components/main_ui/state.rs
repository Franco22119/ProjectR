use crate::app::ui_components::main_ui::call_state::CallState;
use crate::app::ui_components::main_ui::events::Event;
use crate::app::ui_components::managers::media::audio::reproductor::AudioPlayer;
use crate::app::ui_components::media_ui::media_state::{FrameBuffer, MediaState};
use crate::app::ui_components::screens::prelude::*;
use crate::config::ClientConfig;
use eframe::egui::Ui;
use egui::Context;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub struct AppState {
    // Pantalla actual de la UI
    pub screen: Screen,
    // Estado actual de la llamada
    pub state_call: CallState,
    // Flags
    pub is_host: bool,
    // Offers
    pub local_offer: String,
    pub remote_offer: String,
    pub host_answer: String,
    pub username: String,
    pub password: String,

    // Media State
    pub media_state: MediaState,
    pub tx_audio: Option<Sender<Vec<f32>>>,
    pub reproductor: Option<AudioPlayer>,
    pub muted: bool,

    // Event Sender
    pub event_sender: Sender<Event>,

    // Server state
    pub logged_in: bool,
    pub current_user: Option<String>,
    pub users_list: Vec<(String, String)>, // (username, estado)
    pub error_message: Option<String>,
    pub incoming_call_from: Option<String>,
    pub calling_to: Option<String>, // A quién estamos llamando
    pub last_user_list_update: Instant,
    pub user_list_update_interval: Duration,
    pub last_received_file: Option<String>,

    // Transfer State
    pub pending_file: Option<PathBuf>,
    pub incoming_file_from: Option<String>,
    pub request_file_boolean: bool,
    pub incoming_file_info: Option<(String, usize)>, // (filename, size)
}

impl AppState {
    pub fn new(event_sender: Sender<Event>, config: &ClientConfig) -> Self {
        Self {
            screen: Screen::Inicio,
            is_host: false,
            state_call: CallState::Idle,
            local_offer: String::new(),
            remote_offer: String::new(),
            host_answer: String::new(),
            media_state: MediaState::default(),
            tx_audio: None,
            reproductor: None,
            event_sender,
            logged_in: false,
            muted: false,
            current_user: None,
            users_list: Vec::new(),
            error_message: None,
            incoming_call_from: None,
            calling_to: None,
            username: String::new(),
            password: String::new(),
            last_user_list_update: Instant::now(),
            user_list_update_interval: config.user_list_refresh_interval,
            last_received_file: None,
            incoming_file_from: None,
            pending_file: None,
            request_file_boolean: false,
            incoming_file_info: None,
        }
    }

    /// Envía un evento al servidor.
    pub fn send_event(&self, event: Event) {
        let _ = self.event_sender.send(event);
    }

    /// Resetea todo el estado de la aplicación a los valores iniciales.
    pub fn reset(&mut self) {
        self.screen = Screen::Inicio;
        self.is_host = false;
        self.state_call.reset();
        self.local_offer.clear();
        self.remote_offer.clear();
        self.host_answer.clear();
        self.muted = false;
        self.media_state = MediaState::default();
        self.tx_audio = None;
        self.reproductor = None;
        self.calling_to = None;
        self.incoming_call_from = None;
        self.incoming_file_info = None;
        self.incoming_file_from = None;
        self.pending_file = None;
        self.request_file_boolean = false;
    }

    /// Limpia el estado asociado a una llamada pero mantiene al usuario loggeado
    /// y lo devuelve a la pantalla principal de usuario (`YaLoggeeado`).
    pub fn leave_call(&mut self) {
        self.is_host = false;
        self.state_call.reset();
        self.local_offer.clear();
        self.remote_offer.clear();
        self.host_answer.clear();
        self.muted = false;
        self.calling_to = None;
        self.incoming_call_from = None;
        self.media_state = MediaState::default();
        self.tx_audio = None;
        self.reproductor = None;
        self.incoming_file_info = None;
        self.request_file_boolean = false;
        self.incoming_file_from = None;
        self.screen = Screen::YaLoggeeado;
    }

    /// Cambia el estado a "conectando" y establece si es host o no.
    pub fn connecting(&mut self, is_host: bool) {
        self.is_host = is_host;
        self.state_call = CallState::Negotiating;
    }

    /// Cambia el estado a "en llamada".
    pub fn enter_call(&mut self) {
        self.local_offer.clear();
        self.remote_offer.clear();
        self.host_answer.clear();
        self.state_call = CallState::InCall;
        self.screen = Screen::Llamada;
    }

    /// Actualiza el frame de video local.
    pub fn update_local_frame(&mut self, frame: FrameBuffer) {
        self.media_state
            .set_local_frame(frame.width, frame.height, frame.data);
    }

    /// Actualiza el frame de video remoto.
    pub fn update_remote_frame(&mut self, frame: FrameBuffer, _timestamp: u32) {
        self.media_state
            .set_remote_frame(frame.width, frame.height, frame.data);
    }

    /// Renderiza la pantalla actual.
    pub fn render_current_screen(&mut self, ui: &mut Ui, ctx: &Context) {
        match self.screen {
            Screen::Registrar => RegistrarScreen::render(ui, self, ctx),
            Screen::IniciarSesion => IniciarSesionScreen::render(ui, self, ctx),
            Screen::YaLoggeeado => YaLoggeeadoScreen::render(ui, self, ctx),
            Screen::Inicio => InicioScreen::render(ui, self, ctx),
            Screen::EsperandoConexion => EsperandoConexionScreen::render(ui, self, ctx),
            Screen::Llamada => LlamadaScreen::render(ui, self, ctx),
            Screen::LlamadaEntrante => LlamadaEntranteScreen::render(ui, self, ctx),
            Screen::Llamando => LlamandoScreen::render(ui, self, ctx),
        }
    }

    // Métodos para manejar el estado del servidor
    pub fn set_logged_in(&mut self, username: String) {
        self.logged_in = true;
        self.current_user = Some(username);
        self.error_message = None;
        self.screen = Screen::YaLoggeeado;
        self.send_event(Event::UserListUsers);
    }

    /// Cambia el estado a "desconectado".
    pub fn set_logged_out(&mut self) {
        self.logged_in = false;
        self.current_user = None;
        self.users_list.clear();
        self.screen = Screen::Inicio;
    }

    /// Limpia el mensaje de error y establece el estado de la llamada en "Idle".
    pub fn clear_error(&mut self) {
        self.error_message = None;
        self.state_call = CallState::Idle;
    }

    /// Actualiza la lista de usuarios.
    pub fn update_users_list(&mut self, users: Vec<(String, String)>) {
        self.users_list = users;
    }

    /// Actualiza el estado de un usuario específico.
    pub fn update_user_state(&mut self, username: &str, state: &str) {
        if let Some(user) = self.users_list.iter_mut().find(|(u, _)| u == username) {
            user.1 = state.to_string();
        }
    }

    /// Establece una llamada entrante desde un usuario específico.
    pub fn set_incoming_call(&mut self, from: String) {
        self.incoming_call_from = Some(from);
    }

    /// Limpia la llamada entrante.
    pub fn clear_incoming_call(&mut self) {
        self.incoming_call_from = None;
    }

    /// Cambia el estado a "llamada aceptada".
    pub fn set_call_accepted(&mut self) {
        self.clear_error();
    }

    /// Cambia el estado a "llamada rechazada".
    pub fn set_call_rejected(&mut self) {
        self.state_call = CallState::Error("El usuario rechazó la llamada".to_string());
    }

    /// Cambia el estado a "llamada fallida".
    pub fn set_call_failed(&mut self, _error: &str) {
        self.state_call = CallState::Idle;
    }
}
