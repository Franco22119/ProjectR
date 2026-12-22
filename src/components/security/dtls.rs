use crate::components::security::errors::SecurityError;
use crate::components::security::fingerprint::{compute_fingerprint, validate_remote_fingerprint};
use crate::components::security::udp_manual_channel::ManualUdpChannel;
use crate::log::prelude::*;
use openssl::pkey::{PKey, Private};
use openssl::ssl::{HandshakeError, SslContext, SslMethod, SslStream, SslVerifyMode, SslVersion};
use openssl::x509::X509;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

const DTLS_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

pub struct SrtpKeyingMaterial {
    pub client_key: [u8; 16],
    pub server_key: [u8; 16],
    pub client_salt: [u8; 14],
    pub server_salt: [u8; 14],
}

pub struct DtlsConn {
    pub stream: SslStream<ManualUdpChannel>,
    pub remote_addr: SocketAddr,
    pub channel: Sender<Vec<u8>>,
    logger: Sender<LogMessage>,
}

fn build_dtls_context(
    cert: &X509,
    key: &PKey<Private>,
    is_server: bool,
) -> Result<SslContext, SecurityError> {
    let method = if is_server {
        SslMethod::dtls_server()
    } else {
        SslMethod::dtls_client()
    };
    let mut ctx = SslContext::builder(method)
        .map_err(|e| SecurityError::Validation(format!("DTLS ctx builder: {:?}", e)))?;

    ctx.set_min_proto_version(Some(SslVersion::DTLS1_2))
        .map_err(|e| SecurityError::Validation(format!("DTLS min version: {:?}", e)))?;
    ctx.set_max_proto_version(Some(SslVersion::DTLS1_2))
        .map_err(|e| SecurityError::Validation(format!("DTLS max version: {:?}", e)))?;
    ctx.set_tlsext_use_srtp("SRTP_AES128_CM_SHA1_80")
        .map_err(|e| SecurityError::Validation(format!("DTLS set_tlsext_use_srtp: {:?}", e)))?;
    ctx.set_certificate(cert)
        .map_err(|e| SecurityError::Validation(format!("DTLS set_certificate: {:?}", e)))?;
    ctx.set_private_key(key)
        .map_err(|e| SecurityError::Validation(format!("DTLS set_private_key: {:?}", e)))?;
    ctx.check_private_key()
        .map_err(|e| SecurityError::Validation(format!("DTLS check_private_key: {:?}", e)))?;

    // WebRTC: exigir certificado del par (client y server) y validar su fingerprint SHA-256 contra SDP.
    let mode = if is_server {
        SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT
    } else {
        SslVerifyMode::PEER
    };
    ctx.set_verify_callback(mode, |_, _| true);

    Ok(ctx.build())
}

fn complete_handshake(
    mut pending: Result<SslStream<ManualUdpChannel>, HandshakeError<ManualUdpChannel>>,
    role: &str,
    timeout: Duration,
    logger: &Sender<LogMessage>,
) -> Result<SslStream<ManualUdpChannel>, SecurityError> {
    let deadline = Instant::now() + timeout;
    loop {
        match pending {
            Ok(dtls_stream) => {
                log_info(logger, &format!("[DTLS {}] handshake COMPLETADO", role));
                return Ok(dtls_stream);
            }
            Err(HandshakeError::WouldBlock(next)) => {
                if Instant::now() >= deadline {
                    return Err(SecurityError::Validation(format!(
                        "DTLS {} handshake timeout",
                        role
                    )));
                }
                thread::sleep(Duration::from_millis(5));
                pending = next.handshake();
            }
            Err(e) => {
                log_error(
                    logger,
                    &format!("[DTLS {}] handshake FAILED → {:?}", role, e),
                );
                return Err(SecurityError::Validation(format!(
                    "DTLS {} handshake: {:?}",
                    role, e
                )));
            }
        }
    }
}

