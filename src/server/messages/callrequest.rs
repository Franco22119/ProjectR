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

/// Maneja el mensaje de solicitud de llamada (CallRequest)
pub fn callrequest_check(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, &format!("Procesando CallRequest de {}", from));
    if let JsonValue::Object(fields) = &mensaje.body {
        let to =
            get_string_field(fields, "target").map_err(|e| ServerError::Other(e.to_string()))?;

        let user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;
        let mut sess_mgr = session_manager.lock().map_err(|_| ServerError::LockError)?;

        if from == to {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::CallRequest,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("No podés llamarte a vos mismo".to_string()),
                )]),
            });
        }

        if sess_mgr.get_user(&to).is_none() {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::CallRequest,
                    status: Some(404),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("El usuario destino no está conectado".to_string()),
                )]),
            });
        }

        if sess_mgr.is_user_busy(from) || sess_mgr.is_user_busy(&to) {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::CallRequest,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("El usuario está ocupado".to_string()),
                )]),
            });
        }

        match CallFeature::call_request(&user_mgr, from, &to) {
            Ok(_) => {
                let incoming_call_message = Message {
                    header: Header {
                        msg_type: MsgType::CallIncoming,
                        status: None,
                    },
                    body: JsonValue::Object(vec![
                        ("from".to_string(), JsonValue::String(from.to_string())),
                        ("target".to_string(), JsonValue::String(to.clone())),
                    ]),
                };
                let bytes_to_send = mensaje_a_bytes(&incoming_call_message);
                if sess_mgr
                    .send_message_to_user(&to, bytes_to_send.into_bytes())
                    .is_err()
                {
                    return Ok(Message {
                        header: Header {
                            msg_type: MsgType::CallRequest,
                            status: Some(404),
                        },
                        body: JsonValue::Object(vec![(
                            "message".to_string(),
                            JsonValue::String("El usuario destino no está conectado".to_string()),
                        )]),
                    });
                }

                sess_mgr.set_pending_call_from(&to, Some(from.to_string()));
                sess_mgr.set_in_call(from, true);
                let _ = sess_mgr.user_list_update();

                Ok(Message {
                    header: Header {
                        msg_type: MsgType::CallRequest,
                        status: Some(200),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String("Solicitud enviada".to_string()),
                    )]),
                })
            }
            Err(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::CallRequest,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Error en solicitud de llamada".to_string()),
                )]),
            }),
        }
    } else {
        Ok(Message {
            header: Header {
                msg_type: MsgType::CallRequest,
                status: Some(400),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("Error en solicitud de llamada".to_string()),
            )]),
        })
    }
}
