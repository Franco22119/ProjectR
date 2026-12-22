use crate::app::ui::app::App;
use crate::app::ui_components::main_ui::call_state::CallState;
use crate::app::ui_components::main_ui::errors::EventError;
use crate::app::ui_components::main_ui::events::*;
use crate::app::ui_components::screens::screen::Screen;
use crate::log::prelude::*;

impl EventServerHandler for App {
    /// Maneja la respuesta del servidor al intento de inicio de sesión.
    fn on_server_login_response(
        &mut self,
        success: bool,
        msg: Option<String>,
    ) -> Result<(), EventError> {
        if success {
            let username = match self.state.current_user.clone() {
                Some(u) => u,
                None => "user".to_string(),
            };
            self.state.set_logged_in(username);
        } else {
            let error = match msg {
                Some(m) => m,
                None => "Error desconocido al iniciar sesión".to_string(),
            };
            self.state.error_message = Some(error.clone());
            log_error(&self.logger.sender(), &format!("Login falló: {}", error));
        }

        Ok(())
    }

    /// Maneja la respuesta del servidor al intento de registro.
    fn on_server_register_response(
        &mut self,
        success: bool,
        msg: Option<String>,
    ) -> Result<(), EventError> {
        if success {
            let username = match self.state.current_user.clone() {
                Some(u) => u,
                None => "user".to_string(),
            };
            self.state.set_logged_in(username);
        } else {
            let error = match msg {
                Some(m) => m,
                None => "Error desconocido al registrarse".to_string(),
            };
            self.state.error_message = Some(error.clone());
            log_error(&self.logger.sender(), &format!("Registro falló: {}", error));
        }

        Ok(())
    }

    /// Maneja la respuesta del servidor al intento de cierre de sesión.
    fn on_server_logout_response(&mut self, success: bool) -> Result<(), EventError> {
        if success {
            self.state.set_logged_out();
        } else {
            log_error(&self.logger.sender(), "Logout falló");
        }
        Ok(())
    }

    /// Maneja la respuesta del servidor a la lista de usuarios.
    fn on_server_list_users_response(
        &mut self,
        users: Vec<(String, String)>,
    ) -> Result<(), EventError> {
        self.state.update_users_list(users);
        Ok(())
    }

    /// Maneja la notificación del servidor sobre un cambio en el estado de un usuario.
    fn on_server_user_state_changed(
        &mut self,
        user: String,
        state: String,
    ) -> Result<(), EventError> {
        self.state.update_user_state(&user, &state);
        Ok(())
    }

    /// Maneja la notificación del servidor sobre una llamada entrante.
    fn on_server_call_incoming(&mut self, from: String) -> Result<(), EventError> {
        self.state.set_incoming_call(from);
        self.state.screen = Screen::LlamadaEntrante;
        Ok(())
    }

    /// Maneja la respuesta del servidor a una solicitud de llamada.
    fn on_server_call_request_response(
        &mut self,
        accepted: bool,
        msg: Option<String>,
    ) -> Result<(), EventError> {
        if accepted {
            self.state.clear_error();
        } else {
            let error = match msg {
                Some(m) => m,
                None => "Usuario no disponible".to_string(),
            };

            log_error(
                &self.logger.sender(),
                &format!("Llamada rechazada: {}", error),
            );
            self.state.set_call_failed(&error);
            self.state.screen = Screen::YaLoggeeado;
        }

        Ok(())
    }

