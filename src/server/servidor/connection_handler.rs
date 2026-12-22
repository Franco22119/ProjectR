use rustls::ServerConfig as RustlsServerConfig;
use rustls::StreamOwned;
use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::components::protocol::deserializer::bytes_a_mensaje;
use crate::components::protocol::message::*;
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::log::prelude::*;
use crate::server::servidor::errors::{ConnectionError, GeneralError, ServerError};

use crate::server::messages::callend::callend_check;
use crate::server::messages::callrequest::callrequest_check;
use crate::server::messages::callresponse::callresponse_check;
use crate::server::messages::data_file::handle_data_file;
use crate::server::messages::data_file_response::handle_data_file_response;
use crate::server::messages::list_users::list_users_check;
use crate::server::messages::login::login_check;
use crate::server::messages::logout::logout_check;
use crate::server::messages::register::register_check;
use crate::server::messages::sdpanswer::sdpanswer_check;
use crate::server::messages::sdpoffer::sdpoffer_check;
use crate::server::state::session::SessionManager;
use crate::server::state::user_manager::UserManager;

use std::sync::mpsc::RecvTimeoutError;

const MAX_LINE_BYTES: usize = 65_536;
const AUTH_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const UNAUTH_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

/// Garantiza limpieza de sesión y notificación al par incluso en salidas por error.
struct SessionGuard {
    username: Option<String>,
    session_manager: Arc<Mutex<SessionManager>>,
    logger: Sender<LogMessage>,
}

impl SessionGuard {
    fn clear_user(&mut self) {
        if let Some(old) = self.username.take()
            && let Ok(mut sess) = self.session_manager.lock()
        {
            sess.disconnect_user(&old);
            let _ = sess.user_list_update();
        }
    }

    fn as_deref(&self) -> Option<&str> {
        self.username.as_deref()
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        if let Some(username) = self.username.take() {
            log_info(&self.logger, &format!("Limpiando sesión de {}", username));
            if let Ok(mut sess) = self.session_manager.lock() {
                sess.disconnect_user(&username);
                let _ = sess.user_list_update();
            }
        }
    }
}

