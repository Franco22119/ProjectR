use crate::components::connecting::{
    candidates::CandType, candidates::Candidate, errors::CandidatePairError,
};
use std::net::Ipv4Addr;

/// Estructura que representa un par de candidatos (local y remoto) en ICE.
///
/// Se utiliza como estructura dentro de la checklist para los connectivity checks.
///
/// Cada par tiene una prioridad calculada según la formula del estándar ICE.
///
/// El par también posee un estado que puede ir variando (Waiting, InProgress, Succeeded, Failed, Frozen, Valid, Nominated).
///
/// El estado inicial es Frozen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatePair {
    pub local: Candidate,
    pub remote: Candidate,
    pub priority: u64,
    state: PairState, // Estado del par candidato
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PairState {
    Waiting,
    InProgress,
    Succeeded,
    Failed,
    Frozen,
    Valid,
    Nominated,
    // Otros estados pueden ser añadidos según el estándar ICE.
}

impl CandidatePair {
    /// Crea un nuevo par de candidatos a partir de un candidato local y uno remoto.
    pub fn new(local: Candidate, remote: Candidate) -> Self {
        let g = local.priority as u64;
        let d = remote.priority as u64;
        let priority = (1u64 << 32) * std::cmp::min(g, d)
            + 2 * std::cmp::max(g, d)
            + if g > d { 1 } else { 0 };

        CandidatePair {
            local,
            remote,
            priority,
            state: PairState::Frozen,
        }
    }

    /// Descongela el par candidato, cambiando su estado de Frozen a Waiting.
    pub fn unfreeze(&mut self) {
        if self.state == PairState::Frozen {
            self.state = PairState::Waiting;
        }
    }

    // Verifica si el cambio de estado es válido según las reglas del estándar ICE.
    fn valid_change_state(from: &PairState, to: &PairState) -> bool {
        matches!(
            (from, to),
            (PairState::Frozen, PairState::Waiting)
            | (PairState::Waiting, PairState::InProgress)
            | (PairState::InProgress, PairState::Valid)
            | (PairState::Valid, PairState::Nominated)
            | (PairState::Valid, PairState::Succeeded)
            | (PairState::Nominated, PairState::Succeeded)

            // Permite cambiar desde cualquier estado a failed
            | (PairState::Frozen, PairState::Failed)
            | (PairState::Waiting, PairState::Failed)
            | (PairState::InProgress, PairState::Failed)
            | (PairState::Valid, PairState::Failed)
            | (PairState::Nominated, PairState::Failed)
            | (PairState::Succeeded, PairState::Failed)
        )
    }

    // Cambiar el estado del par candidato.

    /// Establece el estado del par candidato a InProgress si el cambio es válido.
    pub fn set_progress(&mut self) -> Result<(), CandidatePairError> {
        if Self::valid_change_state(&self.state, &PairState::InProgress) {
            self.state = PairState::InProgress;
            Ok(())
        } else {
            Err(CandidatePairError::InvalidStateTransition(format!(
                "No se puede cambiar de estado {:?} a InProgress",
                self.state
            )))
        }
    }

    /// Establece el estado del par candidato a Valid si el cambio es válido.
    pub fn set_valid(&mut self) -> Result<(), CandidatePairError> {
        if Self::valid_change_state(&self.state, &PairState::Valid) {
            self.state = PairState::Valid;
            Ok(())
        } else {
            Err(CandidatePairError::InvalidStateTransition(format!(
                "No se puede cambiar de estado {:?} a Valid",
                self.state
            )))
        }
    }

    /// Establece el estado del par candidato a Nominated si el cambio es válido.
    pub fn set_nominated(&mut self) -> Result<(), CandidatePairError> {
        if Self::valid_change_state(&self.state, &PairState::Nominated) {
            self.state = PairState::Nominated;
            Ok(())
        } else {
            Err(CandidatePairError::InvalidStateTransition(format!(
                "No se puede cambiar de estado {:?} a Nominated",
                self.state
            )))
        }
    }

    /// Establece el estado del par candidato a Succeeded si el cambio es válido.
    pub fn set_succeeded(&mut self) -> Result<(), CandidatePairError> {
        if Self::valid_change_state(&self.state, &PairState::Succeeded) {
            self.state = PairState::Succeeded;
            Ok(())
        } else {
            Err(CandidatePairError::InvalidStateTransition(format!(
                "No se puede cambiar de estado {:?} a Succeeded",
                self.state
            )))
        }
    }

