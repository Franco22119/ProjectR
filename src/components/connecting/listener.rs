// Thread Listener UDP utilizado por el agente principal

use crate::components::connecting::{
    connectivity_checks::StunHandler,
    errors::ListenerError,
    ice_state::Credenciales,
    messages::{MessageAgentListener, MessageListenerAgent},
    stun_message::{StunMessageType, parse_stun_message_type},
};
use crate::config::ICEConfig;
use crate::log::prelude::*;
use std::{
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Instant,
};

/// Inicia el thread listener UDP que maneja mensajes STUN entrantes y salientes.
///
/// Recibe el socket UDP, el manejador STUN, las credenciales ICE, y los canales de comunicación.
///
/// Devuelve el handle del thread iniciado.
pub fn start_listener_thread(
    socket: UdpSocket,
    stun_handler: StunHandler,
    credenciales: Credenciales,
    rx_from_agent: Receiver<MessageAgentListener>,
    tx_to_agent: Sender<MessageListenerAgent>,
    config: Arc<ICEConfig>,
    log: Sender<LogMessage>,
) -> thread::JoinHandle<UdpSocket> {
    thread::spawn(move || {
        listener_thread_loop(
            socket,
            stun_handler,
            credenciales,
            rx_from_agent,
            tx_to_agent,
            config,
            log,
        )
    })
}

