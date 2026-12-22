use crate::app::ui_components::managers::session_handler::errors::SesssionHandlerError;
use crate::app::ui_components::managers::session_handler::file_receiver::receiver::SctpServer;
use crate::app::ui_components::managers::session_handler::file_sender::sender::SctpClient;
use crate::app::ui_components::media_ui::media_event::MediaEvent;
use crate::components::security::dtls::DtlsConn;
use crate::components::srtp::context::SrtpContext;
use crate::{
    app::ui_components::{
        main_ui::events::Event,
        managers::session_handler::{
            receiver::{ReceiverWorker, SessionReceiver},
            sender::{SenderCommand, SenderWorker, SessionSender},
        },
    },
    config::SessionHandlerConfig,
    log::prelude::*,
};
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::{
    net::UdpSocket,
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
};

/// Manejador de sesión para el envío y recepción de datos RTP/RTCP.
/// Contiene los workers de envío y recepción, y maneja la comunicación con ellos.
/// Permite iniciar la sesión, enviar comandos y cerrar la sesión de manera ordenada.
pub struct SessionHandler {
    config: Arc<SessionHandlerConfig>,
    main_tx: Sender<Event>,
    log: Sender<LogMessage>,

    sender_worker: Option<SenderWorker>,
    sender_comand_tx: Option<Sender<SenderCommand>>,
    sender_join: Option<JoinHandle<()>>,

    receiver_worker: Option<ReceiverWorker>,
    receiver_join: Option<JoinHandle<()>>,
    receiver_shutdown_tx: Option<Sender<()>>,

    dtls: Option<Arc<Mutex<DtlsConn>>>,
    sctp_file_sender: Option<SctpClient>,
    sctp_file_receiver: Option<SctpServer>,

    cname: String,
}

impl SessionHandler {
    /// Crea un nuevo SessionHandler con la configuración dada y los canales de comunicación.
    /// # Argumentos
    /// * `config` - Configuración para la sesión.
    /// * `main_tx` - Canal para enviar eventos al hilo principal de la UI.
    /// * `log` - Canal para enviar mensajes de log.
    /// * `cname` - Nombre canónico para la sesión RTP.
    /// * `dtls` - Conexión DTLS para enviar/recibir datos.
    ///
    pub fn new(
        config: &SessionHandlerConfig,
        main_tx: Sender<Event>,
        log: Sender<LogMessage>,
        cname: String,
        dtls: Arc<Mutex<DtlsConn>>,
    ) -> Self {
        SessionHandler {
            config: Arc::new(config.clone()),
            main_tx,
            log,
            sender_worker: None,
            sender_comand_tx: None,
            sender_join: None,
            receiver_worker: None,
            receiver_join: None,
            receiver_shutdown_tx: None,
            dtls: Some(dtls),
            cname,
            sctp_file_sender: None,
            sctp_file_receiver: None,
        }
    }

    /// Usado unicamente para tests sin DTLS.
    pub fn new_without_dtls(
        config: &SessionHandlerConfig,
        main_tx: Sender<Event>,
        log: Sender<LogMessage>,
        cname: String,
    ) -> Self {
        SessionHandler {
            config: Arc::new(config.clone()),
            main_tx,
            log,
            sender_worker: None,
            sender_comand_tx: None,
            sender_join: None,
            receiver_worker: None,
            receiver_join: None,
            receiver_shutdown_tx: None,
            dtls: None,
            cname,
            sctp_file_sender: None,
            sctp_file_receiver: None,
        }
    }

    /// Conecta los workers al Pipeline de video y los inicia en threads separados.
    /// Ejecutar después de crear la session con create_seassion.
    /// # Argumentos
    /// * `media_tx` - Canal para enviar eventos de video.
    ///
    pub fn connect_and_run(
        &mut self,
        media_tx: Sender<MediaEvent>,
    ) -> Result<(), SesssionHandlerError> {
        let sender_worker = self
            .sender_worker
            .take()
            .ok_or(SesssionHandlerError::SenderWorkerNotInitialized)?
            .start(media_tx.clone());
        let receiver_worker = self
            .receiver_worker
            .take()
            .ok_or(SesssionHandlerError::ReceiverWorkerNotInitialized)?
            .start(media_tx);
        self.sender_join = Some(sender_worker);
        self.receiver_join = Some(receiver_worker);
        Ok(())
    }

