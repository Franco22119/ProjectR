use crate::components::connecting::{
    candidate_pairs::CandidatePair,
    candidates::{Candidate, obtener_local_candidates},
    checklist::Checklist,
    connectivity_checks::StunHandler,
    errors::{AgentError, ChecklistError, ListenerError},
    ice_state::{Credenciales, StateAgent},
    listener::start_listener_thread,
    messages::{MessageAgentListener, MessageListenerAgent},
};
use crate::config::ICEConfig;
use crate::log::prelude::*;
use rand::{Rng, distr::Alphanumeric};
use std::{
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread::JoinHandle,
};

use crate::components::security::dtls::DtlsConn;
use crate::components::srtp::context::SrtpContext;

use openssl::pkey::{PKey, Private};
use openssl::x509::X509;

/// Representa un agente ICE que maneja la conexión entre agentes del mismo protocolo.
///
/// Contiene el estado del agente, candidatos locales y remotos,
///
/// credenciales ICE, checklist de pares candidatos, y canales de comunicación con el listener UDP.
///
/// # Metodos
/// Organizados en orden de uso:
/// * `new(controlling: bool) -> Result<IceAgent, AgentError>`: Crea un nuevo agente ICE con el rol especificado.
/// * `local_to_sdp(&self) -> Option<String>`: Genera el SDP con las credenciales y candidatos locales.
/// * `remote_from_sdp(&mut self, sdp: &str) -> Result<(), AgentError>`: Parsea el SDP remoto para extraer credenciales y candidatos.
/// * `checklist_new(&mut self) -> Result<(), AgentError>`: Crea la checklist de pares candidatos.
/// * `start_listener(&mut self) -> Result<(), AgentError>`: Inicia el listener UDP y cambia el estado a "Running".
/// * `start_connectivity_checks(&mut self) -> Result<(), AgentError>`: Inicia los connectivity checks enviando el primer Binding Request. Solo para agentes controlling.
/// * `wait_connect(&mut self) -> Result<bool, AgentError>`: Monitorea los mensajes del listener y maneja eventos de conectividad.
/// * `crear_data_socket(&self) -> Result<UdpSocket, AgentError>`: Crea un socket UDP conectado al par seleccionado tras completar ICE.
/// # Ejemplos
/// ```
/// use projectr::components::connecting::agent::IceAgent;
/// use projectr::config::ICEConfig;
/// use projectr::log::prelude::*;
/// use std::sync::mpsc;
///
/// // Log de prueba, usar el crate de logger.
/// let (log_sender, _log_receiver) = mpsc::channel();
/// // Crear agente controlling (controlador)
/// let controlling_agent = IceAgent::new(true, &ICEConfig::default(), log_sender.clone()).unwrap();
///
/// // Crear agente controlled (controlado)
/// let controlled_agent = IceAgent::new(false, &ICEConfig::default(), log_sender.clone()).unwrap();
/// ```
#[derive(Debug)]
pub struct IceAgent {
    // Estado del agente ICE
    state_agent: StateAgent,
    // Candidatos locales y remotos
    local_candidates: Vec<Candidate>,
    remote_candidates: Option<Vec<Candidate>>,
    // Credenciales ICE (ufrag y pwd) locales y remotas
    credenciales: Credenciales,
    // Checklist de pares candidatos
    checklist: Option<Checklist>,
    // Par seleccionado al terminar ICE.
    selected_pair: Option<CandidatePair>,
    // Lista de JoinThreads de los Listeners.
    join_listener: Option<JoinHandle<UdpSocket>>,
    // Socket UDP del listener
    socket_listener: Option<UdpSocket>,
    // Channels
    channel_to_listener: Option<Sender<MessageAgentListener>>,
    channel_from_listener: Option<Receiver<MessageListenerAgent>>,
    // Logger
    log: Sender<LogMessage>,
    // Configuración del agente (timeouts, intervals)
    config: Arc<ICEConfig>,
}