/// Maneja una conexión con un cliente.
pub fn handle_connection(
    mut tcp_stream: TcpStream,
    user_manager: Arc<Mutex<UserManager>>,
    session_manager: Arc<Mutex<SessionManager>>,
    tls_config: Arc<RustlsServerConfig>,
    logger: Sender<LogMessage>,
) -> Result<(), GeneralError> {
    // Timeout acotado para evitar slowloris durante el handshake TLS
    let _ = tcp_stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = tcp_stream.set_write_timeout(Some(Duration::from_secs(10)));

    let mut tls_conn =
        rustls::ServerConnection::new(tls_config).map_err(|e| ServerError::Other(e.to_string()))?;

    tls_conn
        .complete_io(&mut tcp_stream)
        .map_err(|e| ServerError::TLSHandshakeFailed(e.to_string()))?;

    // Timeout corto para multiplexar lectura y cola de mensajes salientes
    let _ = tcp_stream.set_read_timeout(Some(Duration::from_millis(50)));
    let _ = tcp_stream.set_write_timeout(Some(Duration::from_secs(5)));

    let tls_stream = StreamOwned::new(tls_conn, tcp_stream);

    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();

    let mut reader = BufReader::new(tls_stream);
    let mut guard = SessionGuard {
        username: None,
        session_manager: session_manager.clone(),
        logger: logger.clone(),
    };

    let mut last_msg = Instant::now();
    // Mantener el buffer fuera del loop para preservar lecturas parciales entre timeouts
    let mut line = String::new();

    loop {
        let idle_limit = if guard.as_deref().is_some() {
            AUTH_IDLE_TIMEOUT
        } else {
            UNAUTH_IDLE_TIMEOUT
        };
        if last_msg.elapsed() > idle_limit {
            if let Some(username) = guard.as_deref() {
                log_info(
                    &logger,
                    &format!("Desconectando cliente por inactividad: {}", username),
                );
            } else {
                log_info(
                    &logger,
                    "Desconectando cliente por inactividad: <desconocido>",
                );
            }
            break;
        }

        // Drenar mensajes pendientes salientes antes/entre lecturas
        while let Ok(bytes) = rx.try_recv() {
            let writer = reader.get_mut();
            writer
                .write_all(&bytes)
                .map_err(|e| ServerError::Other(e.to_string()))?;
            writer
                .flush()
                .map_err(|e| ServerError::Other(e.to_string()))?;
        }

        match reader.read_line(&mut line) {
            Ok(0) => {
                log_info(&logger, "Cliente desconectado");
                break;
            }
            Ok(_) => {
                if line.len() > MAX_LINE_BYTES {
                    log_error(&logger, "Mensaje excede tamaño máximo permitido");
                    break;
                }
                if !line.ends_with('\n') {
                    continue;
                }
                last_msg = Instant::now();
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    line.clear();
                    continue;
                }

                let msg = match bytes_a_mensaje(trimmed.as_bytes()) {
                    Ok(m) => m,
                    Err(e) => {
                        log_error(&logger, &format!("Mensaje JSON inválido: {:?}", e));
                        line.clear();
                        let err_resp = Message {
                            header: Header {
                                msg_type: MsgType::Error,
                                status: Some(400),
                            },
                            body: JsonValue::Object(vec![(
                                "message".to_string(),
                                JsonValue::String("JSON inválido".to_string()),
                            )]),
                        };
                        let resp_bytes = mensaje_a_bytes(&err_resp).into_bytes();
                        let writer = reader.get_mut();
                        let _ = writer.write_all(&resp_bytes);
                        let _ = writer.flush();
                        continue;
                    }
                };
                line.clear();

                let mut response = procesar_mensaje(
                    msg.clone(),
                    &user_manager,
                    &session_manager,
                    guard.as_deref(),
                    logger.clone(),
                )?;

                // REGISTER / LOGIN OK — conexión atómica evitando TOCTOU
                let is_auth_ok = (response.header.msg_type == MsgType::RegisterResponse
                    || response.header.msg_type == MsgType::LoginResponse)
                    && response.header.status == Some(200);
                if is_auth_ok
                    && let JsonValue::Object(fields) = &msg.body
                    && let Some(JsonValue::String(username)) =
                        fields.iter().find(|(k, _)| k == "username").map(|(_, v)| v)
                {
                    let mut sess = session_manager.lock().map_err(|_| ServerError::LockError)?;
                    if sess.get_user(username).is_some()
                        && guard.as_deref() != Some(username.as_str())
                    {
                        response = Message {
                            header: Header {
                                msg_type: response.header.msg_type,
                                status: Some(409),
                            },
                            body: JsonValue::Object(vec![(
                                "message".to_string(),
                                JsonValue::String("Usuario ya conectado".to_string()),
                            )]),
                        };
                    } else {
                        if let Some(old) = guard.username.take()
                            && old != *username
                        {
                            sess.disconnect_user(&old);
                        }
                        sess.connect_user(username.clone(), tx.clone());
                        guard.username = Some(username.clone());
                        sess.user_list_update()
                            .map_err(|e| ConnectionError::InternalError(e.to_string()))?;
                    }
                }

                // LOGOUT OK - Desconectar usuario pero mantener la conexión abierta
                if response.header.msg_type == MsgType::LogoutResponse
                    && response.header.status == Some(200)
                {
                    guard.clear_user();
                    let resp_bytes = mensaje_a_bytes(&response).into_bytes();
                    let writer = reader.get_mut();
                    let _ = writer.write_all(&resp_bytes);
                    let _ = writer.flush();
                    continue;
                }

                let resp_bytes = mensaje_a_bytes(&response).into_bytes();
                let writer = reader.get_mut();
                writer
                    .write_all(&resp_bytes)
                    .map_err(|e| ServerError::Other(e.to_string()))?;
                writer
                    .flush()
                    .map_err(|e| ServerError::Other(e.to_string()))?;
            }
            Err(ref e)
                if e.kind() == io::ErrorKind::WouldBlock
                    || e.kind() == io::ErrorKind::TimedOut =>
            {
                if line.len() > MAX_LINE_BYTES {
                    log_error(&logger, "Mensaje parcial excede tamaño máximo permitido");
                    break;
                }
            }
            Err(e) => {
                log_info(&logger, &format!("Error de lectura en conexión: {}", e));
                break;
            }
        }

        match rx.recv_timeout(Duration::from_millis(10)) {
            Ok(bytes) => {
                let writer = reader.get_mut();
                writer
                    .write_all(&bytes)
                    .map_err(|e| ServerError::Other(e.to_string()))?;
                writer
                    .flush()
                    .map_err(|e| ServerError::Other(e.to_string()))?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    Ok(())
}

/// Procesa un mensaje entrante y devuelve una respuesta adecuada.
fn procesar_mensaje(
    mensaje: Message,
    user_manager: &Arc<Mutex<UserManager>>,
    session_manager: &Arc<Mutex<SessionManager>>,
    from: Option<&str>,
    logger: Sender<LogMessage>,
) -> Result<Message, GeneralError> {
    let logger_clone = logger.clone();

    match mensaje.header.msg_type {
        MsgType::Login => login_check(mensaje, user_manager, session_manager, logger_clone),
        MsgType::Register => register_check(mensaje, user_manager, logger_clone),
        _ => {
            let Some(from) = from else {
                return Ok(Message {
                    header: Header {
                        msg_type: MsgType::Error,
                        status: Some(401),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String("No autenticado".to_string()),
                    )]),
                });
            };
            match mensaje.header.msg_type {
                MsgType::Logout => logout_check(user_manager, session_manager, from, logger_clone),
                MsgType::ListUsers => list_users_check(session_manager, logger_clone),
                MsgType::CallRequest => {
                    callrequest_check(mensaje, user_manager, session_manager, from, logger_clone)
                }
                MsgType::CallResponse => {
                    callresponse_check(mensaje, user_manager, session_manager, from, logger_clone)
                }
                MsgType::CallEnd => {
                    callend_check(mensaje, user_manager, session_manager, from, logger_clone)
                }
                MsgType::SdpOffer => {
                    sdpoffer_check(mensaje, user_manager, session_manager, from, logger_clone)
                }
                MsgType::SdpAnswer => {
                    sdpanswer_check(mensaje, user_manager, session_manager, from, logger_clone)
                }
                MsgType::DataFile => handle_data_file(mensaje, session_manager, from, logger_clone),
                MsgType::DataFileResponse => {
                    handle_data_file_response(mensaje, session_manager, from, logger_clone)
                }
                _ => Ok(Message {
                    header: Header {
                        msg_type: MsgType::Error,
                        status: Some(400),
                    },
                    body: JsonValue::Object(vec![(
                        "message".to_string(),
                        JsonValue::String("Tipo de mensaje no soportado".to_string()),
                    )]),
                }),
            }
        }
    }
}

