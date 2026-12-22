use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::parser_json::get_string_field;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::log::prelude::*;
use crate::server::features::signaling::SignalingFeature;
use crate::server::servidor::errors::GeneralError;
use crate::server::servidor::errors::ServerError;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;
use std::sync::{Arc, Mutex};

/// Maneja el mensaje de respuesta SDP de llamada (SDPAnswer)
pub fn sdpanswer_check(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: &str,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    log_info(&logger, &format!("Procesando SdpAnswer de {}", from));
    if let JsonValue::Object(fields) = &mensaje.body {
        let to = get_string_field(fields, "to").map_err(|e| ServerError::Other(e.to_string()))?;
        let sdp = get_string_field(fields, "sdp").map_err(|e| ServerError::Other(e.to_string()))?;

        let user_mgr = user_manager.lock().map_err(|_| ServerError::LockError)?;
        let sess_mgr = session_manager.lock().map_err(|_| ServerError::LockError)?;

        if !sess_mgr.are_in_call_together(from, &to) {
            return Ok(Message {
                header: Header {
                    msg_type: MsgType::SdpAnswer,
                    status: Some(403),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("No hay llamada activa con ese usuario".to_string()),
                )]),
            });
        }

        match SignalingFeature::sdp_answer(&user_mgr, from, &to, &sdp) {
            Ok(_) => {
                let answer_message = Message {
                    header: Header {
                        msg_type: MsgType::SdpAnswer,
                        status: None,
                    },
                    body: JsonValue::Object(vec![
                        ("from".to_string(), JsonValue::String(from.to_string())),
                        ("sdp".to_string(), JsonValue::String(sdp)),
                    ]),
                };
                let bytes_to_send = mensaje_a_bytes(&answer_message);
                sess_mgr.send_message_to_user(&to, bytes_to_send.into_bytes())?;

                Ok(Message {
                    header: Header {
                        msg_type: MsgType::SdpAnswer,
                        status: Some(200),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String("SDP valido y enviado con exito al emisor".to_string()),
                    )]),
                })
            }
            Err(_) => Ok(Message {
                header: Header {
                    msg_type: MsgType::SdpAnswer,
                    status: Some(400),
                },
                body: JsonValue::Object(vec![(
                    "message".to_string(),
                    JsonValue::String("Error en SDP answer".to_string()),
                )]),
            }),
        }
    } else {
        Ok(Message {
            header: Header {
                msg_type: MsgType::SdpAnswer,
                status: Some(400),
            },
            body: JsonValue::Object(vec![(
                "message".to_string(),
                JsonValue::String("Error en SDP answer".to_string()),
            )]),
        })
    }
}