impl IceAgent {
    /// Crea un Ice Agent con el rol especificado.
    ///
    /// # Argumentos
    ///
    /// * `controlling` - `true` si el agente debe actuar como controlling (iniciador), `false` si debe ser controlled (receptor)
    /// * `config` - Configuración ICE para el agente
    /// * `log` - Canal para enviar mensajes de log
    ///
    /// # Retorna
    ///
    /// * `Ok(IceAgent)` - El agente ICE inicializado con candidatos locales y credenciales generadas
    /// * `Err(String)` - Error si no se pueden obtener candidatos locales del sistema o si hay errores al bindear el socket
    ///
    /// # Ejemplos
    ///
    /// ```
    /// use projectr::components::connecting::agent::IceAgent;
    /// use projectr::config::ICEConfig;
    /// use projectr::log::prelude::*;
    /// use std::sync::mpsc;
    ///
    /// // Log de prueba, usar el crate de logger.
    /// let (log_sender, _log_receiver) = mpsc::channel();
    /// // Crear agente controlling (controlador)
    /// let controlling_agent = IceAgent::new(true, &ICEConfig::default(), log_sender.clone()).unwrap();
    ///
    /// // Crear agente controlled (controlado)
    /// let controlled_agent = IceAgent::new(false, &ICEConfig::default(), log_sender).unwrap();
    /// ```
    pub fn new(
        controlling: bool,
        config: &ICEConfig,
        log: Sender<LogMessage>,
    ) -> Result<Self, AgentError> {
        // Genero ufrag y pwd locales
        let local_ufrag = generate_ufrag();
        let local_pwd = generate_pwd();
        let credenciales = Credenciales::new(local_ufrag, local_pwd);
        // Obtener candidatos locales del sistema
        let ice_config = Arc::new(config.clone());
        let (socket_listener, local_candidates) = obtener_local_candidates(ice_config.clone())?;

        socket_listener
            .set_read_timeout(Some(ice_config.listener_socket_timeout))
            .map_err(|_| {
                AgentError::ListenerError(ListenerError::SocketError(
                    "No se pudo setear el timeout del socket".to_string(),
                ))
            })?;

        Ok(IceAgent {
            state_agent: StateAgent::new(controlling),
            local_candidates,
            remote_candidates: None,
            checklist: None,
            credenciales,
            selected_pair: None,
            join_listener: None,
            socket_listener: Some(socket_listener),
            channel_to_listener: None,
            channel_from_listener: None,
            log,
            config: ice_config,
        })
    }

    /// Genera el SDP con las credenciales y candidatos locales.
    ///
    /// El SDP generado incluye:
    /// - `a=ice-ufrag:` - Username fragment local
    /// - `a=ice-pwd:` - Password local
    /// - `a=candidate:` - Candidatos ICE locales
    ///
    /// # Retorna
    ///
    /// * `Some(String)` - El SDP generado como string si hay candidatos locales
    /// * `None` - Si no hay candidatos locales disponibles
    ///
    /// # Ejemplos
    ///
    /// use projectr::connecting::agent::IceAgent;
    ///
    /// let agent = IceAgent::new(true).unwrap();
    /// let local_sdp = agent.local_to_sdp().unwrap();
    /// println!("SDP local:\n{}", local_sdp);
    /// ```
    pub fn local_to_sdp(&self) -> Option<String> {
        if self.local_candidates.is_empty() {
            return None;
        }
        let mut sdp = String::new();

        // Agregar las líneas de ufrag y pwd al SDP
        let (local_ufrag, local_pwd) = self.credenciales.get_credenciales_locales();
        sdp.push_str(&format!("a=ice-ufrag:{}\n", local_ufrag));
        sdp.push_str(&format!("a=ice-pwd:{}\n", local_pwd));

        // Agregar las líneas de candidatos locales al SDP
        for cand in &self.local_candidates {
            sdp.push_str(&cand.to_sdp());
            sdp.push('\n');
        }
        log_info(&self.log, &format!("SDP local generado:\n{}", sdp));
        Some(sdp)
    }

