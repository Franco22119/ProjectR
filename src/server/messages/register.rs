use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::parser_json::get_string_field;
use crate::log::prelude::*;
use crate::server::features::auth::AuthFeature;
use crate::server::servidor::errors::{GeneralError, ServerError};
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de registro (Register)
pub fn register_check(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, "Procesando Register");
    if let JsonValue::Object(fields) = &mensaje.body {
        let username =
            get_string_field(fields, "username").map_err(|e| ServerError::Other(e.to_string()))?;
        let password =
            get_string_field(fields, "password").map_err(|e| ServerError::Other(e.to_string()))?;

        let mut user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;

        match AuthFeature::register(&mut user_mgr, &username, &password) {
            Ok(_) => match AuthFeature::login(&mut user_mgr, &username, &password) {
                Ok(_) => Ok(Message {
                    header: Header {
                        msg_type: MsgType::RegisterResponse,
                        status: Some(200),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String("Usuario registrado y logueado".to_string()),
                    )]),
                }),
                Err(_) => Ok(Message {
                    header: Header {
                        msg_type: MsgType::RegisterResponse,
                        status: Some(500),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String(
                            "Error al loguear el usuario despues del registro".to_string(),
                        ),
                    )]),
                }),
            },
            Err(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::RegisterResponse,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Username invalido".to_string()),
                )]),
            }),
        }
    } else {
        Ok(Message {
            header: Header {
                msg_type: MsgType::RegisterResponse,
                status: Some(400),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("Username invalido".to_string()),
            )]),
        })
    }
}
