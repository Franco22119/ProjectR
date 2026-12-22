// Estructura de checklist de pares candidatos, selección de los mejores y más.
use crate::components::connecting::candidate_pairs::CandidatePair;
use crate::components::connecting::errors::ConnectivityCheckError;
use crate::components::connecting::stun_message::{StunBindingRequest, StunBindingResponse};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};

/// Manejador de mensajes STUN para las comprobaciones de conectividad ICE.
///
/// Permite enviar y recibir Binding Requests y Responses,
/// así como validar los mensajes recibidos según las credenciales locales y remotas.
/// # Campos
/// * `local_pwd`: Contraseña local para la autenticación STUN.
///
/// * `local_ufrag`: Nombre de usuario local para la autenticación STUN.
///
/// # Métodos
/// * `new(local_ufrag: String, local_pwd: String) -> Self`: Crea un nuevo handler STUN con las credenciales locales.
///
/// * `send_binding_request(&mut self, socket: &UdpSocket, pair: &CandidatePair, remote_ufrag: String) -> Result<(), ConnectivityCheckError>`: Envía un Binding Request a través del socket UDP.
///
/// * `send_binding_request_with_use_candidate(&mut self, socket: &UdpSocket, pair: &CandidatePair, remote_ufrag: String) -> Result<(), ConnectivityCheckError>`: Envía un Binding Request con el atributo USE-CANDIDATE.
///
/// * `send_binding_response(&mut self, socket: &UdpSocket, tx_id: [u8; 12], pair: &CandidatePair) -> Result<(), ConnectivityCheckError>`: Envía un Binding Response.
///
/// * `validar_binding_request_remoto(&mut self, data: &[u8], remote_ufrag: String, remote_pwd: String) -> Result<StunBindingRequest, ConnectivityCheckError>`: Valida un Binding Request recibido.
///
/// * `validar_binding_response_remoto(&mut self, data: &[u8], remote_pwd: String) -> Result<StunBindingResponse, ConnectivityCheckError>`: Valida un Binding Response recibido.
#[derive(Debug, Clone)]
pub struct StunHandler {
    local_pwd: String,
    local_ufrag: String,
}

impl StunHandler {
    /// Crea un nuevo handler STUN con las credenciales locales.
    pub fn new(local_ufrag: String, local_pwd: String) -> Self {
        StunHandler {
            local_pwd,
            local_ufrag,
        }
    }

    /// Envía un Binding Request a través del socket UDP (RFC 8445: firmado con remote_pwd).
    pub fn send_binding_request(
        &mut self,
        socket: &UdpSocket,
        pair: &CandidatePair,
        remote_ufrag: String,
        remote_pwd: &str,
    ) -> Result<(), ConnectivityCheckError> {
        let tx_id: [u8; 12] = rand::random::<[u8; 12]>();
        let username = format!("{}:{}", remote_ufrag, self.local_ufrag);
        let binding_request = StunBindingRequest::new(tx_id, &username, pair.local.priority);
        let msg_bytes = binding_request.to_bytes(remote_pwd)?;

        socket
            .send_to(&msg_bytes, (pair.remote.ip, pair.remote.port))
            .map_err(|e| {
                ConnectivityCheckError::Send(format!("Error al enviar mensaje STUN: {}", e))
            })?;
        Ok(())
    }

    /// Envía un Binding Request con el atributo USE-CANDIDATE (RFC 8445: firmado con remote_pwd).
    pub fn send_binding_request_with_use_candidate(
        &mut self,
        socket: &UdpSocket,
        pair: &CandidatePair,
        remote_ufrag: String,
        remote_pwd: &str,
    ) -> Result<(), ConnectivityCheckError> {
        // Similar a send_binding_request pero con el atributo USE-CANDIDATE
        let tx_id: [u8; 12] = rand::random::<[u8; 12]>();
        let username = format!("{}:{}", remote_ufrag, self.local_ufrag);
        let binding_request =
            StunBindingRequest::new_with_use_candidate(tx_id, &username, pair.local.priority);
        let msg_bytes = binding_request.to_bytes(remote_pwd)?;

        socket
            .send_to(&msg_bytes, (pair.remote.ip, pair.remote.port))
            .map_err(|e| {
                ConnectivityCheckError::Send(format!(
                    "Error al enviar Binding Request Use-Candidate: {}",
                    e
                ))
            })?;
        Ok(())
    }