    /// Crea la sesión con el socket UDP y el contexto SRTP proporcionados.
    /// Hacer antes de llamar al connect_and_run.
    /// # Argumentos
    /// * `socket` - Socket UDP para la comunicación.
    /// * `srtp_ctx` - Contexto SRTP para la encriptación/desencriptación.
    ///
    pub fn create_session(
        &mut self,
        socket: UdpSocket,
        srtp_send: Arc<Mutex<SrtpContext>>,
        srtp_recv: Arc<Mutex<SrtpContext>>,
    ) -> Result<(), SesssionHandlerError> {
        log_info(&self.log, "Iniciando SessionHandler");

        let receiver_socket = socket
            .try_clone()
            .map_err(|e| SesssionHandlerError::SocketCloneError(e.to_string()))?;
        let socket_sender = socket;

        let session_sender = SessionSender::new(
            self.log.clone(),
            Some(self.cname.clone()),
            self.config.clone(),
        )?;

        let (sender_comand_tx, sender_comand_rx) = channel::<SenderCommand>();

        self.sender_worker = Some(SenderWorker::new(
            socket_sender,
            session_sender,
            self.log.clone(),
            self.main_tx.clone(),
            sender_comand_rx,
            self.config.clone(),
            srtp_send,
        )?);

        let (receiver_shutdown_tx, receiver_shutdown_rx) = channel::<()>();

        let session_receiver = SessionReceiver::new(
            receiver_socket,
            self.config.clone(),
            self.log.clone(),
            srtp_recv,
        )?;

        self.receiver_worker = Some(ReceiverWorker::new(
            session_receiver,
            self.main_tx.clone(),
            self.log.clone(),
            receiver_shutdown_rx,
            self.config.clone(),
        ));

        self.sender_comand_tx = Some(sender_comand_tx);
        self.receiver_shutdown_tx = Some(receiver_shutdown_tx);

        Ok(())
    }

    /// Inicia el envío de un archivo por SCTP.
    /// # Argumentos
    /// * `path` - Ruta del archivo a enviar.
    /// # Retorna
    /// * `Result<(), SesssionHandlerError>` - Resultado de la operación.
    ///
    pub fn begin_send_file(&mut self, path: PathBuf) -> Result<(), SesssionHandlerError> {
        self.shutdown_file_transfer();
        let dtls = match &self.dtls {
            Some(dtls) => dtls.clone(),
            None => return Err(SesssionHandlerError::DtlsNotInitialized),
        };
        let mut sctp_sender =
            SctpClient::new(dtls.clone(), Some(self.main_tx.clone()), self.log.clone());
        sctp_sender.connect()?;
        sctp_sender.begin_send_file(path, 0)?;
        self.sctp_file_sender = Some(sctp_sender);
        Ok(())
    }

    /// Inicia la recepción de un archivo por SCTP.
    /// # Argumentos
    /// * `path` - Ruta del archivo a recibir.
    /// * `size` - Tamaño esperado del archivo a recibir.
    /// # Retorna
    /// * `Result<(), SesssionHandlerError>` - Resultado de la operación.
    ///
    pub fn begin_receive_file(
        &mut self,
        path: PathBuf,
        size: usize,
    ) -> Result<(), SesssionHandlerError> {
        self.shutdown_file_transfer();
        let dtls = match &self.dtls {
            Some(dtls) => dtls.clone(),
            None => return Err(SesssionHandlerError::DtlsNotInitialized),
        };
        let mut sctp_receiver =
            SctpServer::new(dtls.clone(), Some(self.main_tx.clone()), self.log.clone());
        sctp_receiver.begin_receive(path, 0, size)?;
        self.sctp_file_receiver = Some(sctp_receiver);
        Ok(())
    }