    /// Parsea el SDP remoto para extraer las credenciales y candidatos remotos.
    /// Actualiza las credenciales y candidatos remotos del agente.
    /// # Argumentos
    /// * `sdp` - El SDP remoto como string
    /// # Retorna
    /// * `Ok(())` - Si el SDP se parsea correctamente y se actualizan las credenciales y candidatos
    /// * `Err(AgentError)` - Si falta ufrag/pwd o hay errores en los candidatos
    /// # Ejemplos
    /// use projectr::connecting::agent::IceAgent;
    ///
    /// let mut agent = IceAgent::new(true).unwrap();
    ///
    /// let remote_sdp = "..."; // SDP remoto recibido
    ///
    /// agent.remote_from_sdp(remote_sdp).unwrap();
    ///
    /// ```
    pub fn remote_from_sdp(&mut self, sdp: &str) -> Result<(), AgentError> {
        let mut remote_ufrag = None;
        let mut remote_pwd = None;

        for line in sdp.lines() {
            if line.starts_with("a=ice-ufrag:") {
                if let Some(stripped) = line.strip_prefix("a=ice-ufrag:") {
                    remote_ufrag = Some(stripped.trim().into());
                }
            } else if line.starts_with("a=ice-pwd:")
                && let Some(stripped) = line.strip_prefix("a=ice-pwd:")
            {
                remote_pwd = Some(stripped.trim().into());
            }
        }

        let remote_ufrag = remote_ufrag
            .ok_or_else(|| AgentError::SDPError("Falta a=ice-ufrag en SDP remoto".to_string()))?;
        let remote_pwd = remote_pwd
            .ok_or_else(|| AgentError::SDPError("Falta a=ice-pwd en SDP remoto".to_string()))?;
        self.credenciales
            .cargar_credenciales_remotas(remote_ufrag, remote_pwd);

        let mut remote_candidates = Vec::new();
        for line in sdp.lines() {
            if line.starts_with("a=candidate:") {
                match Candidate::new_from_sdp(line) {
                    Ok(cand) => remote_candidates.push(cand),
                    Err(e) => return Err(AgentError::from(e)),
                }
            }
        }

        self.remote_candidates = Some(remote_candidates);
        log_info(
            &self.log,
            "Candidatos remotos y credenciales cargadas desde SDP remoto",
        );
        Ok(())
    }

    /// Crea la checklist de pares candidatos a partir de los candidatos locales y remotos.
    /// # Retorna
    /// * `Ok(())` - Si la checklist se crea correctamente
    /// * `Err(AgentError)` - Si no hay candidatos remotos disponibles
    /// # Ejemplos
    /// use projectr::connecting::agent::IceAgent;
    ///
    /// let mut agent = IceAgent::new(true).unwrap();
    ///
    /// // Suponiendo que ya se han establecido los candidatos remotos
    /// let remote_sdp = "..."; // SDP remoto recibido
    /// agent.remote_from_sdp(remote_sdp).unwrap();
    ///
    /// agent.checklist_new().unwrap();
    /// ```
    pub fn checklist_new(&mut self) -> Result<(), AgentError> {
        if self.remote_candidates.is_none() {
            return Err(AgentError::RemoteCandidates(
                "No hay candidatos remotos disponibles para la checklist".to_string(),
            ));
        }
        self.checklist = Some(Checklist::new_and_unfreeze(
            &self.local_candidates,
            self.remote_candidates
                .as_ref()
                .ok_or(AgentError::RemoteCandidates(
                    "No hay candidatos remotos disponibles para la checklist".to_string(),
                ))?,
        ));
        let pairs_len = self.checklist.as_ref().map(|c| c.pairs.len()).unwrap_or(0);
        log_info(
            &self.log,
            &format!(
                "Checklist de pares candidatos creada con {} pares",
                pairs_len
            ),
        );
        Ok(())
    }

