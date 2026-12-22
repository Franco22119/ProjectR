use crate::server::state::user_manager::UserManager;

pub struct CallFeature;

impl CallFeature {
    /// Maneja la solicitud de llamada entre usuarios
    pub fn call_request(
        user_manager: &UserManager,
        from: &str,
        to: &str,
    ) -> Result<String, String> {
        if !user_manager.user_exists(to) {
            return Err("El usuario destino no existe".into());
        }

        Ok(format!("{} quiere llamar a {}", from, to))
    }

    /// Maneja la respuesta a una solicitud de llamada
    pub fn call_response(
        user_manager: &UserManager,
        from: &str,
        to: &str,
        accepted: bool,
    ) -> Result<String, String> {
        if !user_manager.user_exists(to) {
            return Err("El usuario destino no existe".into());
        }

        if accepted {
            Ok(format!("{} aceptó la llamada de {}", from, to))
        } else {
            Ok(format!("{} rechazó la llamada de {}", from, to))
        }
    }

    /// Maneja el fin de una llamada entre usuarios
    pub fn call_end(user_manager: &UserManager, from: &str, to: &str) -> Result<String, String> {
        if !user_manager.user_exists(to) {
            return Err("El usuario destino no existe".into());
        }

        Ok(format!("{} finalizó la llamada con {}", from, to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::state::user_manager::UserManager;

    fn setup_manager() -> UserManager {
        let id: u64 = rand::random();
        let path = std::env::temp_dir()
            .join(format!("projectr_calls_test_{}.txt", id))
            .to_string_lossy()
            .to_string();
        let mut manager = UserManager::new(&path);
        let _ = manager.register("destino", "1234");
        manager
    }

    #[test]
    fn test_call_request_ok() {
        let manager = setup_manager();
        let res = CallFeature::call_request(&manager, "origen", "destino");
        assert_eq!(res.unwrap(), "origen quiere llamar a destino");
    }

    #[test]
    fn test_call_request_error_user_not_exists() {
        let manager = setup_manager();
        let res = CallFeature::call_request(&manager, "origen", "noexiste");
        assert!(res.is_err());
    }

    #[test]
    fn test_call_response_ok_accepted() {
        let manager = setup_manager();
        let res = CallFeature::call_response(&manager, "origen", "destino", true);
        assert_eq!(res.unwrap(), "origen aceptó la llamada de destino");
    }

    #[test]
    fn test_call_response_ok_rejected() {
        let manager = setup_manager();
        let res = CallFeature::call_response(&manager, "origen", "destino", false);
        assert_eq!(res.unwrap(), "origen rechazó la llamada de destino");
    }

    #[test]
    fn test_call_response_error_user_not_exists() {
        let manager = setup_manager();
        let res = CallFeature::call_response(&manager, "origen", "noexiste", true);
        assert!(res.is_err());
    }

    #[test]
    fn test_call_end_ok() {
        let manager = setup_manager();
        let res = CallFeature::call_end(&manager, "origen", "destino");
        assert_eq!(res.unwrap(), "origen finalizó la llamada con destino");
    }

    #[test]
    fn test_call_end_error_user_not_exists() {
        let manager = setup_manager();
        let res = CallFeature::call_end(&manager, "origen", "noexiste");
        assert!(res.is_err());
    }
}
