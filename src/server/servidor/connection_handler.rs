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
const AUTH_IDLE_TIMEOUT: Duration = Duration::from_secs(300);
const UNAUTH_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const TLS_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
enum ReadLineOutcome {
    Line(String),
    Eof,
    WouldBlock,
    TooLong,
    InvalidUtf8,
}

/// Completa el handshake TLS con un deadline global para mitigar slowloris.
fn complete_tls_handshake(
    tls_conn: &mut rustls::ServerConnection,
    tcp_stream: &mut TcpStream,
    timeout: Duration,
) -> Result<(), ServerError> {
    let deadline = Instant::now() + timeout;

    while tls_conn.is_handshaking() || tls_conn.wants_write() {
        let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
            return Err(ServerError::TLSHandshakeFailed(
                "Timeout global de handshake TLS".to_string(),
            ));
        };
        if remaining.is_zero() {
            return Err(ServerError::TLSHandshakeFailed(
                "Timeout global de handshake TLS".to_string(),
            ));
        }

        let _ = tcp_stream.set_read_timeout(Some(remaining));
        let _ = tcp_stream.set_write_timeout(Some(remaining));

        if tls_conn.wants_write() {
            match tls_conn.write_tls(tcp_stream) {
                Ok(_) => continue,
                Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(ref e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut =>
                {
                    if Instant::now() >= deadline {
                        return Err(ServerError::TLSHandshakeFailed(
                            "Timeout global de handshake TLS".to_string(),
                        ));
                    }
                    continue;
                }
                Err(e) => return Err(ServerError::TLSHandshakeFailed(e.to_string())),
            }
        }

        if tls_conn.wants_read() {
            match tls_conn.read_tls(tcp_stream) {
                Ok(0) => {
                    return Err(ServerError::TLSHandshakeFailed(
                        "EOF inesperado durante handshake TLS".to_string(),
                    ));
                }
                Ok(_) => {
                    if let Err(e) = tls_conn.process_new_packets() {
                        let _ = tls_conn.write_tls(tcp_stream);
                        return Err(ServerError::TLSHandshakeFailed(e.to_string()));
                    }
                }
                Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(ref e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut =>
                {
                    if Instant::now() >= deadline {
                        return Err(ServerError::TLSHandshakeFailed(
                            "Timeout global de handshake TLS".to_string(),
                        ));
                    }
                    continue;
                }
                Err(e) => return Err(ServerError::TLSHandshakeFailed(e.to_string())),
            }
            continue;
        }

        return Err(ServerError::TLSHandshakeFailed(
            "Estado inesperado en handshake TLS".to_string(),
        ));
    }

    Ok(())
}

/// Lee hasta `\n` acotando memoria en bytes durante la lectura y preservando parciales.
fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> Result<ReadLineOutcome, io::Error> {
    loop {
        let available = match reader.fill_buf() {
            Ok(data) => data,
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(ref e)
                if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut =>
            {
                return Ok(ReadLineOutcome::WouldBlock);
            }
            Err(e) => return Err(e),
        };

        if available.is_empty() {
            buf.clear();
            return Ok(ReadLineOutcome::Eof);
        }

        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if buf.len().saturating_add(take) > max_bytes {
                reader.consume(take);
                buf.clear();
                return Ok(ReadLineOutcome::TooLong);
            }
            buf.extend_from_slice(&available[..take]);
            reader.consume(take);
            let raw = std::mem::take(buf);
            return match String::from_utf8(raw) {
                Ok(s) => Ok(ReadLineOutcome::Line(s)),
                Err(_) => Ok(ReadLineOutcome::InvalidUtf8),
            };
        }

        let n = available.len();
        let remaining = max_bytes.saturating_sub(buf.len());
        if n > remaining {
            reader.consume(n);
            buf.clear();
            return Ok(ReadLineOutcome::TooLong);
        }
        buf.extend_from_slice(available);
        reader.consume(n);
    }
}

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
    let mut tls_conn =
        rustls::ServerConnection::new(tls_config).map_err(|e| ServerError::Other(e.to_string()))?;

    complete_tls_handshake(&mut tls_conn, &mut tcp_stream, TLS_HANDSHAKE_TIMEOUT)?;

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
    let mut line_buf = Vec::new();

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

        match read_bounded_line(&mut reader, &mut line_buf, MAX_LINE_BYTES) {
            Ok(ReadLineOutcome::Eof) => {
                log_info(&logger, "Cliente desconectado");
                break;
            }
            Ok(ReadLineOutcome::TooLong) => {
                log_error(&logger, "Mensaje excede tamaño máximo permitido");
                break;
            }
            Ok(ReadLineOutcome::InvalidUtf8) => {
                log_error(&logger, "Mensaje con UTF-8 inválido");
                break;
            }
            Ok(ReadLineOutcome::WouldBlock) => {}
            Ok(ReadLineOutcome::Line(line)) => {
                last_msg = Instant::now();
                let trimmed = line.trim_end();
                if trimmed.is_empty() {
                    continue;
                }

                let msg = match bytes_a_mensaje(trimmed.as_bytes()) {
                    Ok(m) => m,
                    Err(e) => {
                        log_error(&logger, &format!("Mensaje JSON inválido: {:?}", e));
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

    struct ChunkedReader {
        chunks: std::collections::VecDeque<Result<Vec<u8>, io::ErrorKind>>,
    }

    impl io::Read for ChunkedReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.chunks.pop_front() {
                Some(Ok(data)) => {
                    let n = data.len().min(buf.len());
                    buf[..n].copy_from_slice(&data[..n]);
                    if n < data.len() {
                        self.chunks.push_front(Ok(data[n..].to_vec()));
                    }
                    Ok(n)
                }
                Some(Err(kind)) => Err(io::Error::from(kind)),
                None => Ok(0),
            }
        }
    }

    #[test]
    fn test_idle_timeouts_unauth_shorter_than_auth() {
        assert!(UNAUTH_IDLE_TIMEOUT < AUTH_IDLE_TIMEOUT);
    }

    #[test]
    fn test_read_bounded_line_valid_and_fragmented() {
        use std::collections::VecDeque;

        let mock = ChunkedReader {
            chunks: VecDeque::from([
                Ok(b"{\"msg\":\"caf\xc3".to_vec()),
                Err(io::ErrorKind::WouldBlock),
                Ok(b"\xa9\"}\nsegunda\n".to_vec()),
            ]),
        };
        let mut reader = BufReader::new(mock);
        let mut buf = Vec::new();

        assert_eq!(
            read_bounded_line(&mut reader, &mut buf, 64).unwrap(),
            ReadLineOutcome::WouldBlock
        );
        assert_eq!(
            read_bounded_line(&mut reader, &mut buf, 64).unwrap(),
            ReadLineOutcome::Line("{\"msg\":\"café\"}\n".to_string())
        );
        assert_eq!(
            read_bounded_line(&mut reader, &mut buf, 64).unwrap(),
            ReadLineOutcome::Line("segunda\n".to_string())
        );
        assert_eq!(
            read_bounded_line(&mut reader, &mut buf, 64).unwrap(),
            ReadLineOutcome::Eof
        );
    }

    #[test]
    fn test_read_bounded_line_rejects_oversized_without_newline() {
        let oversized = vec![b'a'; 128];
        let mut reader = BufReader::new(oversized.as_slice());
        let mut buf = Vec::new();

        assert_eq!(
            read_bounded_line(&mut reader, &mut buf, 32).unwrap(),
            ReadLineOutcome::TooLong
        );
        assert!(buf.len() <= 32);

        let mut exact = vec![b'x'; 31];
        exact.push(b'\n');
        let mut exact_reader = BufReader::new(exact.as_slice());
        let mut exact_buf = Vec::new();
        assert_eq!(
            read_bounded_line(&mut exact_reader, &mut exact_buf, 32).unwrap(),
            ReadLineOutcome::Line(String::from_utf8(exact).unwrap())
        );
    }

    #[test]
    fn test_read_bounded_line_invalid_utf8_no_panic() {
        let data = [0xffu8, 0xfe, b'\n'];
        let mut reader = BufReader::new(data.as_slice());
        let mut buf = Vec::new();

        assert_eq!(
            read_bounded_line(&mut reader, &mut buf, 32).unwrap(),
            ReadLineOutcome::InvalidUtf8
        );
    }

    #[test]
    fn test_tls_handshake_global_timeout_slowloris() {
        use openssl::asn1::Asn1Time;
        use openssl::hash::MessageDigest;
        use openssl::pkey::PKey;
        use openssl::rsa::Rsa;
        use openssl::x509::{X509, X509NameBuilder};
        use rustls::pki_types::pem::PemObject;
        use rustls::pki_types::{CertificateDer, PrivateKeyDer};
        use std::net::TcpListener;
        use std::thread;

        let rsa = Rsa::generate(2048).unwrap();
        let pkey = PKey::from_rsa(rsa).unwrap();
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "localhost").unwrap();
        let name = name.build();
        let mut builder = X509::builder().unwrap();
        builder.set_version(2).unwrap();
        builder.set_subject_name(&name).unwrap();
        builder.set_issuer_name(&name).unwrap();
        builder.set_pubkey(&pkey).unwrap();
        builder
            .set_not_before(Asn1Time::days_from_now(0).unwrap().as_ref())
            .unwrap();
        builder
            .set_not_after(Asn1Time::days_from_now(1).unwrap().as_ref())
            .unwrap();
        builder.sign(&pkey, MessageDigest::sha256()).unwrap();
        let cert_der = CertificateDer::from(builder.build().to_der().unwrap());
        let key_pem = pkey.private_key_to_pem_pkcs8().unwrap();
        let mut key_reader = BufReader::new(&key_pem[..]);
        let key_der = PrivateKeyDer::from_pem_reader(&mut key_reader).unwrap();

        let tls_config = Arc::new(
            RustlsServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert_der], key_der)
            .unwrap(),
        );
        let mut tls_conn = rustls::ServerConnection::new(tls_config).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(addr).unwrap();
            for _ in 0..15 {
                if stream.write_all(&[0x16]).is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(40));
            }
        });

        let (mut server_stream, _) = listener.accept().unwrap();
        let start = Instant::now();
        let res = complete_tls_handshake(
            &mut tls_conn,
            &mut server_stream,
            Duration::from_millis(200),
        );
        let elapsed = start.elapsed();

        drop(server_stream);
        let _ = client.join();

        assert!(
            matches!(res, Err(ServerError::TLSHandshakeFailed(_))),
            "Se esperaba TLSHandshakeFailed, se obtuvo: {:?}",
            res
        );
        assert!(
            elapsed < Duration::from_secs(2),
            "El handshake tardó demasiado: {:?}",
            elapsed
        );
    }
}