impl DtlsConn {
    /// Inicia una conexión DTLS 1.2 en rol cliente sobre un socket UDP existente,
    /// exigiendo validación de fingerprint SHA-256 si `expected_fp` está presente.
    pub fn client(
        socket: UdpSocket,
        remote: SocketAddr,
        cert: &X509,
        key: &PKey<Private>,
        expected_fp: Option<&str>,
        logger: Sender<LogMessage>,
    ) -> Result<Self, SecurityError> {
        log_info(
            &logger,
            &format!("[DTLS CLIENT] → iniciando handshake con {:?}", remote),
        );

        let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
        let _ = socket.set_write_timeout(Some(Duration::from_millis(500)));

        let ctx = build_dtls_context(cert, key, false)?;
        let max_attempts = 6;
        let per_attempt_timeout = Duration::from_millis(2500);
        let mut last_err = None;

        for attempt in 1..=max_attempts {
            let sock_clone = socket
                .try_clone()
                .map_err(|e| SecurityError::Validation(format!("DTLS socket clone: {}", e)))?;
            let (tx, rx) = channel();
            let mode = Arc::new(AtomicU8::new(0));
            let channel = ManualUdpChannel::new(sock_clone, rx, remote, mode.clone());

            let ssl = openssl::ssl::Ssl::new(&ctx)
                .map_err(|e| SecurityError::Validation(format!("DTLS Ssl::new: {:?}", e)))?;

            match complete_handshake(ssl.connect(channel), "CLIENT", per_attempt_timeout, &logger) {
                Ok(stream) => {
                    mode.store(1, Ordering::SeqCst);
                    let conn = Self {
                        stream,
                        remote_addr: remote,
                        channel: tx,
                        logger,
                    };

                    if let Some(expected) = expected_fp {
                        let remote_fp = conn.peer_fingerprint()?;
                        validate_remote_fingerprint(expected, &remote_fp)?;
                        log_info(&conn.logger, "[DTLS CLIENT] fingerprint remoto verificado");
                    }

                    return Ok(conn);
                }
                Err(e) => {
                    log_info(
                        &logger,
                        &format!(
                            "[DTLS CLIENT] intento {}/{} falló ({}), reintentando...",
                            attempt, max_attempts, e
                        ),
                    );
                    last_err = Some(e);
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            SecurityError::Validation("DTLS CLIENT handshake timeout".to_string())
        }))
    }

    /// Acepta una conexión DTLS 1.2 en rol servidor exigiendo certificado del cliente
    /// y validando su fingerprint SHA-256 si `expected_fp` está presente.
    pub fn server(
        socket: UdpSocket,
        remote: SocketAddr,
        cert: &X509,
        key: &PKey<Private>,
        expected_fp: Option<&str>,
        logger: Sender<LogMessage>,
    ) -> Result<Self, SecurityError> {
        log_info(
            &logger,
            &format!(
                "[DTLS SERVER] ROL ICE = CONTROLLED | ESPERANDO {:?}",
                remote
            ),
        );

        let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
        let _ = socket.set_write_timeout(Some(Duration::from_millis(500)));

        let (tx, rx) = channel();
        let mode = Arc::new(AtomicU8::new(0));
        let channel = ManualUdpChannel::new(socket, rx, remote, mode.clone());

        let ctx = build_dtls_context(cert, key, true)?;
        let ssl = openssl::ssl::Ssl::new(&ctx)
            .map_err(|e| SecurityError::Validation(format!("DTLS Ssl::new: {:?}", e)))?;

        let stream = complete_handshake(
            ssl.accept(channel),
            "SERVER",
            DTLS_HANDSHAKE_TIMEOUT,
            &logger,
        )?;
        mode.store(1, Ordering::SeqCst);

        let conn = Self {
            stream,
            remote_addr: remote,
            channel: tx,
            logger,
        };

        if let Some(expected) = expected_fp {
            let remote_fp = conn.peer_fingerprint()?;
            validate_remote_fingerprint(expected, &remote_fp)?;
            log_info(&conn.logger, "[DTLS SERVER] fingerprint remoto verificado");
        }

        Ok(conn)
    }

    /// Envía datos protegidos sobre la sesión DTLS.
    pub fn send(&mut self, data: &[u8]) -> Result<(), SecurityError> {
        log_debug(&self.logger, &format!("[DTLS SEND] → {} bytes", data.len()));
        self.stream
            .write_all(data)
            .map_err(|e| SecurityError::Validation(format!("DTLS send: {:?}", e)))?;
        Ok(())
    }

    /// Procesa un paquete DTLS entrante sin bloquear el hilo llamador.
    pub fn process_dtls_packet(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>, SecurityError> {
        self.channel
            .send(ciphertext.to_vec())
            .map_err(|e| SecurityError::Validation(format!("DTLS channel send: {:?}", e)))?;

        let mut app_data = Vec::new();
        let mut buf = [0u8; 2048];

        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    log_debug(&self.logger, &format!("[DTLS RECV] → {} bytes", n));
                    app_data.extend_from_slice(&buf[..n]);
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => {
                    log_error(&self.logger, &format!("[DTLS RECV] FAILED → {:?}", e));
                    return Err(SecurityError::Validation(format!("DTLS read: {:?}", e)));
                }
            }
        }

