/// Estado de la llamada en la interfaz de usuario.
/// Usado para manejar el flujo de la llamada y los errores.
pub enum CallState {
    Idle,                //No en llamada
    OfferReceived,       //Oferta recibida, esperando generar respuesta
    AnswerReady,         //Respuesta generada, esperando conectar
    Negotiating,         //Negociando conexión
    WaitingConnect,      //Esperando conexión
    Connect,             //Conectando
    InCall,              //En llamada
    WaitingResponseFile, //Esperando respuesta de archivo
    RejectedFile,        //Archivo rechazado
    InCallSendingFile,   //En llamada y enviando archivo
    InCallReceivingFile, //En llamada y recibiendo archivo
    ReceiveFileComplete, //Recepción de archivo completada
    Error(String),       //Estado de error
}

impl CallState {
    pub fn is_idle(&self) -> bool {
        matches!(self, CallState::Idle)
    }

    pub fn is_waiting(&self) -> bool {
        matches!(self, CallState::WaitingConnect)
    }

    pub fn is_connecting(&self) -> bool {
        matches!(self, CallState::Negotiating)
    }

    pub fn is_receive_file_complete(&self) -> bool {
        matches!(self, CallState::ReceiveFileComplete)
    }

    pub fn is_in_call(&self) -> bool {
        matches!(self, CallState::InCall)
    }

    pub fn is_rejected_file(&self) -> bool {
        matches!(self, CallState::RejectedFile)
    }

    pub fn is_waiting_response_file(&self) -> bool {
        matches!(self, CallState::WaitingResponseFile)
    }

    pub fn is_sending_file(&self) -> bool {
        matches!(self, CallState::InCallSendingFile)
    }

    pub fn is_receiving_file(&self) -> bool {
        matches!(self, CallState::InCallReceivingFile)
    }

    pub fn reset(&mut self) {
        *self = CallState::Idle;
    }

    pub fn set_waiting(&mut self) {
        *self = CallState::WaitingConnect;
    }

    pub fn set_in_call(&mut self) {
        *self = CallState::InCall;
    }
}
