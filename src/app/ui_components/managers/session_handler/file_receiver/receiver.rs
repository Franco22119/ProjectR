use crate::app::ui_components::main_ui::events::Event as UiEvent;
use crate::app::ui_components::managers::files::file_manager::FileManager;
use crate::app::ui_components::managers::session_handler::file_receiver::errors::SctpServerError;
use crate::components::security::dtls::DtlsConn;
use crate::log::prelude::*;
use sctp_proto::{
    Association, AssociationHandle, DatagramEvent, Endpoint, EndpointConfig, Event, Payload,
    ServerConfig, StreamEvent,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc::Sender};
use std::thread;
use std::time::{Duration, Instant};

pub struct SctpServer {
    fm: Arc<Mutex<FileManager>>,
    endpoint: Arc<Mutex<Endpoint>>,
    assoc: Arc<Mutex<Option<Association>>>,
    assoc_handle: Arc<Mutex<Option<AssociationHandle>>>,
    dtls: Arc<Mutex<DtlsConn>>,
    thread_handle: Option<std::thread::JoinHandle<()>>,
    main_tx: Option<Sender<UiEvent>>,
    shutdown: Arc<AtomicBool>,
    log: Sender<LogMessage>,
}

impl SctpServer {
    /// Crea una nueva instancia de SctpServer
    /// # Argumentos
    /// * `dtls` - Conexión DTLS para enviar/recibir datos
    /// * `main_tx` - Canal para enviar eventos a la UI principal
    /// * `log` - Canal para enviar mensajes de log
    /// # Retorna
    /// * `SctpServer` - Nueva instancia de SctpServer
    ///
    pub fn new(
        dtls: Arc<Mutex<DtlsConn>>,
        main_tx: Option<Sender<UiEvent>>,
        log: Sender<LogMessage>,
    ) -> Self {
        // Crear Endpoint para server
        let server_config = ServerConfig::default();
        let config = EndpointConfig::default();

        let endpoint = Endpoint::new(Arc::new(config), Some(server_config.into()));

        Self {
            fm: Arc::new(Mutex::new(FileManager::new())),
            endpoint: Arc::new(Mutex::new(endpoint)),
            assoc: Arc::new(Mutex::new(None)),
            assoc_handle: Arc::new(Mutex::new(None)),
            dtls,
            thread_handle: None,
            main_tx,
            shutdown: Arc::new(AtomicBool::new(false)),
            log,
        }
    }

    /// Inicia el thread de recepción SCTP
    /// # Argumentos
    /// * `path` - Ruta del archivo a recibir
    /// * `sid` - Stream ID a utilizar para la recepción
    /// * `size` - Tamaño esperado del archivo a recibir
    /// # Returna
    /// * `Result<(), SctpServerError>` - Resultado de la operación
    ///
    pub fn begin_receive(
        &mut self,
        path: PathBuf,
        sid: u16,
        size: usize,
    ) -> Result<(), SctpServerError> {
        self.fm
            .lock()
            .map_err(|_| SctpServerError::FileManagerLock)?
            .begin_receive(path, sid, size)?;

        let fm = self.fm.clone();
        let endpoint = self.endpoint.clone();
        let assoc = self.assoc.clone();
        let handle = self.assoc_handle.clone();
        let dtls = self.dtls.clone();
        let main_tx = self.main_tx.clone();
        let shutdown = self.shutdown.clone();
        let log = self.log.clone();

        let thread_handle = thread::spawn(move || {
            loop {
                if shutdown.load(Ordering::Relaxed) {
                    return;
                }
                if let Err(e) = run_sctp_receiver(&assoc, &handle, &endpoint, &dtls, &fm, &log) {
                    match e {
                        SctpServerError::NoAssociation => {
                            // No hay asociación todavia, dormimos el thread un rato
                            thread::sleep(Duration::from_millis(100));
                        }
                        _ => {
                            log_error(&log, &format!("Error en SCTP receiver: {:?}", e));
                        }
                    }
                }

                if fm
                    .lock()
                    .map_err(|_| SctpServerError::FileManagerLock)
                    .map(|fm| fm.is_receiving_done(sid))
                    .unwrap_or(false)
                {
                    if let Some(tx) = main_tx {
                        let _ = tx.send(UiEvent::FileReceivedComplete);
                    }
                    log_info(
                        &log,
                        &format!("Transferencia completada en el stream {}", sid),
                    );
                    return;
                }
                thread::sleep(Duration::from_millis(2));
            }
        });
        self.thread_handle = Some(thread_handle);
        Ok(())
    }