    /// Envía un Binding Response (XOR-MAPPED-ADDRESS = dirección del solicitante).
    pub fn send_binding_response(
        &mut self,
        socket: &UdpSocket,
        tx_id: [u8; 12],
        pair: &CandidatePair,
    ) -> Result<(), ConnectivityCheckError> {
        let binding_response = StunBindingResponse::new(tx_id, (pair.remote.ip, pair.remote.port));
        let response_bytes = binding_response.to_bytes(&self.local_pwd)?;

        socket
            .send_to(&response_bytes, (pair.remote.ip, pair.remote.port))
            .map_err(|e| {
                ConnectivityCheckError::Send(format!("Error al enviar Binding Response: {}", e))
            })?;
        Ok(())
    }

    /// Valida el binding request remoto y lo devuelve si es válido (RFC 8445: usa local_pwd).
    pub fn validar_binding_request_remoto(
        &mut self,
        data: &[u8],
        remote_ufrag: String,
        _remote_pwd: String,
    ) -> Result<StunBindingRequest, ConnectivityCheckError> {
        // Verificar que el USERNAME coincida con local_ufrag:remote_ufrag
        let expected_username = format!("{}:{}", self.local_ufrag, remote_ufrag);
        let binding_request_remote = StunBindingRequest::from_bytes(data, &self.local_pwd)?;
        binding_request_remote
            .validar_username(&expected_username)
            .map_err(ConnectivityCheckError::StunMessage)?;
        Ok(binding_request_remote)
    }

    /// Valida el binding response remoto y lo devuelve si es válido.
    pub fn validar_binding_response_remoto(
        &mut self,
        data: &[u8],
        remote_pwd: String,
    ) -> Result<StunBindingResponse, ConnectivityCheckError> {
        let binding_response_remote = StunBindingResponse::from_bytes(data, &remote_pwd)
            .map_err(ConnectivityCheckError::StunMessage)?;
        Ok(binding_response_remote)
    }
}

// Funciones auxiliares para los STUN Candidates (Primer mensaje Binding Request simple)

/// Envía un Binding Request simple inicial (sin atributos).
pub fn send_binding_request_simple_inicial(
    socket: &UdpSocket,
    addr: SocketAddr,
) -> Result<(), ConnectivityCheckError> {
    let tx_id: [u8; 12] = rand::random::<[u8; 12]>();
    let binding_request = StunBindingRequest::new_simple_request_bytes(tx_id)?;
    socket
        .send_to(&binding_request, addr)
        .map_err(|e: std::io::Error| {
            ConnectivityCheckError::Send(format!(
                "Error al enviar Binding Request simple inicial al socket {:?}: {}",
                socket, e
            ))
        })?;
    Ok(())
}

