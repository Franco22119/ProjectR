use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{SocketAddr, UdpSocket};
use std::result;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Receiver;

/// Canal UDP manual que implementa las traits Read y Write.
/// Cuidado: La lectura es bloqueante hasta que se recibe un paquete del canal.
/// Write envía datos a través del socket UDP ya conectado.
#[derive(Debug)]
pub struct ManualUdpChannel {
    socket: UdpSocket,
    remote: SocketAddr,
    rx: Receiver<Vec<u8>>,
    mode: Arc<AtomicU8>, // 0 = Handshake, 1 = Application
}

impl ManualUdpChannel {
    pub fn new(
        socket: UdpSocket,
        rx: Receiver<Vec<u8>>,
        remote: SocketAddr,
        mode: Arc<AtomicU8>,
    ) -> Self {
        Self {
            socket,
            remote,
            rx,
            mode,
        }
    }
}

impl Read for ManualUdpChannel {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        match self.mode.load(Ordering::SeqCst) {
            0 => {
                // Durante handshake → SOLO socket. En Windows, SO_RCVTIMEO (10060) devuelve TimedOut
                // y ICMP unreachable (10054) devuelve ConnectionReset; mapear ambos a WouldBlock
                // para que OpenSSL reintente el handshake en lugar de abortar con SSL_ERROR_SYSCALL.
                match self.socket.recv(buf) {
                    Ok(n) if n > 0 && buf[0] <= 3 => {
                        // Descartar paquetes STUN tardíos del cierre de ICE
                        Err(Error::new(ErrorKind::WouldBlock, "Discarded stray STUN packet"))
                    }
                    Ok(n) => Ok(n),
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::TimedOut | ErrorKind::ConnectionReset
                        ) =>
                    {
                        Err(Error::new(ErrorKind::WouldBlock, e.to_string()))
                    }
                    Err(e) => Err(e),
                }
            }
            1 => {
                // Después del handshake → lectura no bloqueante del canal para evitar deadlock en UI
                match self.rx.try_recv() {
                    Ok(data) => {
                        let len = data.len().min(buf.len());
                        buf[..len].copy_from_slice(&data[..len]);
                        Ok(len)
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        Err(Error::new(ErrorKind::WouldBlock, "No DTLS packet queued"))
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        Err(Error::new(ErrorKind::UnexpectedEof, "Channel closed"))
                    }
                }
            }
            _ => Err(Error::new(ErrorKind::InvalidData, "Invalid mode")),
        }
    }
}

impl Write for ManualUdpChannel {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        match self.socket.peer_addr() {
            Ok(_) => self.socket.send(buf),
            Err(_) => self.socket.send_to(buf, self.remote),
        }
    }

    fn flush(&mut self) -> result::Result<(), Error> {
        Ok(())
    }
}
