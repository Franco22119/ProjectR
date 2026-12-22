use crate::app::ui_components::main_ui::events::Event as UiEvent;
use crate::app::ui_components::managers::files::file_manager::FileManager;
use crate::app::ui_components::managers::session_handler::file_sender::errors::SctpClientError;
use crate::components::security::dtls::DtlsConn;
use crate::log::prelude::*;
use sctp_proto::{
    Association, AssociationHandle, ClientConfig, DatagramEvent, Endpoint, EndpointConfig, Event,
    Payload, PayloadProtocolIdentifier, StreamEvent,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

const BUFFERED_LOW_THRESHOLD: usize = 1024; // Enviar siguiente chunk cuando queden ~1KiB en buffer

pub struct SctpClient {
    fm: Arc<Mutex<FileManager>>,
    endpoint: Arc<Mutex<Endpoint>>,
    assoc: Arc<Mutex<Option<Association>>>,
    handle: Arc<Mutex<Option<AssociationHandle>>>,
    dtls: Arc<Mutex<DtlsConn>>,
    thread: Option<std::thread::JoinHandle<()>>,
    main_tx: Option<Sender<UiEvent>>,
    shutdown: Arc<AtomicBool>,
    log: Sender<LogMessage>,
}

impl SctpClient {
    /// Crea una nueva instancia de SctpClient
    /// # Argumentos
    /// * `dtls` - Conexión DTLS para enviar/recibir datos
    /// * `main_tx` - Canal para enviar eventos a la UI principal
    /// * `log` - Canal para enviar mensajes de log
    /// # Retorna
    /// * `SctpClient` - Nueva instancia de SctpClient
    ///
    pub fn new(
        dtls: Arc<Mutex<DtlsConn>>,
        main_tx: Option<Sender<UiEvent>>,
        log: Sender<LogMessage>,
    ) -> Self {
        // Crear Endpoint Config
        let endpoint_config = EndpointConfig::default();
        let endpoint = Endpoint::new(Arc::new(endpoint_config), None);
        Self {
            fm: Arc::new(Mutex::new(FileManager::new())),
            endpoint: Arc::new(Mutex::new(endpoint)),
            assoc: Arc::new(Mutex::new(None)),
            handle: Arc::new(Mutex::new(None)),
            dtls,
            thread: None,
            main_tx,
            shutdown: Arc::new(AtomicBool::new(false)),
            log,
        }
    }

    /// Conectar la asociación SCTP
    /// # Retorna
    /// * `Result<(), SctpClientError>` - Resultado de la operación
    ///
    pub fn connect(&mut self) -> Result<(), SctpClientError> {
        let mut endpoint = self
            .endpoint
            .lock()
            .map_err(|_| SctpClientError::EndpointLockPoisoned)?;
        let dtls = self.dtls.lock().map_err(|_| {
            SctpClientError::DtlsError("Failed to lock DTLS connection".to_string())
        })?;
        let (handle, association) = endpoint
            .connect(ClientConfig::default(), dtls.remote_addr)
            .map_err(|e| SctpClientError::ConnectError(format!("SCTP connect error: {:?}", e)))?;

        *self
            .assoc
            .lock()
            .map_err(|_| SctpClientError::AssociationLockPoisoned)? = Some(association);
        *self
            .handle
            .lock()
            .map_err(|_| SctpClientError::AssociationHandleLockPoisoned)? = Some(handle);

        Ok(())
    }

    /// Inicia el thread de envío SCTP
    /// # Argumentos
    /// * `path` - Ruta del archivo a enviar
    /// * `sid` - Stream ID a utilizar para el envío
    /// # Returna
    /// * `Result<(), SctpClientError>` - Resultado de la operación
    ///
    pub fn begin_send_file(&mut self, path: PathBuf, sid: u16) -> Result<(), SctpClientError> {
        self.fm
            .lock()
            .map_err(|_| SctpClientError::FileManagerLock)?
            .begin_send(path, sid)
            .map_err(|e| SctpClientError::StreamError(e.to_string()))?;

        let fm = self.fm.clone();
        let endpoint = self.endpoint.clone();
        let assoc = self.assoc.clone();
        let handle = self.handle.clone();
        let dtls = self.dtls.clone();
        let main_tx = self.main_tx.clone();
        let shutdown = self.shutdown.clone();
        let log = self.log.clone();

        let thread_handle = thread::spawn(move || {
            loop {
                if shutdown.load(Ordering::Relaxed) {
                    return;
                }
                if let Err(e) = run_sctp_sender(&assoc, &handle, &endpoint, &dtls, &fm, &log) {
                    log_error(&log, &format!("Error en SCTP sender: {:?}", e));
                }

                // Si el FileManager ya no tiene estado de envío, notificar completado
                if fm.lock().map(|fm| fm.is_sending_done(sid)).unwrap_or(false) {
                    if let Some(tx) = &main_tx {
                        let _ = tx.send(UiEvent::FileSendComplete);
                    }
                    log_info(&log, "Transferencia enviada por completo");
                    return;
                }
                thread::sleep(std::time::Duration::from_millis(2));
            }
        });
        self.thread = Some(thread_handle);
        Ok(())
    }

    /// Detener el thread de envío SCTP
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }

    /// Inyecta datagramas SCTP que llegan por DTLS
    pub fn on_dtls_bytes(
        &mut self,
        bytes: Vec<u8>,
        remote: SocketAddr,
    ) -> Result<(), SctpClientError> {
        let now = Instant::now();

        let mut endpoint = self
            .endpoint
            .lock()
            .map_err(|_| SctpClientError::EndpointLockPoisoned)?;

        if let Some((_, DatagramEvent::AssociationEvent(ev))) =
            endpoint.handle(now, remote, None, None, bytes::Bytes::from(bytes))
        {
            log_debug(&self.log, &format!("SCTP Association Event: {:?}", ev));
            self.assoc
                .lock()
                .map_err(|_| SctpClientError::AssociationLockPoisoned)?
                .as_mut()
                .ok_or(SctpClientError::NoAssociation)?
                .handle_event(ev);
        }
        Ok(())
    }
}

