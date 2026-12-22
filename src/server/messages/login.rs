use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::parser_json::get_string_field;
use crate::log::prelude::*;
use crate::server::features::auth::AuthFeature;
use crate::server::servidor::errors::{GeneralError, ServerError};
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de login (Login)
pub fn login_check(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, "Procesando Login");
    if let JsonValue::Object(fields) = &mensaje.body {
        let username =
            get_string_field(fields, "username").map_err(|e| ServerError::Other(e.to_string()))?;
        let password =
            get_string_field(fields, "password").map_err(|e| ServerError::Other(e.to_string()))?;

        let mut user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;
        let session_mgr = session_manager.lock().map_err(|_| ServerError::LockError)?;

        if session_mgr.get_connected_usernames().contains(&username) {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::LoginResponse,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Usuario ya conectado".to_string()),
                )]),
            });
        }

        match AuthFeature::login(&mut user_mgr, &username, &password) {
            Ok(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::LoginResponse,
                    status: Some(200),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Bienvenido ".to_string() + &username),
                )]),
            }),
            Err(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::LoginResponse,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Error al iniciar sesion".to_string()),
                )]),
            }),
        }
    } else {
        Ok(Message {
            header: Header {
                msg_type: MsgType::LoginResponse,
                status: Some(400),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("Error al iniciar sesion".to_string()),
            )]),
        })
    }
}
