use crate::app::ui::app::App;
use crate::app::ui_components::main_ui::call_state::CallState;
use crate::app::ui_components::main_ui::errors::EventError;
use crate::app::ui_components::main_ui::events::*;
use crate::app::ui_components::screens::screen::Screen;
use crate::components::protocol::message::Message;
use crate::log::prelude::*;
use std::path::PathBuf;

impl EventClientHandler for App {
    /// Maneja el evento de inicio de sesión de usuario.
    fn on_user_login(&mut self, username: String, password: String) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::login(&username, &password);
            self.state.current_user = Some(username);
            server.send(msg);
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de registro de usuario.
    fn on_user_register(&mut self, username: String, password: String) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::register(&username, &password);
            self.state.current_user = Some(username.clone());
            server.send(msg);
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de cierre de sesión de usuario.
    fn on_user_logout(&mut self) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::logout();
            server.send(msg);
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de solicitud de lista de usuarios.
    fn on_user_list_users(&mut self) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::list_users();
            server.send(msg);
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de solicitud de llamada a otro usuario.
    fn on_user_call_request(&mut self, target: String) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            self.state.calling_to = Some(target.clone());
            let msg = Message::call_request(&target);
            server.send(msg);
            self.state.clear_error();
            self.state.screen = Screen::Llamando;
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de respuesta a una solicitud de llamada.
    fn on_user_call_response(&mut self, from: String, accepted: bool) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::call_response(&from, accepted);
            server.send(msg);
        } else {
            return Err(EventError::ServerNotConnected);
        }

        if accepted {
            self.state.clear_incoming_call();
            self.state.clear_error();
            if let Err(e) = self.on_start_join() {
                log_error(
                    &self.logger.sender(),
                    &format!("Error iniciando join: {}", e),
                );
            }
            self.state.screen = Screen::EsperandoConexion;
        } else {
            self.state.clear_incoming_call();
            self.state.screen = crate::app::ui_components::screens::screen::Screen::YaLoggeeado;
        }
        Ok(())
    }

    /// Maneja el evento de finalización de una llamada.
    fn on_user_call_end(&mut self, target: String) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::call_end(&target);
            server.send(msg);
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de oferta SDP de un usuario.
    fn on_user_sdp_offer(&mut self, to: String, sdp: String) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            &format!(
                "→ Enviando SDP offer al servidor para {} ({} bytes)",
                to,
                sdp.len()
            ),
        );
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::sdp_offer(&to, &sdp);
            server.send(msg);
            log_info(&self.logger.sender(), "✓ SDP offer enviado al servidor");
        } else {
            log_error(&self.logger.sender(), "✗ No hay conexión al servidor!");
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }

    /// Maneja el evento de respuesta SDP de un usuario.
    fn on_user_sdp_answer(&mut self, to: String, sdp: String) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            &format!(
                "→ Enviando SDP answer al servidor para {} ({} bytes)",
                to,
                sdp.len()
            ),
        );
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::sdp_answer(&to, &sdp);
            server.send(msg);
            log_info(&self.logger.sender(), "✓ SDP answer enviado al servidor");
        } else {
            log_error(&self.logger.sender(), "✗ No hay conexión al servidor!");
            return Err(EventError::ServerNotConnected);
        }
        self.state.send_event(Event::StartICE);
        Ok(())
    }

    /// Maneja el evento de mostrar la pantalla de registro.
    fn on_registrar(&mut self) -> Result<(), EventError> {
        self.state.screen = Screen::Registrar;
        self.state.username.clear();
        self.state.password.clear();
        self.state.clear_error();
        Ok(())
    }

    /// Maneja el evento de mostrar la pantalla de inicio de sesión.
    fn on_iniciar_sesion(&mut self) -> Result<(), EventError> {
        self.state.screen = Screen::IniciarSesion;
        self.state.username.clear();
        self.state.password.clear();
        self.state.clear_error();
        Ok(())
    }

    /// Maneja el evento de mostrar la pantalla principal después de iniciar sesión.
    fn on_ya_loggeado(&mut self) -> Result<(), EventError> {
        self.state.screen = Screen::YaLoggeeado;
        Ok(())
    }

    /// Maneja el evento de envío de un archivo a otro usuario.
    fn on_user_data_file(&mut self, to: String, path: PathBuf) -> Result<(), EventError> {
        let fs = std::fs::File::open(&path).map_err(|e| {
            self.state.state_call = CallState::InCall;
            log_error(
                &self.logger.sender(),
                &format!("Error abriendo archivo: {}", e),
            );
            EventError::FileError(format!("Error abriendo archivo: {}", e))
        })?;
        let metadata = fs.metadata().map_err(|e| {
            self.state.state_call = CallState::InCall;
            log_error(
                &self.logger.sender(),
                &format!("Error obteniendo metadata: {}", e),
            );
            EventError::FileError(format!("Error obteniendo metadata: {}", e))
        })?;
        let size = metadata.len() as usize;
        let filename = path
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or_else(|| {
                self.state.state_call = CallState::InCall;
                log_error(&self.logger.sender(), "Error obteniendo nombre de archivo");
                EventError::FileError("Error obteniendo nombre de archivo".to_string())
            })?
            .to_string();

        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::data_file(&to, &filename, size);
            server.send(msg);
        } else {
            self.state.state_call = CallState::InCall;
            return Err(EventError::ServerNotConnected);
        }

        self.state.pending_file = Some(path);
        self.state.request_file_boolean = true;

        log_info(
            &self.logger.sender(),
            &format!(
                "Solicitud de transferencia de archivo enviada ({} bytes)",
                size
            ),
        );
        Ok(())
    }

    /// Maneja el evento de respuesta a una solicitud de transferencia de archivo.
    fn on_user_data_file_response(
        &mut self,
        from: String,
        accepted: bool,
    ) -> Result<(), EventError> {
        if let Some(server) = self.server_manager.as_ref() {
            let msg = Message::data_file_response(&from, accepted);
            server.send(msg);
            if accepted {
                self.state.request_file_boolean = false;
                self.bus.send_event(Event::BeginReceiveFile);
            }
        } else {
            return Err(EventError::ServerNotConnected);
        }
        Ok(())
    }
}