    /// Establece el estado del par candidato a Failed si el cambio es válido.
    pub fn set_failed(&mut self) -> Result<(), CandidatePairError> {
        if Self::valid_change_state(&self.state, &PairState::Failed) {
            self.state = PairState::Failed;
            Ok(())
        } else {
            Err(CandidatePairError::InvalidStateTransition(format!(
                "No se puede cambiar de estado {:?} a Failed",
                self.state
            )))
        }
    }

    /// Obtiene las direcciones IP y puertos del candidato local y remoto.
    pub fn get_pair_ip_port(&self) -> (Ipv4Addr, u16, Ipv4Addr, u16) {
        (
            self.local.ip,
            self.local.port,
            self.remote.ip,
            self.remote.port,
        )
    }

    //Métodos para verificar el estado del par candidato.

    /// Verifica si el par candidato está en estado Waiting.
    pub fn is_waiting(&self) -> bool {
        self.state == PairState::Waiting
    }

    /// Verifica si el par candidato está en estado Nominated.
    pub fn is_nominated(&self) -> bool {
        self.state == PairState::Nominated
    }

    /// Verifica si el par candidato está en estado Succeeded.
    pub fn is_succeeded(&self) -> bool {
        self.state == PairState::Succeeded
    }
}

// Transforma dos listas de candidatos (locales y remotos) en una lista de pares candidatos válidos, ordenados por prioridad descendente.
pub fn formar_candidate_pairs(
    local_candidates: &[Candidate],
    remote_candidates: &[Candidate],
) -> Vec<CandidatePair> {
    let mut pairs = Vec::new();

    for local in local_candidates {
        for remote in remote_candidates {
            // Solo se forman pares si el component_id y el transporte coinciden
            if local.component_id == remote.component_id
                && local.transport == remote.transport
                && local.cand_type == CandType::Host
            {
                pairs.push(CandidatePair::new(local.clone(), remote.clone()));
            }
        }
    }
    // Ordenamos por prioridad descendente (mayor primero)
    pairs.sort_by(|a, b| b.priority.cmp(&a.priority));
    pairs
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::components::connecting::candidates::{CandType, Candidate};
    use std::net::Ipv4Addr;

    #[test]
    fn test_formar_candidate_pairs() {
        let local_ip: Ipv4Addr = "192.168.1.2".parse().unwrap();
        let remote_ip: Ipv4Addr = "203.0.113.1".parse().unwrap();

        let vec_local = vec![Candidate::new(
            1,
            "UDP".to_string(),
            local_ip,
            5000,
            CandType::Host,
            None,
        )];
        let vec_remote = vec![Candidate::new(
            1,
            "UDP".to_string(),
            remote_ip,
            6000,
            CandType::Host,
            None,
        )];

        let pairs = formar_candidate_pairs(&vec_local, &vec_remote);
        assert_eq!(pairs.len(), 1);
        let pair = &pairs[0];
        assert_eq!(pair.local, vec_local[0]);
        assert_eq!(pair.remote, vec_remote[0]);
        assert_eq!(pair.state, PairState::Frozen);
    }

    #[test]
    fn test_formar_candidate_pairs_host_srflx() {
        let local_ip: Ipv4Addr = "192.168.1.2".parse().unwrap();
        let remote_ip: Ipv4Addr = "203.0.113.1".parse().unwrap();
        let candidate_host =
            Candidate::new(1, "UDP".to_string(), local_ip, 5000, CandType::Host, None);
        let candidate_srflx = Candidate::new(
            1,
            "UDP".to_string(),
            remote_ip,
            6000,
            CandType::ServerReflexive,
            None,
        );

        let vec_local = vec![candidate_host.clone(), candidate_srflx.clone()];
        let vec_remote = vec![candidate_host.clone(), candidate_srflx.clone()];

        let pairs = formar_candidate_pairs(&vec_local, &vec_remote);

        assert_eq!(pairs.len(), 2); // Solo se forman pares entre Host -> Host y Host -> Srflx
        assert_eq!(pairs[0].local, candidate_host);
        assert_eq!(pairs[0].remote, candidate_host);
        assert_eq!(pairs[1].local, candidate_host);
        assert_eq!(pairs[1].remote, candidate_srflx);
    }
}
