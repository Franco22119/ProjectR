use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::log::prelude::*;
use crate::server::features::auth::AuthFeature;
use crate::server::servidor::errors::GeneralError;
use crate::server::servidor::errors::ServerError;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de logout (Logout)
pub fn logout_check(
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, &format!("Procesando Logout de {}", from));
    let user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;

    match AuthFeature::logout(&user_mgr, from) {
        Ok(_) => {
            drop(user_mgr);
            session_manager
                .lock()
                .map_err(|_| ServerError::LockError)?
                .disconnect_user(from);

            session_manager
                .lock()
                .map_err(|_| ServerError::LockError)?
                .user_list_update()
                .map_err(ServerError::Other)?;

            Ok(Message {
                header: Header {
                    msg_type: MsgType::LogoutResponse,
                    status: Some(200),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Logout exitoso".to_string()),
                )]),
            })
        }
        Err(_) => Ok(Message {
            header: Header {
                msg_type: MsgType::LogoutResponse,
                status: Some(500),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("No se hacer el logout, intentelo de nuevo".to_string()),
            )]),
        }),
    }
}