/// Una iteración del loop de envío SCTP
fn run_sctp_sender(
    assoc: &Arc<Mutex<Option<Association>>>,
    assoc_handle: &Arc<Mutex<Option<AssociationHandle>>>,
    endpoint: &Arc<Mutex<Endpoint>>,
    dtls: &Arc<Mutex<DtlsConn>>,
    fm: &Arc<Mutex<FileManager>>,
    log: &Sender<LogMessage>,
) -> Result<(), SctpClientError> {
    let now = Instant::now();
    let handle = {
        let h = assoc_handle
            .lock()
            .map_err(|_| SctpClientError::AssociationLockPoisoned)?;
        h.ok_or(SctpClientError::NoAssociationHandle)?
    };

    // Recolectar eventos y datagramas salientes sin mantener lock de assoc/endpoint al tomar lock de dtls
    let mut endpoint_events = Vec::new();
    let mut outgoing_packets: Vec<bytes::Bytes> = Vec::new();
    {
        let mut assoc_guard = assoc
            .lock()
            .map_err(|_| SctpClientError::AssociationLockPoisoned)?;
        let a = assoc_guard.as_mut().ok_or(SctpClientError::NoAssociation)?;

        while let Some(ev) = a.poll() {
            handle_stream_events(fm.clone(), a, ev, log)?;
        }
        if !a.is_handshaking() {
            try_send_one_chunk(fm.clone(), a, log)?;
        }
        while let Some(ev) = a.poll_endpoint_event() {
            endpoint_events.push(ev);
        }
        while let Some(tx) = a.poll_transmit(now) {
            if let Payload::RawEncode(chunks) = tx.payload {
                outgoing_packets.extend(chunks);
            }
        }
        if let Some(t) = a.poll_timeout()
            && now >= t
        {
            a.handle_timeout(now);
        }
    }

    if !endpoint_events.is_empty() {
        let mut ep = endpoint
            .lock()
            .map_err(|_| SctpClientError::EndpointLockPoisoned)?;
        for ev in endpoint_events {
            ep.handle_event(handle, ev);
        }
    }

    if !outgoing_packets.is_empty() {
        let mut d = dtls
            .lock()
            .map_err(|_| SctpClientError::DtlsError("DTLS lock poisoned".into()))?;
        for b in outgoing_packets {
            if let Err(e) = d.send(&b) {
                log_error(log, &format!("DTLS send error: {:?}", e));
            }
        }
    }
    Ok(())
}

