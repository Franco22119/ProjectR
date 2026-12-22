use crate::components::connecting::{
    candidate_pairs::{CandidatePair, formar_candidate_pairs},
    candidates::Candidate,
    errors::ChecklistError,
};
use std::net::SocketAddr;

/// Representa la checklist de pares candidatos ICE.
///
/// Contiene los pares candidatos y métodos para manejarlos durante el proceso de conectividad ICE.
///
/// # Metodos
/// * `new(local_candidates: &[Candidate], remote_candidates: &[Candidate]) -> Self`: Crea una checklist a partir de los candidatos locales y remotos.
///
/// * `new_and_unfreeze(local_candidates: &[Candidate], remote_candidates: &[Candidate]) -> Self`: Crea una checklist y descongela todos los pares candidatos.
///
/// * `is_completed(&mut self) -> bool`: Devuelve true si todos los pares están en estado Succeeded o Failed.
///
/// * `has_succeeded_pair(&self) -> bool`: Devuelve true si existe al menos un par en estado Succeeded.
///
/// * `get_all_waiting_pairs_and_set_progress(&mut self) -> Result<Vec<&mut CandidatePair>, ChecklistError>`: Devuelve todos los pares que están en estado Waiting y los marca como InProgress.
///
/// * `buscar_candidate_pair_por_remoto(&mut self, from: SocketAddr) -> Option<CandidatePair>`: Busca un par candidato por su IP y puerto remoto.
///
/// * `obtener_success_pair(&mut self) -> Option<CandidatePair>`: Elimina y devuelve el primer par en estado Succeeded.
///
/// * `es_nominado(&self, from: SocketAddr) -> bool`: Devuelve true si existe un par con la IP y puerto remoto dados en estado Nominado.
///
/// * `set_remote_progress(&mut self, from: SocketAddr) -> Result<(), ChecklistError>`: Establece el estado de un par candidato como InProgress.
///
/// * `set_remote_valid(&mut self, from: SocketAddr) -> Result<(), ChecklistError>`: Establece el estado de un par candidato como Valid.
///
/// * `set_remote_nominated(&mut self, from: SocketAddr) -> Result<(), ChecklistError>`: Establece el estado de un par candidato como Nominated.
///
/// * `set_remote_succeeded(&mut self, from: SocketAddr) -> Result<(), ChecklistError>`: Establece el estado de un par candidato como Succeeded.
///
/// * `set_remote_failed(&mut self, from: SocketAddr) -> Result<(), ChecklistError>`: Establece el estado de un par candidato como Failed
#[derive(Debug, Clone)]
pub struct Checklist {
    pub pairs: Vec<CandidatePair>,
}

impl Checklist {
    /// Crea una checklist a partir de los candidatos locales y remotos
    pub fn new(local_candidates: &[Candidate], remote_candidates: &[Candidate]) -> Self {
        let pairs = formar_candidate_pairs(local_candidates, remote_candidates);
        Checklist { pairs }
    }

    /// Devuelve true si existe al menos un par en estado Succeeded.
    pub fn has_succeeded_pair(&self) -> bool {
        self.pairs.iter().any(|p| p.is_succeeded())
    }

    // Descongela todos los pares candidatos en estado Frozen y los pasa a estado Waiting.
    fn unfreeze_all(&mut self) {
        for pair in &mut self.pairs {
            pair.unfreeze();
        }
    }

    /// Crea una checklist y descongela todos los pares candidatos.
    pub fn new_and_unfreeze(
        local_candidates: &[Candidate],
        remote_candidates: &[Candidate],
    ) -> Self {
        let mut checklist = Checklist::new(local_candidates, remote_candidates);
        checklist.unfreeze_all();
        checklist
    }

    /// Devuelve todos los pares que están en estado Waiting (mutable para poder cambiarlos)
    pub fn get_all_waiting_pairs_and_set_progress(
        &mut self,
    ) -> Result<Vec<&mut CandidatePair>, ChecklistError> {
        let mut waiting_pairs = Vec::new();
        for pair in &mut self.pairs {
            if pair.is_waiting() {
                pair.set_progress()?;
                waiting_pairs.push(pair);
            }
        }
        if waiting_pairs.is_empty() {
            return Err(ChecklistError::NoWaitingPairs);
        }
        Ok(waiting_pairs)
    }

    /// Busca un par candidato por su IP y puerto remoto. Devuelve su clon si lo encuentra. De lo contrario, None.
    /// Solo se soportan candidatos IPv4.
    pub fn buscar_candidate_pair_por_remoto(
        &mut self,
        from: SocketAddr,
    ) -> Option<&mut CandidatePair> {
        self.pairs
            .iter_mut()
            .find(|p| p.remote.ip == from.ip() && p.remote.port == from.port())
    }

