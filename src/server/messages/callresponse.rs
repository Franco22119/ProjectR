use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::parser_json::{get_bool_field, get_string_field};
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::log::prelude::*;
use crate::server::features::calls::CallFeature;
use crate::server::servidor::errors::GeneralError;
use crate::server::servidor::errors::ServerError;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de respuesta de llamada (CallResponse)
pub fn callresponse_check(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, &format!("Procesando CallResponse de {}", from));
    if let JsonValue::Object(fields) = &mensaje.body {
        let call_from =
            get_string_field(fields, "from").map_err(|e| ServerError::Other(e.to_string()))?;
        let accepted =
            get_bool_field(fields, "accepted").map_err(|e| ServerError::Other(e.to_string()))?;

        let user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;
        let mut lock = session_manager.lock().map_err(|_| ServerError::LockError)?;

        let has_pending = lock
            .get_user(from)
            .and_then(|u| u.pending_call_from.as_deref())
            == Some(call_from.as_str());
        if !has_pending {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::CallResponse,
                    status: Some(403),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("No hay llamada pendiente de ese usuario".to_string()),
                )]),
            });
        }

        match CallFeature::call_response(&user_mgr, from, &call_from, accepted) {
            Ok(_) => {
                if accepted {
                    lock.set_in_call(from, true);
                    lock.set_in_call(&call_from, true);
                    lock.set_active_peer(from, Some(call_from.clone()));
                    lock.set_active_peer(&call_from, Some(from.to_string()));
                    lock.set_pending_call_from(from, None);
                } else {
                    lock.clear_call_pair(from, &call_from);
                }

                let response_message = Message {
                    header: Header {
                        msg_type: MsgType::CallResponse,
                        status: None,
                    },
                    body: JsonValue::Object(vec![
                        ("from".to_string(), JsonValue::String(from.to_string())),
                        ("accepted".to_string(), JsonValue::Bool(accepted)),
                    ]),
                };
                let bytes_to_send = mensaje_a_bytes(&response_message);
                if lock
                    .send_message_to_user(&call_from, bytes_to_send.into_bytes())
                    .is_err()
                {
                    lock.clear_call_pair(from, &call_from);
                }
                let _ = lock.user_list_update();

                let ack_text = if accepted {
                    "Aceptacion enviada"
                } else {
                    "Rechazo enviado"
                };

                Ok(Message {
                    header: Header {
                        msg_type: MsgType::CallResponse,
                        status: Some(200),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String(ack_text.to_string()),
                    )]),
                })
            }
            Err(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::CallResponse,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Error en respuesta de llamada".to_string()),
                )]),
            }),
        }
    } else {
        Ok(Message {
            header: Header {
                msg_type: MsgType::CallResponse,
                status: Some(400),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("Error en respuesta de llamada".to_string()),
            )]),
        })
    }
}
