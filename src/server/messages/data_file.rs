use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::log::prelude::*;
use crate::server::servidor::errors::{GeneralError, ServerError};
use crate::server::state::session::SessionManager;
use std::sync::{Arc, Mutex};

/// Handler para DATA_FILE: envía mensaje al receptor y devuelve confirmación al emisor
pub fn handle_data_file(
    mensaje: Message,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, &format!("Procesando DATA_FILE de {}", from));
    if let JsonValue::Object(fields) = &mensaje.body {
        let filename = fields
            .iter()
            .find(|(k, _)| k == "filename")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.clone()),
                _ => None,
            })
            .ok_or_else(|| ServerError::Other("Falta filename".to_string()))?;
        let filesize = fields
            .iter()
            .find(|(k, _)| k == "filesize")
            .and_then(|(_, v)| match v {
                JsonValue::String(n) => Some(n.parse::<usize>().unwrap_or(0)),
                _ => None,
            })
            .ok_or_else(|| ServerError::Other("Falta filesize".to_string()))?;
        let to = fields
            .iter()
            .find(|(k, _)| k == "to")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.clone()),
                _ => None,
            })
            .ok_or_else(|| ServerError::Other("Falta to".to_string()))?;

        // Mensaje al receptor
        let to_msg = Message {
            header: Header {
                msg_type: MsgType::DataFile,
                status: Some(200),
            },
            body: JsonValue::Object(vec![
                ("filename".to_string(), JsonValue::String(filename.clone())),
                (
                    "filesize".to_string(),
                    JsonValue::String(filesize.to_string()),
                ),
                ("from".to_string(), JsonValue::String(from.to_string())),
            ]),
        };
        let sess_mgr = session_manager.lock().map_err(|_| ServerError::LockError)?;
        if !sess_mgr.are_in_call_together(from, &to) {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::DataFile,
                    status: Some(403),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("No hay llamada activa con ese usuario".to_string()),
                )]),
            });
        }
        let bytes_to_send = mensaje_a_bytes(&to_msg);
        sess_mgr.send_message_to_user(&to, bytes_to_send.into_bytes())?;

        // Mensaje de confirmación al emisor
        Ok(Message {
            header: Header {
                msg_type: MsgType::DataFile,
                status: Some(200),
            },
            body: JsonValue::Object(vec![
                ("filename".to_string(), JsonValue::String(filename)),
                (
                    "filesize".to_string(),
                    JsonValue::String(filesize.to_string()),
                ),
                ("to".to_string(), JsonValue::String(to)),
                ("result".to_string(), JsonValue::String("sent".to_string())),
            ]),
        })
    } else {
        Err(ServerError::Other("Body inválido para DATA_FILE".to_string()).into())
    }
}
