use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::parser_json::get_string_field;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::log::prelude::*;
use crate::server::features::calls::CallFeature;
use crate::server::servidor::errors::{GeneralError, ServerError};
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de fin de llamada (CallEnd)
pub fn callend_check(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, &format!("Procesando CallEnd de {}", from));
    if let JsonValue::Object(fields) = &mensaje.body {
        let to =
            get_string_field(fields, "target").map_err(|e| ServerError::Other(e.to_string()))?;

        let user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;
        let mut lock = session_manager.lock().map_err(|_| ServerError::LockError)?;

        if !lock.are_in_call_together(from, &to) {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::CallEndResponse,
                    status: Some(403),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("No hay llamada activa con ese usuario".to_string()),
                )]),
            });
        }

        match CallFeature::call_end(&user_mgr, from, &to) {
            Ok(_) => {
                let end_message = Message {
                    header: Header {
                        msg_type: MsgType::CallEndResponse,
                        status: Some(200),
                    },
                    body: JsonValue::Object(vec![(
                        "from".to_string(),
                        JsonValue::String(from.to_string()),
                    )]),
                };
                let bytes_to_send = mensaje_a_bytes(&end_message);
                let _ = lock.send_message_to_user(&to, bytes_to_send.into_bytes());
                lock.clear_call_pair(from, &to);
                let _ = lock.user_list_update();

                // Devolver confirmación al remitente
                Ok(Message {
                    header: Header {
                        msg_type: MsgType::CallEndResponse,
                        status: Some(200),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String("Llamada finalizada".to_string()),
                    )]),
                })
            }
            Err(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::CallEndResponse,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Error al finalizar llamada".to_string()),
                )]),
            }),
        }
    } else {
        Ok(Message {
            header: Header {
                msg_type: MsgType::CallEndResponse,
                status: Some(400),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("Error al finalizar llamada".to_string()),
            )]),
        })
    }
}