/// Intenta enviar un chunk de datos por SCTP
fn try_send_one_chunk(
    fm: Arc<Mutex<FileManager>>,
    a: &mut Association,
    log: &Sender<LogMessage>,
) -> Result<(), SctpClientError> {
    let mut fm_lock = fm.lock().map_err(|_| SctpClientError::FileManagerLock)?;
    let Some((sid, data)) = fm_lock.peek_send_chunk()? else {
        return Ok(());
    };

    let mut stream = a
        .stream(sid)
        .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;

    // Avanzar solo cuando no hay datos pendientes en el buffer del stream.
    if stream.buffered_amount().unwrap_or(usize::MAX) == 0 && stream.is_writable() {
        if data.is_empty() {
            // EOF: cerrar el stream y limpiar estado de envío
            stream
                .finish()
                .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
            fm_lock.finish_send(sid);
            return Ok(());
        }
        stream
            .write(data)
            .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
        log_info(log, &format!("Bytes enviados por el stream {}", data.len()));
        fm_lock.commit_sent_chunk(sid);
    }
    Ok(())
}

/// Manejo de eventos de stream SCTP
fn handle_stream_events(
    fm: Arc<Mutex<FileManager>>,
    a: &mut Association,
    event: Event,
    log: &Sender<LogMessage>,
) -> Result<(), SctpClientError> {
    match event {
        Event::Connected => {
            log_info(log, "SCTP Association connected");
            let stream_id = 0;
            a.open_stream(stream_id, PayloadProtocolIdentifier::Binary)
                .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
            if let Ok(mut stream) = a.stream(stream_id) {
                let _ = stream.set_buffered_amount_low_threshold(BUFFERED_LOW_THRESHOLD);
            }
            try_send_one_chunk(fm, a, log)?;
        }
        Event::Stream(stream_event) => match stream_event {
            StreamEvent::Opened => {
                log_info(log, "SCTP stream opened");
                if let Ok(mut stream) = a.stream(0) {
                    let _ = stream.set_buffered_amount_low_threshold(BUFFERED_LOW_THRESHOLD);
                }
            }
            StreamEvent::Writable { id } => {
                log_info(log, &format!("SCTP stream {} writable", id));
                try_send_one_chunk(fm, a, log)?;
            }
            StreamEvent::BufferedAmountLow { id } => {
                log_info(log, &format!("SCTP stream {} buffered amount low", id));
                try_send_one_chunk(fm, a, log)?;
            }
            StreamEvent::Finished { id } => {
                log_info(log, &format!("SCTP stream {} finished", id));
                let mut stream = a
                    .stream(id)
                    .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
                stream
                    .finish()
                    .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
            }
            StreamEvent::Stopped { id, error_code } => {
                log_info(
                    log,
                    &format!("SCTP stream {} stopped with error code {}", id, error_code),
                );
                let mut stream = a
                    .stream(id)
                    .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
                stream
                    .stop()
                    .map_err(|e| SctpClientError::StreamError(format!("{:?}", e)))?;
            }
            _ => {}
        },
        _ => {}
    }
    Ok(())
}
