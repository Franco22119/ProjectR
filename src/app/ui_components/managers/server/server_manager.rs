use crate::server::servidor::errors::TlsError;
use openssl::pkey::PKey;
use openssl::pkey::Private;
use openssl::x509::X509;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::PrivateKeyDer;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, RootCertStore};
use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::{fs::File, io::BufReader, sync::Arc};

use crate::app::ui_components::main_ui::events::Event;
use crate::components::protocol::deserializer::bytes_a_mensaje;
use crate::components::protocol::message::{Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::config::ClientConfig as cl;
use crate::log::prelude::*;
use rustls::{ClientConnection, StreamOwned, pki_types::ServerName};

/// Manager encargado de la comunicación con el servidor de señalización.
pub struct ServerManager {
    tx_to_server: mpsc::Sender<Message>,
    rx_from_server: mpsc::Receiver<Message>,
}

impl ServerManager {
    /// Establece una conexión con el servidor de señalización.
    pub fn connect(config: &cl, log: Sender<LogMessage>) -> Result<Self, std::io::Error> {
        // Cargar certificado y clave privada del cliente (sin requerir ca.key en el cliente)
        let cert_pem = std::fs::read(&config.cert_path).map_err(|e| {
            std::io::Error::other(format!(
                "No se pudo leer certificado cliente '{}': {} (iniciá primero el servidor para aprovisionarlo)",
                config.cert_path, e
            ))
        })?;
        let key_pem = std::fs::read(&config.key_path).map_err(|e| {
            std::io::Error::other(format!(
                "No se pudo leer clave cliente '{}': {}",
                config.key_path, e
            ))
        })?;
        let cert = X509::from_pem(&cert_pem)
            .map_err(|e| std::io::Error::other(format!("Certificado cliente inválido: {:?}", e)))?;
        let key = PKey::private_key_from_pem(&key_pem)
            .map_err(|e| std::io::Error::other(format!("Clave cliente inválida: {:?}", e)))?;

        let addr = format!("{}:{}", config.server_ip, config.server_port);
        log_info(
            &log,
            &format!("Conectando al servidor de señalización en {}", addr),
        );

        let stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_millis(10)))?;

        // Canal UI → red
        let (tx_to_server, rx_to_server) = mpsc::channel::<Message>();
        // Canal red → UI
        let (tx_from_server, rx_from_server) = mpsc::channel::<Message>();

        // Tls Config
        let tls_config = build_tls_config_client(config, cert, key)
            .map_err(|e| std::io::Error::other(format!("{:?}", e)))?;
        let server_name = ServerName::try_from(config.server_dns.clone())
            .map_err(|e| std::io::Error::other(format!("{:?}", e)))?;
        let client_conn = ClientConnection::new(Arc::clone(&tls_config), server_name)
            .map_err(|e| std::io::Error::other(format!("{:?}", e)))?;
        let tls_stream: StreamOwned<ClientConnection, TcpStream> =
            StreamOwned::new(client_conn, stream);

        thread::spawn(move || {
            network_loop_single_thread(tls_stream, rx_to_server, tx_from_server, log.clone());
        });

        Ok(Self {
            tx_to_server,
            rx_from_server,
        })
    }

    /// Envía un mensaje al servidor de señalización.
    pub fn send(&self, msg: Message) {
        let _ = self.tx_to_server.send(msg);
    }

    /// Intenta recibir un mensaje del servidor de señalización.
    pub fn try_recv_message(&self) -> Option<Message> {
        self.rx_from_server.try_recv().ok()
    }

    /// Convierte un mensaje recibido del servidor en un evento
    pub fn message_to_event(msg: Message) -> Option<Event> {
        match msg.header.msg_type {
            MsgType::LoginResponse => {
                let status = msg.header.status.unwrap_or(500);
                let success = status == 200;
                let error_msg = if !success {
                    Self::extract_string(&msg.body, "message")
                } else {
                    None
                };
                Some(Event::ServerLoginResponse(success, error_msg))
            }
            MsgType::RegisterResponse => {
                let status = msg.header.status.unwrap_or(500);
                let success = status == 200;
                let error_msg = if !success {
                    Self::extract_string(&msg.body, "message")
                } else {
                    None
                };
                Some(Event::ServerRegisterResponse(success, error_msg))
            }
            MsgType::LogoutResponse => {
                let status = msg.header.status.unwrap_or(500);
                Some(Event::ServerLogoutResponse(status == 200))
            }
            MsgType::ListUsersResponse => {
                let users = Self::extract_users_list(&msg.body);
                Some(Event::ServerListUsersResponse(users))
            }
            MsgType::UserStateChanged => {
                if let (Some(username), Some(state)) = (
                    Self::extract_string(&msg.body, "username"),
                    Self::extract_string(&msg.body, "state"),
                ) {
                    Some(Event::ServerUserStateChanged(username, state))
                } else {
                    None
                }
            }
            MsgType::CallIncoming => {
                Self::extract_string(&msg.body, "from").map(Event::ServerCallIncoming)
            }
            MsgType::CallRequestResponse => {
                let status = msg.header.status.unwrap_or(500);
                let success = status == 200;
                let error_msg = if !success {
                    Self::extract_string(&msg.body, "message")
                } else {
                    None
                };
                Some(Event::ServerCallRequestResponse(success, error_msg))
            }
            MsgType::CallRequest => {
                let status = msg.header.status.unwrap_or(500);
                let success = status == 200;
                let error_msg = if !success {
                    Self::extract_string(&msg.body, "message")
                } else {
                    None
                };
                Some(Event::ServerCallRequestResponse(success, error_msg))
            }
            MsgType::CallResponseResult => {
                let accepted = Self::extract_bool(&msg.body, "accepted").unwrap_or(false);
                let msg_text = Self::extract_string(&msg.body, "message");
                Some(Event::ServerCallResponseResult(accepted, msg_text))
            }
            MsgType::CallResponse => {
                let accepted = Self::extract_bool(&msg.body, "accepted").unwrap_or(false);
                let msg_text = Self::extract_string(&msg.body, "message");
                Some(Event::ServerCallResponseResult(accepted, msg_text))
            }
            MsgType::CallEndResponse => {
                let status = msg.header.status.unwrap_or(500);
                Some(Event::ServerCallEndResponse(status == 200))
            }
            MsgType::SdpOffer => {
                if let (Some(from), Some(sdp)) = (
                    Self::extract_string(&msg.body, "from"),
                    Self::extract_string(&msg.body, "sdp"),
                ) {
                    Some(Event::ServerSdpOffer(from, sdp))
                } else {
                    None
                }
            }
            MsgType::SdpAnswer => {
                if let (Some(from), Some(sdp)) = (
                    Self::extract_string(&msg.body, "from"),
                    Self::extract_string(&msg.body, "sdp"),
                ) {
                    Some(Event::ServerSdpAnswer(from, sdp))
                } else {
                    None
                }
            }
            MsgType::DataFile => {
                if let (Some(from), Some(filename), Some(size)) = (
                    Self::extract_string(&msg.body, "from"),
                    Self::extract_string(&msg.body, "filename"),
                    Self::extract_string(&msg.body, "filesize"),
                ) {
                    if let Ok(size_parsed) = size.parse::<usize>() {
                        Some(Event::ServerDataFile(from, filename, size_parsed))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            MsgType::DataFileResponse => {
                if let (Some(to), Some(accepted)) = (
                    Self::extract_string(&msg.body, "to"),
                    Self::extract_bool(&msg.body, "accepted"),
                ) {
                    Some(Event::ServerDataFileResponse(to, accepted))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Funciones auxiliares para extraer datos del body JSON
    fn extract_string(body: &JsonValue, key: &str) -> Option<String> {
        if let JsonValue::Object(fields) = body {
            for (k, v) in fields {
                if k == key
                    && let JsonValue::String(s) = v
                {
                    return Some(s.clone());
                }
            }
        }
        None
    }
    /// Extrae un valor booleano del body JSON
    fn extract_bool(body: &JsonValue, key: &str) -> Option<bool> {
        if let JsonValue::Object(fields) = body {
            for (k, v) in fields {
                if k == key
                    && let JsonValue::Bool(b) = v
                {
                    return Some(*b);
                }
            }
        }
        None
    }
    /// Extrae la lista de usuarios del body JSON
    fn extract_users_list(body: &JsonValue) -> Vec<(String, String)> {
        let mut users = Vec::new();
        if let JsonValue::Object(fields) = body {
            for (k, v) in fields {
                if k == "users"
                    && let JsonValue::Array(arr) = v
                {
                    for item in arr {
                        if let JsonValue::Object(user_fields) = item {
                            let mut username = None;
                            let mut online = false;
                            for (uk, uv) in user_fields {
                                if uk == "username"
                                    && let JsonValue::String(s) = uv
                                {
                                    username = Some(s.clone());
                                } else if uk == "online"
                                    && let JsonValue::Bool(b) = uv
                                {
                                    online = *b;
                                }
                            }
                            if let Some(u) = username {
                                let state = if online { "online" } else { "ocupado" }.to_string();
                                users.push((u, state));
                            }
                        }
                    }
                }
            }
        }
        users
    }
}

/// Bucle de red que maneja la comunicación con el servidor en un solo hilo.
/// Este bucle lee mensajes desde el canal de salida (UI → red) y los envía al servidor,
/// y lee mensajes desde el servidor y los envía al canal de entrada (red → UI).
/// # Argumentos
/// * `stream` - Stream TLS con el servidor.
/// * `rx_outgoing` - Canal de recepción de mensajes desde la UI.
/// * `tx_incoming` - Canal de envío de mensajes hacia la UI.
///
fn network_loop_single_thread(
    mut stream: StreamOwned<ClientConnection, TcpStream>,
    rx_outgoing: mpsc::Receiver<Message>, // mensajería UI → red
    tx_incoming: mpsc::Sender<Message>,   // mensajería red → UI
    log: Sender<LogMessage>,
) {
    let mut buffer = [0u8; 4096];
    let mut partial_line = String::new();

    loop {
        while let Ok(msg) = rx_outgoing.try_recv() {
            let bytes = mensaje_a_bytes(&msg);

            if let Err(e) = stream.write_all(&bytes.into_bytes()) {
                log_error(&log, &format!("Error enviando al servidor: {:?}", e));
                return;
            }
            if let Err(e) = stream.flush() {
                log_error(&log, &format!("Error flushing al servidor: {:?}", e));
                return;
            }
        }

        match stream.read(&mut buffer) {
            Ok(0) => {
                log_info(&log, "Servidor cerró la conexión");
                let synthetic =
                    Message::with_status(MsgType::LogoutResponse, 200, JsonValue::Object(vec![]));
                let _ = tx_incoming.send(synthetic);
                return;
            }
            Ok(n) => {
                partial_line.push_str(&String::from_utf8_lossy(&buffer[..n]));

                while let Some(newline_pos) = partial_line.find('\n') {
                    let line = &partial_line[..newline_pos];
                    let trimmed = line.trim_end();

                    if !trimmed.is_empty() {
                        match bytes_a_mensaje(trimmed.as_bytes()) {
                            Ok(msg) => {
                                log_debug(
                                    &log,
                                    &format!(
                                        "Mensaje recibido del servidor: Tipo: {:?} Data: {:?}",
                                        msg.header.msg_type, msg.body
                                    ),
                                );
                                let _ = tx_incoming.send(msg);
                            }
                            Err(e) => {
                                log_error(
                                    &log,
                                    &format!("Error parseando mensaje del servidor: {:?}", e),
                                );
                            }
                        }
                    }

                    partial_line = partial_line[newline_pos + 1..].to_string();
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(e) => {
                log_error(&log, &format!("Error leyendo del servidor: {:?}", e));
                let synthetic =
                    Message::with_status(MsgType::LogoutResponse, 200, JsonValue::Object(vec![]));
                let _ = tx_incoming.send(synthetic);
                return;
            }
        }
    }
}

/// Construye una configuración TLS para el cliente utilizando mTLS.
/// Lee el certificado CA del archivo especificado en la configuración, y autentifica al cliente
/// Si estan autentificados por el mismo CA lo permite.
///
pub fn build_tls_config_client(
    cfg: &cl,
    client_cert: X509,
    client_key: PKey<Private>,
) -> Result<Arc<ClientConfig>, TlsError> {
    let mut root_store = RootCertStore::empty();
    let mut server_cert_reader = BufReader::new(File::open(&cfg.ca_crt_path).map_err(|e| {
        TlsError::CertificateLoadFailed(format!("No se pudo abrir cert_path: {:?}", e))
    })?);

    let server_certs: Vec<CertificateDer<'static>> =
        CertificateDer::pem_reader_iter(&mut server_cert_reader)
            .collect::<Result<_, _>>()
            .map_err(|e| {
                TlsError::CertificateLoadFailed(format!(
                    "Error parseando certs servidor PEM: {:?}",
                    e
                ))
            })?;

    for cert in server_certs {
        root_store
            .add(cert)
            .map_err(|e| TlsError::CertificateLoadFailed(format!("Root add fail: {:?}", e)))?;
    }

    // Convertir cert + key del cliente a tipos rustls
    let client_cert_pem = client_cert
        .to_pem()
        .map_err(|e| TlsError::CertificateLoadFailed(format!("Client PEM build fail: {:?}", e)))?;

    let cert_chain: Vec<CertificateDer<'static>> =
        CertificateDer::pem_reader_iter(&mut &client_cert_pem[..])
            .collect::<Result<_, _>>()
            .map_err(|e| {
                TlsError::CertificateLoadFailed(format!("Client cert parse fail: {:?}", e))
            })?;

    let key_pem = client_key
        .private_key_to_pem_pkcs8()
        .map_err(|e| TlsError::PrivateKeyLoadFailed(format!("Client key PEM fail: {:?}", e)))?;

    let mut key_reader = BufReader::new(&key_pem[..]);
    let key_der = PrivateKeyDer::from_pem_reader(&mut key_reader).map_err(|e| {
        TlsError::PrivateKeyLoadFailed(format!("Client key DER parse fail: {:?}", e))
    })?;

    // Crear ClientConfig con mTLS
    let tls_client_config = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_client_auth_cert(cert_chain, key_der)
        .map_err(|e| TlsError::PrivateKeyLoadFailed(format!("mTLS ClientConfig fail: {:?}", e)))?;

    Ok(Arc::new(tls_client_config))
}