    /// Inicia el listener UDP en un hilo separado. Utiliza un socket bindeado al candidato host local.
    /// Configura los canales de comunicación con el listener y cambia el estado del agente a "Running".
    /// # Retorna
    /// * `Ok(())` - Si el listener se inicia correctamente
    /// * `Err(AgentError)` - Si no hay candidatos locales o hay errores al bindear el socket
    /// # Ejemplos
    /// use projectr::connecting::agent::IceAgent;
    ///
    /// let mut agent = IceAgent::new(true).unwrap();
    ///
    /// agent.start_listener().unwrap();
    /// ```
    pub fn start_listener(&mut self) -> Result<(), AgentError> {
        let (local_ip, local_port) = match &self.local_candidates.first() {
            Some(cand) => (cand.ip.to_string(), cand.port),
            None => {
                return Err(AgentError::LocalCandidates(
                    "No hay candidatos locales para bindear el listener".to_string(),
                ));
            }
        };
        // Channels
        let (tx_agent_listener, rx_agent_listener) = mpsc::channel::<MessageAgentListener>();
        let (tx_listener_agent, rx_listener_agent) = mpsc::channel::<MessageListenerAgent>();

        self.channel_to_listener = Some(tx_agent_listener);
        self.channel_from_listener = Some(rx_listener_agent);

        let (local_ufrag, local_pwd) = self.credenciales.get_credenciales_locales();

        // Iniciamos el listener
        let join_handle = start_listener_thread(
            self.socket_listener
                .take()
                .ok_or(AgentError::ListenerError(ListenerError::SocketError(
                    "Socket del listener no disponible para iniciar".to_string(),
                )))?,
            StunHandler::new(local_ufrag.to_string(), local_pwd.to_string()),
            self.credenciales.clone(),
            rx_agent_listener,
            tx_listener_agent,
            Arc::clone(&self.config),
            self.log.clone(),
        );
        self.join_listener = Some(join_handle);
        self.state_agent.change_running()?;
        log_info(
            &self.log,
            &format!("Listener UDP iniciado en {}:{}", local_ip, local_port),
        );
        Ok(())
    }

    /// Inicia los connectivity checks enviando el primer Binding Request a todos los pares en estado Waiting.
    /// El agente debe estar en estado "Controlling" y tener una checklist válida con pares candidatos.
    /// # Retorna
    /// * `Ok(())` - Si el primer Binding Request se envía correctamente
    /// * `Err(AgentError)` - Si el agente no es controlling, no tiene checklist o hay errores al enviar el mensaje
    /// # Ejemplos
    /// use projectr::connecting::agent::IceAgent;
    ///
    /// let mut agent = IceAgent::new(true).unwrap();
    ///
    /// //Suponiendo que ya se han establecido los candidatos remotos y creada la checklist
    ///
    /// let remote_sdp = "..."; // SDP remoto recibido
    ///
    /// agent.remote_from_sdp(remote_sdp).unwrap();
    ///
    /// agent.checklist_new().unwrap();
    ///
    /// agent.start_listener().unwrap();
    ///
    /// agent.start_connectivity_checks().unwrap();
    /// ```
    pub fn start_connectivity_checks(&mut self) -> Result<(), AgentError> {
        if !self.state_agent.is_controlling() {
            return Err(AgentError::AgentNotControlling);
        }

        let checklist = self.checklist.as_mut().ok_or(AgentError::ChecklistEmpty)?;
        let waiting_pairs = checklist.get_all_waiting_pairs_and_set_progress()?;
        for pair in waiting_pairs {
            if let Some(tx) = &self.channel_to_listener {
                tx.send(MessageAgentListener::SendBindingRequest { pair: pair.clone() })
                    .map_err(|_| {
                        AgentError::ChannelError(
                            "Error al enviar Binding Request al Listener".to_string(),
                        )
                    })?;
            } else {
                Err(AgentError::ChannelError(
                    "Canal del Listener no obtenido".to_string(),
                ))?
            }
        }
        Ok(())
    }