    /// Detener el thread de recepción SCTP
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }

    /// Inyecta datagramas SCTP que llegan por DTLS
    pub fn on_dtls_bytes(
        &mut self,
        bytes: Vec<u8>,
        remote: SocketAddr,
    ) -> Result<(), SctpServerError> {
        let now = Instant::now();

        let mut endpoint = self
            .endpoint
            .lock()
            .map_err(|_| SctpServerError::EndpointLockPoisoned)?;

        if let Some((ah, de)) = endpoint.handle(now, remote, None, None, bytes::Bytes::from(bytes))
        {
            match de {
                DatagramEvent::AssociationEvent(ev) => {
                    self.assoc
                        .lock()
                        .map_err(|_| SctpServerError::AssociationLockPoisoned)?
                        .as_mut()
                        .ok_or(SctpServerError::NoAssociation)?
                        .handle_event(ev);
                }
                DatagramEvent::NewAssociation(new_assoc) => {
                    log_info(&self.log, "Nueva asociación SCTP establecida");
                    *self
                        .assoc
                        .lock()
                        .map_err(|_| SctpServerError::AssociationLockPoisoned)? = Some(new_assoc);
                    *self
                        .assoc_handle
                        .lock()
                        .map_err(|_| SctpServerError::AssociationHandleLockPoisoned)? = Some(ah);
                }
            }
        }
        Ok(())
    }
}

/// Una iteración del loop de recepción SCTP
fn run_sctp_receiver(
    assoc: &Arc<Mutex<Option<Association>>>,
    assoc_handle: &Arc<Mutex<Option<AssociationHandle>>>,
    endpoint: &Arc<Mutex<Endpoint>>,
    dtls: &Arc<Mutex<DtlsConn>>,
    fm: &Arc<Mutex<FileManager>>,
    log: &Sender<LogMessage>,
) -> Result<(), SctpServerError> {
    let now = Instant::now();
    let handle = {
        let h = assoc_handle
            .lock()
            .map_err(|_| SctpServerError::AssociationHandleLockPoisoned)?;
        h.ok_or(SctpServerError::NoAssociationHandle)?
    };

    // Recolectar eventos y datagramas salientes sin mantener lock de assoc/endpoint al tomar lock de dtls
    let mut endpoint_events = Vec::new();
    let mut outgoing_packets: Vec<bytes::Bytes> = Vec::new();
    {
        let mut assoc_guard = assoc
            .lock()
            .map_err(|_| SctpServerError::AssociationLockPoisoned)?;
        let a = assoc_guard.as_mut().ok_or(SctpServerError::NoAssociation)?;

        while let Some(ev) = a.poll() {
            handle_stream_events(fm.clone(), a, ev, log)?;
        }
        while let Some(ev) = a.poll_endpoint_event() {
            endpoint_events.push(ev);
        }
        while let Some(tx) = a.poll_transmit(now) {
            if let Payload::RawEncode(bytes) = tx.payload {
                outgoing_packets.extend(bytes);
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
            .map_err(|_| SctpServerError::EndpointLockPoisoned)?;
        for ev in endpoint_events {
            ep.handle_event(handle, ev);
        }
    }

    if !outgoing_packets.is_empty() {
        let mut d = dtls
            .lock()
            .map_err(|_| SctpServerError::DtlsError("DTLS lock poisoned".into()))?;
        for b in outgoing_packets {
            d.send(&b)
                .map_err(|e| SctpServerError::DtlsError(format!("{:?}", e)))?;
        }
    }

    Ok(())
}

/// Manejo de eventos de stream SCTP
fn handle_stream_events(
    fm: Arc<Mutex<FileManager>>,
    a: &mut Association,
    event: Event,
    log: &Sender<LogMessage>,
) -> Result<(), SctpServerError> {
    match event {
        Event::Connected => {
            log_info(log, "SCTP Association connected");
        }
        Event::Stream(stream_event) => {
            match stream_event {
                StreamEvent::Opened => {
                    log_info(log, "SCTP stream opened");
                    a.accept_stream();
                }
                StreamEvent::Readable { id } => {
                    // Obtener el stream
                    let mut stream = a
                        .stream(id)
                        .map_err(|e| SctpServerError::StreamError(format!("{:?}", e)))?;

                    let mut fm = fm.lock().map_err(|_| SctpServerError::FileManagerLock)?;

                    // Leer todos los chunks disponibles
                    while let Ok(opt) = stream.read() {
                        let Some(chunks) = opt else {
                            break;
                        };

                        let mut buffer = vec![0u8; chunks.len()];
                        let _ = chunks.read(&mut buffer);

                        // Escribir en file manager
                        fm.write_received_chunk(id, &buffer)?;
                    }
                }
                StreamEvent::Finished { id } => {
                    log_info(log, &format!("SCTP stream {} finished", id));
                    a.stream(id)
                        .map_err(|e| SctpServerError::StreamError(format!("{:?}", e)))?
                        .finish()
                        .map_err(|e| SctpServerError::StreamError(format!("{:?}", e)))?;
                    fm.lock()
                        .map_err(|_| SctpServerError::FileManagerLock)?
                        .finish_receive(id);
                }
                StreamEvent::Stopped { id, error_code } => {
                    log_info(
                        log,
                        &format!("SCTP stream {} stopped with error code {}", id, error_code),
                    );
                    let mut stream = a
                        .stream(id)
                        .map_err(|e| SctpServerError::StreamError(format!("{:?}", e)))?;
                    stream
                        .stop()
                        .map_err(|e| SctpServerError::StreamError(format!("{:?}", e)))?;
                }
                _ => {}
            }
        }
        _ => {}
    }
    Ok(())
}
