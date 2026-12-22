use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::log::prelude::*;
use crate::server::servidor::errors::GeneralError;
use crate::server::state::session::SessionManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de lista de usuarios (ListUsers)
pub fn list_users_check(
    session_manager: &Arc<Mutex<SessionManager>>,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, "Procesando ListUsers");
    let sess = session_manager
        .lock()
        .map_err(|_| crate::server::servidor::errors::ServerError::LockError)?;

    let mut users_list = Vec::new();
    for user in sess.list_connected() {
        users_list.push(JsonValue::Object(vec![
            (
                "username".to_string(),
                JsonValue::String(user.username.clone()),
            ),
            ("online".to_string(), JsonValue::Bool(!user.in_call)),
        ]));
    }

    Ok(Message {
        header: Header {
            msg_type: MsgType::ListUsersResponse,
            status: Some(200),
        },
        body: JsonValue::Object(vec![("users".to_string(), JsonValue::Array(users_list))]),
    })
}