/// Loop principal del thread listener UDP.
fn listener_thread_loop(
    socket: UdpSocket,
    mut stun_handler: StunHandler,
    credenciales: Credenciales,
    rx_from_agent: mpsc::Receiver<MessageAgentListener>,
    tx_to_agent: mpsc::Sender<MessageListenerAgent>,
    config: Arc<ICEConfig>,
    log: Sender<LogMessage>,
) -> UdpSocket {
    let mut buffer = [0u8; 1500];
    let mut ultima_actividad = std::time::Instant::now();
    loop {
        match handle_incoming_socket(
            &socket,
            &mut stun_handler,
            &credenciales,
            &mut buffer,
            tx_to_agent.clone(),
            log.clone(),
        ) {
            Ok(received_data) => {
                if received_data {
                    ultima_actividad = Instant::now();
                }
            }
            Err((e, from)) => {
                if let Some(addr) = from {
                    log_error(
                        &log,
                        &format!("Listener: Error manejando datos desde {}: {}", addr, e),
                    );
                    let _ = tx_to_agent.send(MessageListenerAgent::Error(e, addr));
                } else {
                    log_error(
                        &log,
                        &format!("Listener: Error manejando datos del socket: {}", e),
                    );
                }
            }
        }

        // Maneja los mensajes recibidos del agente
        match rx_from_agent.recv_timeout(config.listener_rx_timeout) {
            Ok(msg) => {
                if let Err(e) = handle_internal_message(
                    &mut stun_handler,
                    &socket,
                    &credenciales,
                    msg,
                    log.clone(),
                ) {
                    if e == ListenerError::Shutdown {
                        break; // Salir del loop y terminar el thread
                    }
                    log_error(
                        &log,
                        &format!("Listener: Error manejando mensaje interno: {}", e),
                    );
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // No hay mensajes para procesar, continuar
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                log_error(
                    &log,
                    "Canal de mensajes desconectado. Saliendo del listener thread.",
                );
                break;
            }
        }

        // Verifica el timeout de inactividad
        if ultima_actividad.elapsed() >= config.listener_inactivity_timeout {
            log_info(&log, "Listener thread finalizado por inactividad.");
            break;
        }
    }
    log_info(&log, "Listener thread finalizado!");
    socket
}

/// Maneja datos entrantes en el socket UDP
fn handle_incoming_socket(
    socket: &UdpSocket,
    stun_handler: &mut StunHandler,
    credenciales: &Credenciales,
    data: &mut [u8],
    tx_to_agent: mpsc::Sender<MessageListenerAgent>,
    log: Sender<LogMessage>,
) -> Result<bool, (ListenerError, Option<SocketAddr>)> {
    match socket.recv_from(data) {
        Ok((size, from)) => {
            log_info(
                &log,
                &format!("Listener: Recibido {} bytes desde {}", size, from),
            );
            let msg_data = &data[..size];
            match parse_stun_message_type(msg_data) {
                Ok(msg_type) => match msg_type {
                    StunMessageType::BindingRequest => {
                        log_info(
                            &log,
                            &format!("Listener: Binding Request recibido de {}", from),
                        );
                        handle_binding_request_message(
                            &from,
                            stun_handler,
                            credenciales,
                            msg_data,
                            tx_to_agent,
                        )
                        .map_err(|e| (e, Some(from)))?;
                    }
                    StunMessageType::BindingResponse => {
                        log_info(
                            &log,
                            &format!("Listener: Binding Response recibido de {}", from),
                        );
                        handle_binding_response_message(
                            &from,
                            stun_handler,
                            msg_data,
                            credenciales,
                            tx_to_agent,
                        )
                        .map_err(|e| (e, Some(from)))?;
                    }
                },
                Err(e) => {
                    return Err((
                        ListenerError::ReceiveError(format!(
                            "Error al parsear mensaje STUN: {}",
                            e
                        )),
                        Some(from),
                    ));
                }
            }
            Ok(true)
        }
        Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
        Err(e) => Err((
            ListenerError::SocketError(format!("Error al recibir del socket: {}", e)),
            None,
        )),
    }
}

/// Maneja un Binding Request entrante. Envía mensaje al Agente con el BindingRequest y la dirección.
fn handle_binding_request_message(
    from: &SocketAddr,
    stun_handler: &mut StunHandler,
    credenciales: &Credenciales,
    msg_data: &[u8],
    tx_to_agent: mpsc::Sender<MessageListenerAgent>,
) -> Result<(), ListenerError> {
    let (remote_ufrag, remote_pwd) = credenciales
        .get_credenciales_remotas()
        .map_err(ListenerError::CredencialesError)?;

    // Autenticación del Binding Request parseando el mensaje
    let r = stun_handler
        .validar_binding_request_remoto(msg_data, remote_ufrag.to_string(), remote_pwd.to_string())
        .map_err(ListenerError::BindingRequestInvalido)?;

    // Enviamos mensaje al agent con el mensaje STUN recibido
    if r.is_request_use_candidate() {
        tx_to_agent
            .send(MessageListenerAgent::StunBindingUseCandidate {
                from: *from,
                tx_id: r.get_transaction_id(),
            })
            .map_err(|e| {
                ListenerError::AgentSend(format!("Error StunBindingUseCandidate recibido: {}", e))
            })?;
    } else {
        // Enviamos mensaje al agent con el par válido o seleccionado
        tx_to_agent
            .send(MessageListenerAgent::StunBindingRequestRecibido {
                from: *from,
                tx_id: r.get_transaction_id(),
            })
            .map_err(|e| {
                ListenerError::AgentSend(format!("Error StunBindingRequest recibido: {}", e))
            })?;
    }

    Ok(())
}

/// Maneja un Binding Response entrante. Envía mensaje al Agente con el BindingResponse y la dirección.
fn handle_binding_response_message(
    from: &SocketAddr,
    stun_handler: &mut StunHandler,
    msg_data: &[u8],
    credenciales: &Credenciales,
    tx_to_agent: mpsc::Sender<MessageListenerAgent>,
) -> Result<(), ListenerError> {
    let (_, remote_pwd) = credenciales
        .get_credenciales_remotas()
        .map_err(ListenerError::CredencialesError)?;

    // Intentar procesar el mensaje STUN y lo valida por si sufrio modificaciones
    stun_handler
        .validar_binding_response_remoto(msg_data, remote_pwd.to_string())
        .map_err(ListenerError::StunBindingResponseInvalido)?;

    // Enviamos mensaje al agent con el mensaje STUN recibido
    tx_to_agent
        .send(MessageListenerAgent::StunBindingResponseRecibido { from: *from })
        .map_err(|e| {
            ListenerError::AgentSend(format!("Error StunBindingResponse recibido: {}", e))
        })?;

    Ok(())
}

/// Maneja mensajes internos enviados por el agente ICE al listener. Sirve como puente para enviar mensajes STUN.
fn handle_internal_message(
    stun_handler: &mut StunHandler,
    socket: &UdpSocket,
    credenciales: &Credenciales,
    msg: MessageAgentListener,
    log: Sender<LogMessage>,
) -> Result<(), ListenerError> {
    let (remote_ufrag, remote_pwd) = credenciales
        .get_credenciales_remotas()
        .map_err(ListenerError::CredencialesError)?;
    match msg {
        MessageAgentListener::SendBindingRequest { pair } => {
            stun_handler
                .send_binding_request(socket, &pair, remote_ufrag.to_string(), remote_pwd)
                .map_err(ListenerError::SendError)?;
            log_info(
                &log,
                &format!(
                    "Enviado Binding Request a {}:{}",
                    pair.remote.ip, pair.remote.port
                ),
            );
        }
        MessageAgentListener::SendUseCandidateRequest { pair } => {
            stun_handler
                .send_binding_request_with_use_candidate(
                    socket,
                    &pair,
                    remote_ufrag.to_string(),
                    remote_pwd,
                )
                .map_err(ListenerError::SendError)?;
            log_info(
                &log,
                &format!(
                    "Enviado Binding Request con UseCandidate a {}:{}",
                    pair.remote.ip, pair.remote.port
                ),
            );
        }
        MessageAgentListener::SendBindingResponse { pair, tx_id } => {
            stun_handler
                .send_binding_response(socket, tx_id, &pair)
                .map_err(ListenerError::SendError)?;
            log_info(
                &log,
                &format!(
                    "Enviado Binding Response a {}:{}",
                    pair.remote.ip, pair.remote.port
                ),
            );
        }
        MessageAgentListener::Shutdown => {
            log_info(
                &log,
                "Recibido mensaje de Shutdown. Terminando listener thread.",
            );
            return Err(ListenerError::Shutdown);
        }
    };
    Ok(())
}