/// Lee un Binding Response simple y devuelve la dirección IP y puerto extraídos del atributo XOR-MAPPED-ADDRESS.
pub fn read_binding_response_simple(
    socket: &UdpSocket,
) -> Result<(Ipv4Addr, u16), ConnectivityCheckError> {
    let mut buf = [0u8; 1500];
    let n = socket.recv(&mut buf).map_err(|e| {
        ConnectivityCheckError::Receive(format!(
            "Error al recibir Binding Response simple en el socket {:?}: {}",
            socket, e
        ))
    })?;

    let binding_response = StunBindingResponse::from_bytes_simple(&buf[..n])
        .map_err(ConnectivityCheckError::StunMessage)?;

    let xor_mapped_addres = binding_response.get_xor_mapped_address();
    Ok(xor_mapped_addres)
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stun_handler_creation() {
        let handler = StunHandler::new("local_ufrag".into(), "local_pwd".into());
        assert_eq!(handler.local_ufrag, "local_ufrag");
        assert_eq!(handler.local_pwd, "local_pwd");
    }

    use crate::components::connecting::candidates::{CandType, Candidate};
    use std::net::Ipv4Addr;
    use std::net::UdpSocket;
    use std::thread;
    use std::time::Duration;
    #[test]
    fn test_connectivity_check() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = server.local_addr().unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let client_addr = client.local_addr().unwrap();

        println!("Servidor escuchando en: {}", server_addr);
        println!("Cliente escuchando en: {}", client_addr);

        let local_ufrag: String = "local_ufrag".into();
        let local_pwd: String = "local_pwd".into();
        let remote_ufrag: String = "remote_ufrag".into();
        let remote_pwd: String = "remote_pwd".into();

        // Thread para el "servidor" o listener que recibe binding requests
        let server_thread = {
            let local_ufrag = local_ufrag.clone();
            let local_pwd = local_pwd.clone();
            let remote_ufrag = remote_ufrag.clone();
            let remote_pwd = remote_pwd.clone();

            thread::spawn(move || {
                let mut remote_handler = StunHandler::new(remote_ufrag, remote_pwd);
                let mut buf = [0u8; 1500];

                if let Ok((size, _from)) = server.recv_from(&mut buf) {
                    println!("Servidor: Recibido {} bytes", size);

                    // Crear pair dummy para el test
                    let local = Candidate::new(
                        1,
                        "UDP".to_string(),
                        Ipv4Addr::new(127, 0, 0, 1),
                        server_addr.port(),
                        CandType::Host,
                        None,
                    );
                    let remote = Candidate::new(
                        2,
                        "UDP".to_string(),
                        Ipv4Addr::new(127, 0, 0, 1),
                        client_addr.port(),
                        CandType::Host,
                        None,
                    );
                    let pair = CandidatePair::new(local, remote);

                    // Manejar binding request
                    remote_handler
                        .validar_binding_request_remoto(
                            &buf[..size],
                            local_ufrag.clone(),
                            local_pwd.clone(),
                        )
                        .unwrap();
                    remote_handler
                        .send_binding_response(&server, rand::random::<[u8; 12]>(), &pair)
                        .unwrap();
                    println!("Servidor: Binding Response enviado");
                }
            })
        };

        // Cliente envía binding request y espera response
        let mut local_handler = StunHandler::new(local_ufrag.clone(), local_pwd.clone());
        let local = Candidate::new(
            1,
            "UDP".to_string(),
            Ipv4Addr::new(127, 0, 0, 1),
            client_addr.port(),
            CandType::Host,
            None,
        );
        let remote = Candidate::new(
            2,
            "UDP".to_string(),
            Ipv4Addr::new(127, 0, 0, 1),
            server_addr.port(),
            CandType::Host,
            None,
        );
        let pair = CandidatePair::new(local, remote);

        // Esperar un poco para que el server esté listo
        thread::sleep(Duration::from_millis(100));

        // Enviar binding request
        println!("Cliente: Enviando Binding Request");
        local_handler
            .send_binding_request(&client, &pair, remote_ufrag, &remote_pwd)
            .unwrap();

        // Recibir binding response
        let mut buf = [0u8; 1500];
        if let Ok((size, _from)) = client.recv_from(&mut buf) {
            println!("Cliente: Recibido {} bytes", size);
            local_handler
                .validar_binding_response_remoto(&buf[..size], remote_pwd)
                .unwrap();
            println!("Cliente: Binding Response validado correctamente");
        } else {
            panic!("Cliente: No se recibió Binding Response");
        }

        server_thread.join().unwrap();
    }
}