    /// Maneja la respuesta del servidor a la aceptación o rechazo de una llamada.
    fn on_server_call_response_result(
        &mut self,
        accepted: bool,
        msg: Option<String>,
    ) -> Result<(), EventError> {
        if accepted {
            self.state.set_call_accepted();

            self.on_start_host()?;

            self.state.screen = Screen::EsperandoConexion;

            if let Some(target) = self.state.calling_to.as_ref() {
                let offer = self.state.local_offer.clone();
                if !offer.is_empty() {
                    log_info(
                        &self.logger.sender(),
                        &format!(
                            "✓ Host: Enviando SDP offer a {} ({} bytes)",
                            target,
                            offer.len()
                        ),
                    );
                    self.bus
                        .send_event(Event::UserSdpOffer(target.clone(), offer));
                } else {
                    log_error(&self.logger.sender(), "✗ Host: SDP offer vacío!");
                }
            } else {
                log_error(&self.logger.sender(), "✗ Host: calling_to está vacío!");
            }
        } else {
            match msg {
                Some(m) => {
                    if m == "Aceptacion enviada" {
                        log_info(&self.logger.sender(), "Aceptaste la llamada.");
                    } else {
                        self.state.set_call_failed(&m);
                        log_error(&self.logger.sender(), &format!("Llamada fallida: {}", m));
                    }
                }
                None => {
                    self.state.set_call_rejected();
                    log_error(&self.logger.sender(), "Llamada rechazada por el usuario.");
                }
            }
        }

        Ok(())
    }

    /// Maneja la respuesta del servidor al intento de finalización de una llamada.
    fn on_server_call_end_response(&mut self, success: bool) -> Result<(), EventError> {
        if success && matches!(self.state.screen, Screen::Llamada) {
            self.shutdown_call_components();
            self.state.leave_call();
        }
        Ok(())
    }

    /// Maneja la notificación del servidor sobre una oferta SDP.
    fn on_server_sdp_offer(&mut self, from: String, sdp: String) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            &format!(
                "✓ Receptor: SDP offer recibido de {} ({} bytes)",
                from,
                sdp.len()
            ),
        );

        self.on_submit_offer(sdp)?;

        let answer = self.state.host_answer.clone();
        if answer.is_empty() {
            log_error(&self.logger.sender(), "✗ Receptor: SDP answer vacío!");
        } else {
            log_info(
                &self.logger.sender(),
                &format!("✓ Receptor: Enviando SDP answer ({} bytes)", answer.len()),
            );
        }

        self.state.screen = Screen::EsperandoConexion;
        self.bus.send_event(Event::UserSdpAnswer(from, answer));

        Ok(())
    }

    fn on_server_data_file(
        &mut self,
        from: String,
        filename: String,
        size: usize,
    ) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            &format!(
                "✓ Notificación de archivo recibido de {}: {} ({} bytes)",
                from, filename, size
            ),
        );

        self.state.request_file_boolean = true;
        self.state.incoming_file_info = Some((filename, size));
        self.state.incoming_file_from = Some(from);
        Ok(())
    }

    fn on_server_data_file_response(
        &mut self,
        to: String,
        accepted: bool,
    ) -> Result<(), EventError> {
        if accepted {
            log_info(
                &self.logger.sender(),
                &format!("✓ Transferencia de archivo a {} aceptada", to),
            );
            let path = self
                .state
                .pending_file
                .take()
                .ok_or(EventError::FileError("Path invalidado".to_string()))?;
            self.bus.send_event(Event::BeginSendFile(path));
            self.state.request_file_boolean = false;
            self.state.state_call = CallState::InCallSendingFile;
        } else {
            log_info(
                &self.logger.sender(),
                &format!("✗ Transferencia de archivo a {} rechazada", to),
            );
            self.state.pending_file = None;
            self.state.request_file_boolean = false;
            self.state.state_call = CallState::RejectedFile;
        }
        Ok(())
    }

    /// Maneja la notificación del servidor sobre una respuesta SDP.
    fn on_server_sdp_answer(&mut self, _from: String, sdp: String) -> Result<(), EventError> {
        log_info(
            &self.logger.sender(),
            &format!("✓ Host: SDP answer recibido ({} bytes)", sdp.len()),
        );

        self.on_submit_answer(sdp)?;

        log_info(&self.logger.sender(), "✓ Host: Iniciando ICE...");

        self.bus.send_event(Event::StartICE);
        Ok(())
    }
}
