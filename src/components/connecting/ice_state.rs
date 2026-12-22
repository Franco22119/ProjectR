// -----------------------------------------------------------------------------
// Estado del agente ICE
// -----------------------------------------------------------------------------

use crate::components::connecting::errors::StateError;

/// Estados posibles del agente ICE durante el proceso de conectividad.
/// * Inicio: Estado inicial antes de comenzar el proceso ICE.
/// * Running: Estado cuando el agente está realizando connectivity checks.
/// * Completed: Estado cuando se ha encontrado una conexión válida.
/// * Failed: Estado cuando el proceso ICE ha fallado.
/// * Connected: Estado cuando la conexión está establecida y funcionando.
#[derive(Debug, Clone, PartialEq, Eq)]
enum IceState {
    Inicio,
    Running,
    Completed,
    Failed,
    Connected,
}

#[derive(Debug)]
pub struct StateAgent {
    state: IceState,
    controlling: bool,
}

impl StateAgent {
    // Crea un nuevo agente ICE en estado Running
    pub fn new(controlling: bool) -> Self {
        Self {
            state: IceState::Inicio,
            controlling,
        }
    }

    // Pasar de la funcion de arriba a una que valide el estado nuevo con el actual.
    fn change_state_valido(&mut self, new_state: IceState) -> Result<(), StateError> {
        match (&self.state, &new_state) {
            (IceState::Inicio, IceState::Running)
            | (IceState::Running, IceState::Completed)
            | (IceState::Completed, IceState::Connected)
            | (IceState::Running, IceState::Failed)
            | (IceState::Completed, IceState::Failed) => {
                self.state = new_state;
                Ok(())
            }
            _ => Err(StateError::InvalidStateTransition(format!(
                "{:?} -> {:?}",
                self.state, new_state
            ))),
        }
    }

    // Métodos para cambiar el estado del agente ICE, siempre se valida la transición.
    /// Devuelven Ok(()) si la transición a running es válida, Err(StateError) si no lo es.
    pub fn change_running(&mut self) -> Result<(), StateError> {
        self.change_state_valido(IceState::Running)
    }

    /// Devuelven Ok(()) si la transición a completado es válida, Err(StateError) si no lo es.
    pub fn change_completado(&mut self) -> Result<(), StateError> {
        self.change_state_valido(IceState::Completed)
    }

    /// Devuelven Ok(()) si la transición a fallido es válida, Err(StateError) si no lo es.
    pub fn change_fallido(&mut self) -> Result<(), StateError> {
        self.change_state_valido(IceState::Failed)
    }

    /// Devuelven Ok(()) si la transición a conectado es válida, Err(StateError) si no lo es.
    pub fn change_conectado(&mut self) -> Result<(), StateError> {
        self.change_state_valido(IceState::Connected)
    }

    /// Devuelve true or false si el estado es running
    pub fn is_running(&self) -> bool {
        self.state == IceState::Running
    }

    /// Devuelve true or false si el estado es connected
    pub fn is_connected(&self) -> bool {
        self.state == IceState::Connected
    }

    /// Devuelve true or false si el estado es completed
    pub fn is_completed(&self) -> bool {
        self.state == IceState::Completed
    }

    /// Devuelve true or false si el agente es controlling o controlled
    pub fn is_controlling(&self) -> bool {
        self.controlling
    }
}

// -----------------------------------------------------------------------------
// Credenciales ICE
// -----------------------------------------------------------------------------

// Estructura para compartir las credenciales ICE, optimizando el uso de memoria.
#[derive(Debug, Clone)]
pub struct Credenciales {
    pub local_ufrag: String,
    pub local_pwd: String,
    pub remote_ufrag: Option<String>,
    pub remote_pwd: Option<String>,
}

impl Credenciales {
    /// Crea nuevas credenciales ICE.
    pub fn new(local_ufrag: String, local_pwd: String) -> Self {
        Self {
            local_ufrag,
            local_pwd,
            remote_ufrag: None,
            remote_pwd: None,
        }
    }
    /// Carga las credenciales remotas ICE.
    pub fn cargar_credenciales_remotas(&mut self, remote_ufrag: String, remote_pwd: String) {
        self.remote_ufrag = Some(remote_ufrag);
        self.remote_pwd = Some(remote_pwd);
    }
    /// Obtiene las credenciales locales ICE.
    pub fn get_credenciales_locales(&self) -> (&str, &str) {
        (&self.local_ufrag, &self.local_pwd)
    }
    /// Obtiene las credenciales remotas ICE.
    pub fn get_credenciales_remotas(&self) -> Result<(&str, &str), String> {
        match (&self.remote_ufrag, &self.remote_pwd) {
            (Some(ufrag), Some(pwd)) => Ok((ufrag, pwd)),
            _ => Err("Credenciales remotas no están completas".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_agent_transitions() {
        let mut agent = StateAgent::new(true);
        assert_eq!(agent.state, IceState::Inicio);

        assert!(agent.change_running().is_ok());
        assert_eq!(agent.state, IceState::Running);

        assert!(agent.change_completado().is_ok());
        assert_eq!(agent.state, IceState::Completed);

        assert!(agent.change_conectado().is_ok());
        assert_eq!(agent.state, IceState::Connected);
    }

    #[test]
    fn test_states_invalidos() {
        let mut agent = StateAgent::new(true);
        assert!(agent.change_fallido().is_err());
        assert_eq!(agent.state, IceState::Inicio);
        assert!(agent.change_completado().is_err());
        assert_eq!(agent.state, IceState::Inicio);
        assert!(agent.change_conectado().is_err());
        assert_eq!(agent.state, IceState::Inicio);
    }

    #[test]
    fn test_credenciales_new_and_cargar() {
        let mut creds = Credenciales::new("localUfrag".into(), "localPwd".into());
        let (local_ufrag, local_pwd) = creds.get_credenciales_locales();
        assert_eq!(local_ufrag, "localUfrag");
        assert_eq!(local_pwd, "localPwd");

        assert!(creds.get_credenciales_remotas().is_err());

        creds.cargar_credenciales_remotas("remoteUfrag".into(), "remotePwd".into());
        let (remote_ufrag, remote_pwd) = creds.get_credenciales_remotas().unwrap();
        assert_eq!(remote_ufrag, "remoteUfrag");
        assert_eq!(remote_pwd, "remotePwd");
    }
}
