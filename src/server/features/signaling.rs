use crate::server::state::user_manager::UserManager;

pub struct SignalingFeature;

impl SignalingFeature {
    /// Maneja la oferta SDP enviada de un usuario a otro
    pub fn sdp_offer(
        user_manager: &UserManager,
        from: &str,
        to: &str,
        offer: &str,
    ) -> Result<String, String> {
        if !user_manager.user_exists(to) {
            return Err("Usuario destino no existe".into());
        }

        Ok(format!("SDP Offer de {} a {}: {}", from, to, offer))
    }

    /// Maneja la respuesta SDP enviada de un usuario a otro
    pub fn sdp_answer(
        user_manager: &UserManager,
        from: &str,
        to: &str,
        answer: &str,
    ) -> Result<String, String> {
        if !user_manager.user_exists(to) {
            return Err("Usuario destino no existe".into());
        }

        Ok(format!("SDP Answer de {} a {}: {}", from, to, answer))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::state::user_manager::UserManager;

    fn setup_manager() -> UserManager {
        let id: u64 = rand::random();
        let path = std::env::temp_dir()
            .join(format!("projectr_sig_test_{}.txt", id))
            .to_string_lossy()
            .to_string();
        let mut manager = UserManager::new(&path);
        let _ = manager.register("destino", "1234");
        manager
    }

    #[test]
    fn test_sdp_offer_ok() {
        let manager = setup_manager();
        let res = SignalingFeature::sdp_offer(&manager, "origen", "destino", "ofertaSDP");
        assert_eq!(res.unwrap(), "SDP Offer de origen a destino: ofertaSDP");
    }

    #[test]
    fn test_sdp_offer_error_user_not_exists() {
        let manager = setup_manager();
        let res = SignalingFeature::sdp_offer(&manager, "origen", "noexiste", "ofertaSDP");
        assert!(res.is_err());
    }

    #[test]
    fn test_sdp_answer_ok() {
        let manager = setup_manager();
        let res = SignalingFeature::sdp_answer(&manager, "origen", "destino", "respuestaSDP");
        assert_eq!(res.unwrap(), "SDP Answer de origen a destino: respuestaSDP");
    }

    #[test]
    fn test_sdp_answer_error_user_not_exists() {
        let manager = setup_manager();
        let res = SignalingFeature::sdp_answer(&manager, "origen", "noexiste", "respuestaSDP");
        assert!(res.is_err());
    }
}