    /// Elimina y devuelve el primer par en estado Succeeded, si existe.
    /// Cumple su rol, no es necesario tenerlo mas en la checklist.
    pub fn obtener_success_pair(&mut self) -> Option<CandidatePair> {
        if let Some(index) = self.pairs.iter().position(|p| p.is_succeeded()) {
            Some(self.pairs.remove(index))
        } else {
            None
        }
    }

    /// Devuelve true si existe un par con la IP y puerto remoto dados en estado Nominado.
    pub fn es_nominado(&self, from: SocketAddr) -> bool {
        self.pairs
            .iter()
            .any(|p| p.remote.ip == from.ip() && p.remote.port == from.port() && p.is_nominated())
    }

    // Todos los metodos siguientes funcionan con la IP y puerto remotos.

    /// Establece el estado de un par candidato como InProgress.
    pub fn set_remote_progress(&mut self, from: SocketAddr) -> Result<(), ChecklistError> {
        if let Some(p) = self
            .pairs
            .iter_mut()
            .find(|p| p.remote.ip == from.ip() && p.remote.port == from.port())
        {
            p.set_progress()?;
            Ok(())
        } else {
            Err(ChecklistError::PairNotFound(from.to_string()))
        }
    }

    /// Establece el estado de un par candidato como Valid.
    pub fn set_remote_valid(&mut self, from: SocketAddr) -> Result<(), ChecklistError> {
        if let Some(p) = self
            .pairs
            .iter_mut()
            .find(|p| p.remote.ip == from.ip() && p.remote.port == from.port())
        {
            p.set_valid()?;
            Ok(())
        } else {
            Err(ChecklistError::PairNotFound(from.to_string()))
        }
    }

    /// Establece el estado de un par candidato como Nominated.
    pub fn set_remote_nominated(&mut self, from: SocketAddr) -> Result<(), ChecklistError> {
        if let Some(p) = self
            .pairs
            .iter_mut()
            .find(|p| p.remote.ip == from.ip() && p.remote.port == from.port())
        {
            p.set_nominated()?;
            Ok(())
        } else {
            Err(ChecklistError::PairNotFound(from.to_string()))
        }
    }

    /// Establece el estado de un par candidato como Succeeded.
    pub fn set_remote_succeeded(&mut self, from: SocketAddr) -> Result<(), ChecklistError> {
        if let Some(p) = self
            .pairs
            .iter_mut()
            .find(|p| p.remote.ip == from.ip() && p.remote.port == from.port())
        {
            p.set_succeeded()?;
            Ok(())
        } else {
            Err(ChecklistError::PairNotFound(from.to_string()))
        }
    }

    /// Establece el estado de un par candidato como Failed.
    pub fn set_remote_failed(&mut self, from: SocketAddr) -> Result<(), ChecklistError> {
        if let Some(p) = self
            .pairs
            .iter_mut()
            .find(|p| p.remote.ip == from.ip() && p.remote.port == from.port())
        {
            p.set_failed()?;
            Ok(())
        } else {
            Err(ChecklistError::PairNotFound(from.to_string()))
        }
    }
}

#[cfg(test)]
mod test {

    use super::*;
    use crate::components::connecting::candidates::CandType;
    use std::{net::Ipv4Addr, vec};

    fn checklist_con_candidatos_genericos(
        freeze: bool,
    ) -> (Vec<Candidate>, Vec<Candidate>, Checklist) {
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

        let checklist = if freeze {
            Checklist::new(&vec_local, &vec_remote)
        } else {
            Checklist::new_and_unfreeze(&vec_local, &vec_remote)
        };
        (vec_local, vec_remote, checklist)
    }

    #[test]
    fn test_new() {
        let (locales, remotos, checklist) = checklist_con_candidatos_genericos(true);
        let pairs = &checklist.pairs;
        assert_eq!(pairs.len(), 1);
        let pair = &pairs[0];
        assert_eq!(pair.local, locales[0]);
        assert_eq!(pair.remote, remotos[0]);
    }

    #[test]
    fn test_new_and_unfreeze() {
        let (locales, remotos, checklist) = checklist_con_candidatos_genericos(false);
        let pairs = &checklist.pairs;
        assert!(pairs[0].is_waiting());
        assert_eq!(pairs.len(), 1);
        let pair = &pairs[0];
        assert_eq!(pair.local, locales[0]);
        assert_eq!(pair.remote, remotos[0]);
        assert!(pair.is_waiting());
    }
}
