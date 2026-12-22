use std::time::Instant;

/// Estadísticas de feedback recibidas por el Session Sender desde el Session Receiver -> RTCP RR
/// Contiene información sobre la calidad de la recepción de los paquetes RTP enviados, incluye:
/// - SSRC remoto
/// - Fracción de paquetes perdidos
/// - Paquetes perdidos acumulados
/// - Número de secuencia más alto recibido
/// - Jitter intercuartílico
/// - Último timestamp NTP del SR recibido
/// - Retardo desde el último SR recibido
#[derive(Debug)]
pub struct StatsFeedback {
    pub remote_ssrc: u32,
    pub fraction_lost: u8,
    pub cumulative_lost: u32,
    pub highest_seq_no_received: u32,
    pub jitter: u32,
    pub last_sr_timestamp: u64,
    pub delay_since_last_sr: u32,
    pub last_report_time: Instant,
}

impl Default for StatsFeedback {
    fn default() -> Self {
        StatsFeedback {
            remote_ssrc: 0,
            fraction_lost: 0,
            cumulative_lost: 0,
            highest_seq_no_received: 0,
            jitter: 0,
            last_sr_timestamp: 0,
            delay_since_last_sr: 0,
            last_report_time: Instant::now(),
        }
    }
}

impl StatsFeedback {
    /// Crea una nueva instancia de StatsFeedback con valores predeterminados.
    pub fn new() -> Self {
        StatsFeedback::default()
    }

    /// Verifica si el SSRC está vacío (es cero).
    pub fn is_empty_ssrc(&self) -> bool {
        self.remote_ssrc == 0
    }

    /// Establece el SSRC remoto.
    pub fn set_ssrc(&mut self, ssrc: u32) {
        self.remote_ssrc = ssrc;
    }

    /// Actualiza las estadísticas de feedback con los nuevos valores proporcionados.
    /// # Argumentos
    /// * `fraction_lost` - Fracción de paquetes perdidos.
    /// * `cumulative_lost` - Paquetes perdidos acumulados.
    /// * `highest_seq_no_received` - Número de secuencia más alto recibido.
    /// * `jitter` - Jitter intercuartílico.
    /// * `last_sr_timestamp` - Último timestamp NTP del SR recibido.
    /// * `delay_since_last_sr` - Retardo desde el último SR recibido.
    ///
    pub fn update(
        &mut self,
        fraction_lost: u8,
        cumulative_lost: u32,
        highest_seq_no_received: u32,
        jitter: u32,
        last_sr_timestamp: u64,
        delay_since_last_sr: u32,
    ) {
        self.fraction_lost = fraction_lost;
        self.cumulative_lost = cumulative_lost;
        self.highest_seq_no_received = highest_seq_no_received;
        self.jitter = jitter;
        self.last_sr_timestamp = last_sr_timestamp;
        self.delay_since_last_sr = delay_since_last_sr;
        self.last_report_time = Instant::now();
    }

    /// Genera un reporte de las estadísticas de feedback en formato string.
    /// # Retorna
    /// * `String` - Reporte de estadísticas en formato string.
    ///
    pub fn report(&self) -> String {
        format!(
            "StatsFeedback {{ remote_ssrc: {}, fraction_lost: {}, cumulative_lost: {}, highest_seq_no_received: {}, jitter: {}, last_sr_timestamp: {}, delay_since_last_sr: {} }}",
            self.remote_ssrc,
            self.fraction_lost,
            self.cumulative_lost,
            self.highest_seq_no_received,
            self.jitter,
            self.last_sr_timestamp,
            self.delay_since_last_sr
        )
    }
}
