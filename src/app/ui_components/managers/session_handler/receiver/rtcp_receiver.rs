use crate::app::ui_components::managers::session_handler::receiver::stats_receiver::ReceiverStats;
use crate::app::ui_components::managers::session_handler::receiver::types::SessionReceiverEvent;
use crate::components::{rtcp::errors::RtcpReceiverError, rtcp::packet::*};
use crate::log::prelude::*;
use std::sync::mpsc::Sender;

/// Estructura que maneja la recepcion y procesamiento de paquetes RTCP.
/// Utiliza canales para comunicarse con el log y el session receiver.
/// Permite actualizar estadisticas y manejar diferentes tipos de paquetes RTCP.
pub struct RtcpReceiver {
    log: Sender<LogMessage>,
}

impl RtcpReceiver {
    /// Crea un nuevo RtcpReceiver con los canales proporcionados para logging y comunicacion con el session receiver.
    pub fn new(log: Sender<LogMessage>) -> Self {
        Self { log }
    }

    /// Recibe datos RTCP en bytes, los parsea y maneja el paquete correspondiente.
    /// Actualiza las estadisticas del receptor segun el contenido del paquete.
    /// Devuelve un error si el parseo falla o si hay problemas al enviar mensajes a otros componentes.
    /// # Argumentos
    /// * `data` - Bytes del paquete RTCP recibido.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    pub fn receive_rtcp_video(
        &mut self,
        packet: RtcpPacket,
        stats: &mut ReceiverStats,
    ) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        if !stats.validate_remote_ssrc(packet.ssrc()) {
            log_error(
                &self.log,
                &format!(
                    "SSRC remoto no coincide para el RTCP. Esperado: {:?}, Recibido: {:?}",
                    stats.remote_ssrc,
                    packet.ssrc()
                ),
            );
            return Err(RtcpReceiverError::InvalidSSRC(packet.ssrc()));
        }
        log_info(
            &self.log,
            &format!(
                "Paquete RTCP parseado exitosamente: {:?}",
                packet.header.packet_type
            ),
        );
        let event = self.handle_rtcp_packet_video(packet, stats)?;
        Ok(event)
    }

    /// Recibe datos RTCP en bytes, los parsea y maneja el paquete correspondiente.
    /// Actualiza las estadisticas del receptor segun el contenido del paquete.
    /// Devuelve un error si el parseo falla o si hay problemas al enviar mensajes a otros componentes.
    /// # Argumentos
    /// * `data` - Bytes del paquete RTCP recibido.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    pub fn receive_rtcp_audio(
        &mut self,
        packet: RtcpPacket,
        stats: &mut ReceiverStats,
    ) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        if !stats.validate_remote_ssrc(packet.ssrc()) {
            log_error(
                &self.log,
                &format!(
                    "SSRC remoto no coincide para el RTCP. Esperado: {:?}, Recibido: {:?}",
                    stats.remote_ssrc,
                    packet.ssrc()
                ),
            );
            return Err(RtcpReceiverError::InvalidSSRC(packet.ssrc()));
        }
        log_info(
            &self.log,
            &format!(
                "Paquete RTCP parseado exitosamente: {:?}",
                packet.header.packet_type
            ),
        );
        let event = self.handle_rtcp_packet_audio(packet, stats)?;
        Ok(event)
    }

    /// Maneja un paquete RTCP segun su tipo,
    /// actualizando las estadisticas del receptor o enviando mensajes al session receiver.
    /// # Argumentos
    /// * `packet` - Paquete RTCP ya parseado.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    /// # Retorna
    /// * `SessionReceiverEvent` - Evento generado por el manejo del paquete RTCP.
    ///
    pub fn handle_rtcp_packet_video(
        &mut self,
        packet: RtcpPacket,
        stats: &mut ReceiverStats,
    ) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        match packet.payload {
            RtcpPayload::SenderReport(sr) => Ok(self.handle_sender_report_video(sr, stats)),
            RtcpPayload::ReceiverReport(rr) => Ok(self.handle_receiver_report(rr)?),
            RtcpPayload::SourceDescription(sd) => Ok(self.handle_sdes(sd)?),
            RtcpPayload::Bye(bye) => Ok(self.handle_bye(bye)?),
            RtcpPayload::App(app) => Ok(self.handle_app(app)?),
        }
    }

    /// Maneja un paquete RTCP segun su tipo,
    /// actualizando las estadisticas del receptor o enviando mensajes al session receiver.
    /// # Argumentos
    /// * `packet` - Paquete RTCP ya parseado.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    /// # Retorna
    /// * `SessionReceiverEvent` - Evento generado por el manejo del paquete RTCP.
    ///
    pub fn handle_rtcp_packet_audio(
        &mut self,
        packet: RtcpPacket,
        stats: &mut ReceiverStats,
    ) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        match packet.payload {
            RtcpPayload::SenderReport(sr) => Ok(self.handle_sender_report_audio(sr, stats)),
            RtcpPayload::ReceiverReport(rr) => Ok(self.handle_receiver_report(rr)?),
            RtcpPayload::SourceDescription(sd) => Ok(self.handle_sdes(sd)?),
            RtcpPayload::Bye(bye) => Ok(self.handle_bye(bye)?),
            RtcpPayload::App(app) => Ok(self.handle_app(app)?),
        }
    }

    /// Actualiza las estadisticas del receptor basandose en el reporte del emisor recibido.
    /// # Argumentos
    /// * `sr` - Reporte del emisor recibido.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    /// # Retorna
    /// * `SessionReceiverEvent::RtcpSR(String)` - Evento que contiene el reporte actualizado.
    ///
    fn handle_sender_report_video(
        &mut self,
        sr: RtcpSenderReport,
        stats: &mut ReceiverStats,
    ) -> SessionReceiverEvent {
        log_debug(&self.log, "Manejando Sender Report RTCP recibido");
        stats.update_from_sender_report(&sr);
        SessionReceiverEvent::RtcpSRVideo
    }

    /// Actualiza las estadisticas del receptor basandose en el reporte del emisor recibido.
    /// # Argumentos
    /// * `sr` - Reporte del emisor recibido.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    /// # Retorna
    /// * `SessionReceiverEvent::RtcpSR(String)` - Evento que contiene el reporte actualizado.
    ///
    fn handle_sender_report_audio(
        &mut self,
        sr: RtcpSenderReport,
        stats: &mut ReceiverStats,
    ) -> SessionReceiverEvent {
        log_debug(&self.log, "Manejando Sender Report RTCP recibido");
        stats.update_from_sender_report(&sr);
        SessionReceiverEvent::RtcpSRAudio
    }

    /// Maneja el reporte del receptor recibido. Actualmente no implementado.
    /// # Argumentos
    /// * `rr` - Reporte del receptor recibido.
    /// # Retorna
    /// * `SessionReceiverEvent::RtcpRR(RtcpReceiverReport)` - Evento que contiene el RR recibido
    ///
    fn handle_receiver_report(
        &mut self,
        rr: RtcpReceiverReport,
    ) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        log_debug(&self.log, "Manejando Receiver Report RTCP recibido");
        Ok(SessionReceiverEvent::RtcpRR(rr))
    }

    /// Maneja los items de descripcion de fuente (SDES) recibidos.
    /// Actualmente solo procesa el item CNAME y envia un mensaje al Session Receiver.
    /// # Argumentos
    /// * `sd` - Descripcion de fuente recibida.
    /// # Retorna
    /// * `SessionReceiverEvent::RtcpSDES(RtcpSourceDescription)` - Evento que contiene la SDES recibida.
    ///
    fn handle_sdes(
        &mut self,
        sd: RtcpSourceDescription,
    ) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        log_debug(&self.log, "Manejando Source Description RTCP recibido");
        Ok(SessionReceiverEvent::RtcpSDES(sd))
    }

    /// Maneja el paquete BYE recibido, actualizando las estadisticas del receptor
    /// y logueando el motivo de la desconexion si esta presente.
    /// # Argumentos
    /// * `bye` - Paquete BYE recibido.
    /// * `stats` - Estadisticas del receptor que pueden ser actualizadas.
    /// # Retorna
    /// * `SessionReceiverEvent::RtcpBYE(RtcpBye)` - Evento que contiene el BYE recibido.
    ///
    fn handle_bye(&mut self, bye: RtcpBye) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        match &bye.reason {
            Some(reason) => {
                log_info(
                    &self.log,
                    &format!("Recibido RTCP BYE de SSRC {}. Razon: {}", bye.ssrc, reason),
                );
            }
            None => {
                log_info(
                    &self.log,
                    &format!(
                        "Recibido RTCP BYE de SSRC {}. Sin razon especificada.",
                        bye.ssrc
                    ),
                );
            }
        }
        Ok(SessionReceiverEvent::RtcpBYE(bye))
    }

    /// Maneja el paquete APP recibido, logueando su contenido.
    /// # Argumentos
    /// * `app` - Paquete APP recibido.
    /// # Retorna
    /// * `SessionReceiverEvent::RtcpAPP(RtcpApp)` - Evento que contiene el APP recibido.
    ///
    fn handle_app(&mut self, app: RtcpApp) -> Result<SessionReceiverEvent, RtcpReceiverError> {
        log_info(
            &self.log,
            &format!(
                "Recibido RTCP APP de SSRC {}. Datos: {:?}",
                app.ssrc, app.data
            ),
        );
        Ok(SessionReceiverEvent::RtcpAPP(app))
    }
}