/// Envía una actualización de la lista de usuarios a todos los usuarios conectados.
pub fn update_user_list_broadcast(
    session_manager: &Arc<Mutex<SessionManager>>,
) -> Result<(), GeneralError> {
    let sess = session_manager.lock().map_err(|_| ServerError::LockError)?;

    match sess.user_list_update() {
        Ok(_) => Ok(()),
        Err(e) => Err(ServerError::Other(e))?,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn test_unauthenticated_commands_rejected_401() {
        let id: u64 = rand::random();
        let db = std::env::temp_dir()
            .join(format!("projectr_conn_test_{}.txt", id))
            .to_string_lossy()
            .to_string();
        let um = Arc::new(Mutex::new(UserManager::new(&db)));
        let sm = Arc::new(Mutex::new(SessionManager::new()));
        let (log_tx, _log_rx) = channel();

        for msg_type in [
            MsgType::ListUsers,
            MsgType::CallRequest,
            MsgType::CallResponse,
            MsgType::CallEnd,
            MsgType::SdpOffer,
            MsgType::SdpAnswer,
            MsgType::DataFile,
            MsgType::DataFileResponse,
        ] {
            let msg = Message {
                header: Header {
                    msg_type,
                    status: None,
                },
                body: JsonValue::Object(vec![]),
            };
            let resp = procesar_mensaje(msg, &um, &sm, None, log_tx.clone()).unwrap();
            assert_eq!(resp.header.status, Some(401));
        }
    }
}