        Ok(app_data)
    }

    /// Obtiene el fingerprint SHA-256 del certificado del peer remoto.
    pub fn peer_fingerprint(&self) -> Result<String, SecurityError> {
        let ssl = self.stream.ssl();
        let cert_remote: X509 = ssl
            .peer_certificate()
            .ok_or_else(|| SecurityError::Validation("Peer no envió certificado".into()))?;

        log_info(&self.logger, "[DTLS] fingerprint remoto listo");

        compute_fingerprint(&cert_remote)
    }

    /// Exporta el material criptográfico SRTP derivado de la sesión DTLS actual.
    pub fn export_srtp_keying_material(&self) -> Result<SrtpKeyingMaterial, SecurityError> {
        let ssl = self.stream.ssl();
        let mut buf = [0u8; 60];

        ssl.export_keying_material(&mut buf, "EXTRACTOR-dtls_srtp", None)
            .map_err(|e| SecurityError::Validation(format!("export_keying_material: {:?}", e)))?;

        let mut client_key = [0u8; 16];
        let mut server_key = [0u8; 16];
        let mut client_salt = [0u8; 14];
        let mut server_salt = [0u8; 14];

        client_key.copy_from_slice(&buf[0..16]);
        server_key.copy_from_slice(&buf[16..32]);
        client_salt.copy_from_slice(&buf[32..46]);
        server_salt.copy_from_slice(&buf[46..60]);

        Ok(SrtpKeyingMaterial {
            client_key,
            server_key,
            client_salt,
            server_salt,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::security::certificate::generate_ephemeral_dtls_cert;
    use std::net::UdpSocket;
    use std::sync::mpsc::channel;
    use std::thread;

    #[test]
    fn test_use_send_recv_dtls() {
        let (cert_c, key_c) = generate_ephemeral_dtls_cert().unwrap();
        let (cert_s, key_s) = generate_ephemeral_dtls_cert().unwrap();
        let fp_c = compute_fingerprint(&cert_c).unwrap();
        let fp_s = compute_fingerprint(&cert_s).unwrap();

        let client_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();

        let client_addr = client_socket.local_addr().unwrap();
        let server_addr = server_socket.local_addr().unwrap();
        client_socket.connect(server_addr).unwrap();
        server_socket.connect(client_addr).unwrap();

        let server_recv_sock = server_socket.try_clone().unwrap();
        let (tx, _rx) = channel();
        let tx_c = tx.clone();

        let handle = thread::spawn(move || {
            let mut dtls_server =
                DtlsConn::server(server_socket, client_addr, &cert_s, &key_s, Some(&fp_c), tx)
                    .unwrap();
            let mut buf = [0u8; 1500];
            let (n, _) = server_recv_sock.recv_from(&mut buf).unwrap();
            let msg = dtls_server.process_dtls_packet(&buf[..n]).unwrap();
            assert_eq!(msg, b"hola DTLS seguro");
        });

        let mut dtls_client =
            DtlsConn::client(client_socket, server_addr, &cert_c, &key_c, Some(&fp_s), tx_c)
                .unwrap();

        dtls_client.send(b"hola DTLS seguro").unwrap();
        handle.join().unwrap();
    }

    #[test]
    fn test_dtls_rejects_mismatched_fingerprint() {
        let (cert_c, key_c) = generate_ephemeral_dtls_cert().unwrap();
        let (cert_s, key_s) = generate_ephemeral_dtls_cert().unwrap();
        let fp_c = compute_fingerprint(&cert_c).unwrap();

        let client_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let client_addr = client_socket.local_addr().unwrap();
        let server_addr = server_socket.local_addr().unwrap();
        client_socket.connect(server_addr).unwrap();
        server_socket.connect(client_addr).unwrap();

        let (tx, _rx) = channel();
        let tx_c = tx.clone();
        let handle = thread::spawn(move || {
            let _ = DtlsConn::server(server_socket, client_addr, &cert_s, &key_s, Some(&fp_c), tx);
        });

        let res = DtlsConn::client(
            client_socket,
            server_addr,
            &cert_c,
            &key_c,
            Some("00:11:22:33"),
            tx_c,
        );
        assert!(res.is_err());
        let _ = handle.join();
    }

    #[test]
    fn test_dtls_client_retries_when_server_starts_late() {
        let (cert_c, key_c) = generate_ephemeral_dtls_cert().unwrap();
        let (cert_s, key_s) = generate_ephemeral_dtls_cert().unwrap();
        let fp_c = compute_fingerprint(&cert_c).unwrap();
        let fp_s = compute_fingerprint(&cert_s).unwrap();

        let client_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let client_addr = client_socket.local_addr().unwrap();
        let server_addr = server_socket.local_addr().unwrap();
        client_socket.connect(server_addr).unwrap();
        server_socket.connect(client_addr).unwrap();

        let (tx, _rx) = channel();
        let tx_c = tx.clone();

        let handle = thread::spawn(move || {
            // Simular que el peer controlled tarda 300ms en cerrar ICE e iniciar DTLS server
            thread::sleep(Duration::from_millis(300));
            DtlsConn::server(server_socket, client_addr, &cert_s, &key_s, Some(&fp_c), tx)
                .unwrap();
        });

        let res =
            DtlsConn::client(client_socket, server_addr, &cert_c, &key_c, Some(&fp_s), tx_c);
        assert!(res.is_ok(), "DTLS client debe completar al reintentar: {:?}", res.err());
        handle.join().unwrap();
    }
}
