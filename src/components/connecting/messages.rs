use crate::components::connecting::{candidate_pairs::CandidatePair, errors::ListenerError};
use std::net::SocketAddr;

/// Mensajes que se envían al listener UDP desde el agente ICE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageAgentListener {
    SendBindingRequest {
        pair: CandidatePair,
    },
    SendUseCandidateRequest {
        pair: CandidatePair,
    },
    SendBindingResponse {
        pair: CandidatePair,
        tx_id: [u8; 12],
    },
    Shutdown,
}

/// Mensajes que se envían al agente ICE desde el listener UDP.
#[derive(Debug, Clone)]
pub enum MessageListenerAgent {
    StunBindingRequestRecibido { from: SocketAddr, tx_id: [u8; 12] },
    StunBindingResponseRecibido { from: SocketAddr },
    StunBindingUseCandidate { from: SocketAddr, tx_id: [u8; 12] },
    // Log(String), // Implementar a futuro
    Error(ListenerError, SocketAddr), // Mensaje de error con la dirección del remitente
}
