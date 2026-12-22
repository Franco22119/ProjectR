use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::log::prelude::*;
use crate::server::servidor::errors::{GeneralError, ServerError};
use crate::server::state::session::SessionManager;
use std::sync::{Arc, Mutex};

pub fn handle_data_file_response(
    mensaje: Message,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(
        &logger,
        &format!("Procesando DATA_FILE_RESPONSE de {}", from),
    );
    if let JsonValue::Object(fields) = &mensaje.body {
        let accepted = fields
            .iter()
            .find(|(k, _)| k == "accepted")
            .and_then(|(_, v)| match v {
                JsonValue::Bool(b) => Some(*b),
                _ => None,
            })
            .ok_or_else(|| ServerError::Other("Falta accepted".to_string()))?;
        let to = fields
            .iter()
            .find(|(k, _)| k == "to")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.clone()),
                _ => None,
            })
            .ok_or_else(|| ServerError::Other("Falta to".to_string()))?;

        // Mensaje al emisor (se incluye "to" para que el cliente lo procese)
        let response_msg = Message {
            header: Header {
                msg_type: MsgType::DataFileResponse,
                status: Some(if accepted { 200 } else { 403 }),
            },
            body: JsonValue::Object(vec![
                ("accepted".to_string(), JsonValue::Bool(accepted)),
                ("to".to_string(), JsonValue::String(from.to_string())),
            ]),
        };
        let sess_mgr = session_manager.lock().map_err(|_| ServerError::LockError)?;
        if !sess_mgr.are_in_call_together(from, &to) {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::DataFileResponse,
                    status: Some(403),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("No hay llamada activa con ese usuario".to_string()),
                )]),
            });
        }
        let bytes_to_send = mensaje_a_bytes(&response_msg);
        sess_mgr.send_message_to_user(&to, bytes_to_send.into_bytes())?;

        // Mensaje de confirmación al receptor
        Ok(Message {
            header: Header {
                msg_type: MsgType::DataFileResponse,
                status: Some(201),
            },
            body: JsonValue::Object(vec![
                (
                    "result".to_string(),
                    JsonValue::String(if accepted { "accepted" } else { "rejected" }.to_string()),
                ),
                ("to".to_string(), JsonValue::String(to)),
            ]),
        })
    } else {
        Err(ServerError::Other("Body inválido para DATA_FILE_RESPONSE".to_string()).into())
    }
}