    /// Monitorea los mensajes del listener y maneja los eventos de conectividad.
    /// Espera hasta el tiempo configurado para que el agente ICE complete la conexión.
    /// Si el agente completa exitosamente, marca el estado como "Completed" y devuelve true.
    /// Si expira el tiempo revisa si hay un par Succeeded y marca como Completed, sino marca como Failed.
    /// Devuelve `Ok(true)` si el agente completa exitosamente, `Ok(false)` si falla o expira el tiempo.
    /// # Retorna
    /// * `Ok(true)` - Si el agente ICE completa exitosamente la conexión
    /// * `Ok(false)` - Si el agente ICE falla o expira el tiempo de espera
    /// * `Err(AgentError)` - Si hay errores en la comunicación con el listener o en el manejo de mensajes
    /// # Ejemplos
    /// use projectr::connecting::agent::IceAgent;
    ///
    /// let mut agent = IceAgent::new(true).unwrap();
    ///
    /// // Suponiendo que ya se han establecido los candidatos remotos, creada la checklist
    /// // y se ha iniciado el listener y los connectivity checks
    ///
    /// let remote_sdp = "..."; // SDP remoto recibido
    ///
    /// agent.remote_from_sdp(remote_sdp).unwrap();
    ///
    /// agent.checklist_new().unwrap();
    ///
    /// agent.start_listener().unwrap();
    ///
    /// agent.start_connectivity_checks().unwrap();
    ///
    /// let completed = agent.wait_connect().unwrap();
    /// if completed {
    ///     println!("Agente ICE completó la conexión!");
    /// } else {
    ///     println!("Agente ICE no pudo completar la conexión.");
    /// }
    /// ```
    pub fn wait_connect(&mut self) -> Result<bool, AgentError> {
        if !self.state_agent.is_running() {
            return Err(AgentError::AgentNotRunning);
        }
        let start = std::time::Instant::now();
        while start.elapsed() < self.config.agent_timeout {
            if self.state_agent.is_completed() {
                self.agente_completado()?;
                return Ok(true);
            }

            if let Some(rx) = &self.channel_from_listener {
                match rx.recv_timeout(self.config.agent_from_listener_timeout) {
                    Ok(msg) => {
                        self.handle_listener_message(msg)?;
                        if self
                            .checklist
                            .as_mut()
                            .ok_or(AgentError::ChecklistEmpty)?
                            .has_succeeded_pair()
                        {
                            self.state_agent.change_completado()?;
                            self.agente_completado()?;
                            return Ok(true);
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => { /* No hay mensajes, continuar */ }
                    Err(e) => {
                        self.state_agent.change_fallido()?;
                        return Err(AgentError::ChannelError(format!(
                            "Error al leer del listener {:?}",
                            e
                        )));
                    }
                }
            }
        }
        self.state_agent.change_fallido()?;
        log_error(
            &self.log,
            "Tiempo de espera agotado. Agente ICE no pudo completar la conexión.",
        );
        Ok(false)
    }

    // Maneja los mensajes recibidos del listener.
    fn handle_listener_message(&mut self, msg: MessageListenerAgent) -> Result<(), AgentError> {
        match msg {
            // Manejar Binding Request recibido (Controlado)
            MessageListenerAgent::StunBindingRequestRecibido { from, tx_id } => {
                log_info(&self.log, &format!("Binding Request manejado de {}", from));
                self.handle_stun_binding_request(from, tx_id)?
            }
            // Manejar Binding Response recibido (Controlador)
            MessageListenerAgent::StunBindingResponseRecibido { from } => {
                log_info(&self.log, &format!("Binding Response manejado de {}", from));
                self.handle_stun_binding_response(from)?
            }
            // Es el caso de recibir un USE-CANDIDATE, se marca el par como Succeeded y se devuelve.
            MessageListenerAgent::StunBindingUseCandidate { from, tx_id } => {
                log_info(
                    &self.log,
                    &format!("Binding Use Candidate manejado de {}", from),
                );
                self.handle_stun_use_candidate(from, tx_id)?
            }
            // Manejar errores reportados por el listener
            MessageListenerAgent::Error(err, from) => {
                log_error(
                    &self.log,
                    &format!("Error reportado por el listener desde {}: {}", from, err),
                );
                self.handle_error(err, from)?
            }
        }
        Ok(())
    }

    // Manejar Binding Request recibido, marcar par como InProgress y enviar Binding Response, luego marca como Valid.
    fn handle_stun_binding_request(
        &mut self,
        from: SocketAddr,
        tx_id: [u8; 12],
    ) -> Result<(), AgentError> {
        let checklist = self.checklist.as_mut().ok_or(AgentError::ChecklistEmpty)?;

        // Ignorar retransmisiones si el par ya está en Valid/Succeeded/InProgress
        if let Err(e) = checklist.set_remote_progress(from) {
            log_debug(
                &self.log,
                &format!("Retransmisión de Binding Request desde {} ({:?})", from, e),
            );
        } else {
            log_info(&self.log, &format!("Par marcado como InProgress: {}", from));
        }

        if let Some(pair) = checklist.buscar_candidate_pair_por_remoto(from) {
            if let Some(tx) = &self.channel_to_listener {
                tx.send(MessageAgentListener::SendBindingResponse {
                    pair: pair.clone(),
                    tx_id,
                })
                .map_err(|_| {
                    AgentError::ChannelError(
                        "Error al enviar Binding Response al Listener".to_string(),
                    )
                })?;
            } else {
                return Err(AgentError::ChannelError(
                    "Canal al Listener no disponible para enviar Binding Response".to_string(),
                ));
            }
        } else {
            log_debug(
                &self.log,
                &format!("Ignorando Binding Request de dirección desconocida: {}", from),
            );
            return Ok(());
        }

        let _ = checklist.set_remote_valid(from);
        log_info(&self.log, &format!("Par marcado como Valid: {}", from));

        Ok(())
    }

    // Manejar USE-CANDIDATE recibido. Marcar par como Succeeded, enviar Binding Response.
    fn handle_stun_use_candidate(
        &mut self,
        from: SocketAddr,
        tx_id: [u8; 12],
    ) -> Result<(), AgentError> {
        let checklist = self.checklist.as_mut().ok_or(AgentError::ChecklistEmpty)?;
        checklist.set_remote_succeeded(from)?;
        log_info(&self.log, &format!("Par marcado como Succeeded: {}", from));

        if let Some(pair) = checklist.buscar_candidate_pair_por_remoto(from) {
            if let Some(tx) = &self.channel_to_listener {
                tx.send(MessageAgentListener::SendBindingResponse {
                    pair: pair.clone(),
                    tx_id,
                })
                .map_err(|_| {
                    AgentError::ChannelError(
                        "Error al enviar Binding Response al Listener".to_string(),
                    )
                })?;
            } else {
                return Err(AgentError::ChannelError(
                    "Canal al Listener no disponible para enviar Binding Response".to_string(),
                ));
            }
        } else {
            return Err(AgentError::ChecklistError(ChecklistError::PairNotFound(
                from.to_string(),
            )));
        }
        Ok(())
    }

    // Manejar Binding Response recibido. Marcar par como Valid y Nominated, enviar USE-CANDIDATE y continuar.
    fn handle_stun_binding_response(&mut self, from: SocketAddr) -> Result<(), AgentError> {
        let checklist = self.checklist.as_mut().ok_or(AgentError::ChecklistEmpty)?;

        if checklist.es_nominado(from) {
            checklist.set_remote_succeeded(from)?;
            log_info(&self.log, &format!("Par marcado como Succeeded: {}", from));
            return Ok(());
        }

        checklist.set_remote_valid(from)?;
        log_info(&self.log, &format!("Par marcado como Valid: {}", from));
        checklist.set_remote_nominated(from)?;
        log_info(&self.log, &format!("Par marcado como Nominated: {}", from));

        if let Some(pair) = checklist.buscar_candidate_pair_por_remoto(from) {
            if let Some(tx) = &self.channel_to_listener {
                tx.send(MessageAgentListener::SendUseCandidateRequest { pair: pair.clone() })
                    .map_err(|_| {
                        AgentError::ChannelError(
                            "Error al enviar Binding Request Use Candidate al Listener".to_string(),
                        )
                    })?;
            } else {
                return Err(AgentError::ChannelError(
                    "Canal al Listener no disponible para enviar Binding Request Use Candidate"
                        .to_string(),
                ));
            }
        } else {
            return Err(AgentError::ChecklistError(ChecklistError::PairNotFound(
                from.to_string(),
            )));
        }
        Ok(())
    }

    // Manejar errores reportados por el listener sin abortar ante paquetes sueltos de IPs desconocidas.
    fn handle_error(&mut self, err: ListenerError, from: SocketAddr) -> Result<(), AgentError> {
        log_error(&self.log, &format!("{} dirección: {:?}", err, from));
        let checklist = self.checklist.as_mut().ok_or(AgentError::ChecklistEmpty)?;
        if checklist.buscar_candidate_pair_por_remoto(from).is_some() {
            let _ = checklist.set_remote_failed(from);
            log_info(&self.log, &format!("Par marcado como fallado: {}", from));
        }
        Ok(())
    }

    // Función para manejar cuando el agente ICE ha completado exitosamente.
    // Cambia el estado a Connected y envía shutdown al listener.
    fn agente_completado(&mut self) -> Result<(), AgentError> {
        if self.state_agent.is_controlling() {
            log_info(
                &self.log,
                "Agente ICE Controlador ha completado exitosamente",
            );
        } else {
            log_info(
                &self.log,
                "Agente ICE Controlado ha completado exitosamente",
            );
        }
        let checklist = self.checklist.as_mut().ok_or(AgentError::ChecklistEmpty)?;
        let best_pair = checklist
            .obtener_success_pair()
            .ok_or(AgentError::ChecklistEmpty)?;
        self.selected_pair = Some(best_pair);
        self.state_agent.change_conectado()?;
        if let Some(tx) = &self.channel_to_listener {
            tx.send(MessageAgentListener::Shutdown).map_err(|_| {
                AgentError::ChannelError(
                    "Error enviando mensaje de shutdown al listener".to_string(),
                )
            })?;
        }
        if let Some(handle) = self.join_listener.take()
            && let Ok(socket) = handle.join()
        {
            self.socket_listener = Some(socket);
        }
        Ok(())
    }

    // Maneja el flujo del DTLS 1.2 exigiendo validación de fingerprint remoto
    fn start_dtls_handshake(
        &self,
        socket: UdpSocket,
        remote: SocketAddr,
        cert: &X509,
        key: &PKey<Private>,
        expected_fp: Option<&str>,
    ) -> Result<DtlsConn, AgentError> {
        if self.state_agent.is_controlling() {
            DtlsConn::client(socket, remote, cert, key, expected_fp, self.log.clone())
                .map_err(|e| AgentError::SocketError(format!("DTLS client: {:?}", e)))
        } else {
            DtlsConn::server(socket, remote, cert, key, expected_fp, self.log.clone())
                .map_err(|e| AgentError::SocketError(format!("DTLS server: {:?}", e)))
        }
    }

    // Deriva contextos SRTP/SRTCP direccionales separados según RFC 5764
    fn start_srtp(&self, dtls: &DtlsConn) -> Result<(SrtpContext, SrtpContext), AgentError> {
        let key_material = dtls
            .export_srtp_keying_material()
            .map_err(|e| AgentError::SocketError(format!("SRTP key export: {:?}", e)))?;

        let (send_key, send_salt, recv_key, recv_salt) = if self.state_agent.is_controlling() {
            (
                key_material.client_key,
                key_material.client_salt,
                key_material.server_key,
                key_material.server_salt,
            )
        } else {
            (
                key_material.server_key,
                key_material.server_salt,
                key_material.client_key,
                key_material.client_salt,
            )
        };

        let ssrc = rand::random::<u32>();
        let srtp_send = SrtpContext::new(&send_key, &send_salt, ssrc, self.log.clone())
            .map_err(|e| AgentError::SocketError(format!("Error SRTP send: {}", e)))?;
        let srtp_recv = SrtpContext::new(&recv_key, &recv_salt, ssrc, self.log.clone())
            .map_err(|e| AgentError::SocketError(format!("Error SRTP recv: {}", e)))?;

        Ok((srtp_send, srtp_recv))
    }

    /// Crea y retorna el socket UDP conectado al par seleccionado, los contextos SRTP/SRTCP direccionales y la conexión DTLS.
    pub fn crear_data_socket(
        &mut self,
        cert: &X509,
        key: &PKey<Private>,
        expected_fp: Option<&str>,
    ) -> Result<(UdpSocket, SrtpContext, SrtpContext, DtlsConn), AgentError> {
        if !self.state_agent.is_connected() {
            return Err(AgentError::AgentIsNotConnected);
        }

        let pair = self
            .selected_pair
            .as_ref()
            .ok_or_else(|| AgentError::SocketError("No hay par ICE seleccionado".into()))?;

        let (local_ip, local_port, remote_ip, remote_port) = pair.get_pair_ip_port();
        let remote_addr = SocketAddr::from((remote_ip, remote_port));

        let socket = self
            .socket_listener
            .take()
            .ok_or_else(|| AgentError::SocketError("Socket ICE no disponible".into()))?;

        log_info(
            &self.log,
            &format!(
                "[ICE->DTLS] usando socket {}:{}; remoto {}:{}",
                local_ip, local_port, remote_ip, remote_port
            ),
        );

        // Conectar UDP ANTES de DTLS para filtrar paquetes ajenos durante el handshake
        socket
            .connect(remote_addr)
            .map_err(|e| AgentError::SocketError(format!("connect UDP: {}", e)))?;

        let dtls = self.start_dtls_handshake(
            socket
                .try_clone()
                .map_err(|e| AgentError::SocketError(format!("try_clone socket: {}", e)))?,
            remote_addr,
            cert,
            key,
            expected_fp,
        )?;

        let (srtp_send, srtp_recv) = self.start_srtp(&dtls)?;

        Ok((socket, srtp_send, srtp_recv, dtls))
    }

    pub fn is_controlling(&self) -> bool {
        self.state_agent.is_controlling()
    }
}

// Funciones auxiliares para generar ufrag y pwd

fn generate_ufrag() -> String {
    let ufrag: String = rand::rng()
        .sample_iter(&Alphanumeric)
        .take(8)
        .map(char::from)
        .collect();
    ufrag
}

fn generate_pwd() -> String {
    let pwd: String = rand::rng()
        .sample_iter(&Alphanumeric)
        .take(22)
        .map(char::from)
        .collect();
    pwd
}

#[cfg(test)]
mod test {

    use super::*;

    // Prueba de creación de IceAgent
    #[test]
    fn test_ice_agent_new() {
        let (log_sender, _log_r) = mpsc::channel();
        let agent = IceAgent::new(true, &ICEConfig::default(), log_sender).unwrap();
        let (local_ufrag, local_pwd) = agent.credenciales.get_credenciales_locales();
        assert!(local_pwd.len() == 22);
        assert!(local_ufrag.len() == 8);
        assert!(!agent.local_candidates.is_empty());
        assert!(agent.remote_candidates.is_none());
    }

    // Prueba de generación de SDP local
    #[test]
    fn test_ice_agent_local_to_sdp() {
        let (log_sender, _log_r) = mpsc::channel();
        let mut agent = IceAgent::new(true, &ICEConfig::default(), log_sender).unwrap();
        let (_socket, local_candidates) = obtener_local_candidates(agent.config.clone()).unwrap();
        agent.local_candidates = local_candidates;
        let (local_ufrag, local_pwd) = agent.credenciales.get_credenciales_locales();
        assert!(!agent.local_candidates.is_empty());
        let sdp = agent.local_to_sdp();
        assert!(sdp.is_some());
        let sdp = sdp.unwrap();
        assert!(sdp.contains("a=candidate:"));
        assert!(sdp.contains(&format!("a=ice-ufrag:{}", local_ufrag)));
        assert!(sdp.contains(&format!("a=ice-pwd:{}", local_pwd)));
        print!("SDP generado:\n{}", sdp);
    }

    // Prueba de parseo de SDP remoto
    #[test]
    fn test_remote_from_sdp() {
        let (log_sender, _log_r) = mpsc::channel();
        let agent = IceAgent::new(true, &ICEConfig::default(), log_sender.clone()).unwrap();
        let local_sdp = agent.local_to_sdp().unwrap();
        let mut remote_agent = IceAgent::new(false, &ICEConfig::default(), log_sender).unwrap();
        remote_agent.remote_from_sdp(&local_sdp).unwrap();
        let (remote_ufrag, remote_pwd) = remote_agent
            .credenciales
            .get_credenciales_remotas()
            .unwrap();
        let (local_ufrag, local_pwd) = agent.credenciales.get_credenciales_locales();
        assert_eq!(remote_ufrag, local_ufrag);
        assert_eq!(remote_pwd, local_pwd);
        assert!(remote_agent.remote_candidates.is_some());
        assert!(!remote_agent.remote_candidates.as_ref().unwrap().is_empty());
    }

    // Prueba de generación de ufrag y pwd
    #[test]
    fn test_generate_ufrag_pwd() {
        let ufrag = generate_ufrag();
        let pwd = generate_pwd();
        assert_eq!(ufrag.len(), 8);
        assert_eq!(pwd.len(), 22);
        assert!(ufrag.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(pwd.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