    /// Procesa un paquete DTLS entrante sin mantener lock de `dtls` al entrar a SCTP (evita deadlock AB-BA).
    pub fn dtls_process_packet(&mut self, packet: Vec<u8>) -> Result<(), SesssionHandlerError> {
        let dtls = match &self.dtls {
            Some(dtls) => dtls.clone(),
            None => return Err(SesssionHandlerError::DtlsNotInitialized),
        };
        let (msg, remote_addr) = {
            let mut dtls_guard = dtls
                .lock()
                .map_err(|e| SesssionHandlerError::DtlsProcessingError(e.to_string()))?;
            let msg = dtls_guard
                .process_dtls_packet(&packet)
                .map_err(|e| SesssionHandlerError::DtlsProcessingError(e.to_string()))?;
            (msg, dtls_guard.remote_addr)
        };

        if msg.is_empty() {
            return Ok(());
        }

        if self.is_client_or_server()? {
            if let Some(sctp_sender) = &mut self.sctp_file_sender {
                sctp_sender.on_dtls_bytes(msg, remote_addr)?;
            }
        } else if let Some(sctp_receiver) = &mut self.sctp_file_receiver {
            sctp_receiver.on_dtls_bytes(msg, remote_addr)?;
        }
        Ok(())
    }

    /// Determina si la sesión está actuando como cliente o servidor SCTP.
    fn is_client_or_server(&self) -> Result<bool, SesssionHandlerError> {
        if let Some(_sctp_sender) = &self.sctp_file_sender {
            Ok(true)
        } else if let Some(_sctp_receiver) = &self.sctp_file_receiver {
            Ok(false)
        } else {
            Err(SesssionHandlerError::SctpNotInitialized)
        }
    }

    /// Envía un comando al worker de envío.
    pub fn send_command(&self, command: SenderCommand) -> Result<(), SesssionHandlerError> {
        if let Some(tx) = &self.sender_comand_tx {
            tx.send(command)
                .map_err(|e| SesssionHandlerError::SendCommandError(e.to_string()))?;
            Ok(())
        } else {
            Err(SesssionHandlerError::SenderCommandNoInitialized)
        }
    }

    /// Obtiene el canal de comandos del sender.
    pub fn sender(&self) -> Result<Sender<SenderCommand>, SesssionHandlerError> {
        if let Some(tx) = &self.sender_comand_tx {
            Ok(tx.clone())
        } else {
            Err(SesssionHandlerError::SenderCommandNoInitialized)
        }
    }

    /// Cierra la sesión de manera ordenada, esperando a que los workers finalicen.
    pub fn shutdown(&mut self) {
        log_info(
            &self.log,
            "Enviando señal de shutdown a los threads de Sender y Receiver del Session",
        );
        // Enviamos la señal de shutdown al sender
        let _ = self.send_command(SenderCommand::Shutdown);
        // Avisamos al receiver que se apague
        if let Some(tx) = &self.receiver_shutdown_tx {
            let _ = tx.send(());
        }

        if let Some(join) = self.sender_join.take() {
            let _ = join.join();
            log_info(&self.log, "SenderWorker finalizado");
        }

        if let Some(join) = self.receiver_join.take() {
            let _ = join.join();
            log_info(&self.log, "ReceiverWorker finalizado");
        }

        self.shutdown_file_transfer();
    }

    /// Apaga los threads de transferencia de archivos SCTP.
    pub fn shutdown_file_transfer(&mut self) {
        log_info(&self.log, "Apagando SCTP File Sender y Receiver");

        if let Some(sctp_sender) = &mut self.sctp_file_sender.take() {
            sctp_sender.shutdown();
            log_info(&self.log, "SCTP File Sender finalizado");
        }

        if let Some(sctp_receiver) = &mut self.sctp_file_receiver.take() {
            sctp_receiver.shutdown();
            log_info(&self.log, "SCTP File Receiver finalizado");
        }
    }
}
