use crate::server::state::user_manager::UserManager;

pub struct AuthFeature;

impl AuthFeature {
    /// Maneja el registro de un nuevo usuario
    pub fn register(
        user_manager: &mut UserManager,
        username: &str,
        password: &str,
    ) -> Result<String, String> {
        if username.trim().is_empty() {
            return Err("El nombre de usuario no puede estar vacío".into());
        }
        if username
            .chars()
            .any(|c| c == ':' || c == '\n' || c == '\r' || c.is_control())
            || password
                .chars()
                .any(|c| c == ':' || c == '\n' || c == '\r' || c.is_control())
        {
            return Err("Usuario o contraseña contienen caracteres no permitidos".into());
        }

        if password.trim().len() < 4 {
            return Err("La contraseña debe tener al menos 4 caracteres".into());
        }

        user_manager
            .register(username, password)
            .map(|_| "Registro exitoso".into())
    }

    /// Maneja el inicio de sesión de un usuario existente
    pub fn login(
        user_manager: &mut UserManager,
        username: &str,
        password: &str,
    ) -> Result<String, String> {
        if username.is_empty() || password.is_empty() {
            return Err("Usuario o contraseña vacíos".into());
        }

        user_manager
            .login(username, password)
            .map(|_| "Login exitoso".into())
    }

    /// Maneja el cierre de sesión de un usuario
    pub fn logout(user_manager: &UserManager, username: &str) -> Result<String, String> {
        if !user_manager.user_exists(username) {
            return Err("El usuario no existe".into());
        }

        Ok("Logout exitoso".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::state::user_manager::UserManager;
    use rand::{Rng, distr::Alphanumeric};

    fn setup_manager() -> UserManager {
        let id: u64 = rand::random();
        let path = std::env::temp_dir()
            .join(format!("projectr_auth_test_{}.txt", id))
            .to_string_lossy()
            .to_string();
        UserManager::new(&path)
    }

    #[test]
    fn test_register_ok() {
        let mut manager = setup_manager();
        // Generarlo aleatorio con el crate rand
        let username: String = rand::rng()
            .sample_iter(Alphanumeric)
            .take(10)
            .map(char::from)
            .collect();
        let password = "1234";
        let res = AuthFeature::register(&mut manager, &username, password);
        assert_eq!(res.unwrap(), "Registro exitoso");
    }

    #[test]
    fn test_register_error_empty_username() {
        let mut manager = setup_manager();
        let res = AuthFeature::register(&mut manager, "", "1234");
        assert!(res.is_err());
    }

    #[test]
    fn test_register_error_short_password() {
        let mut manager = setup_manager();
        let res = AuthFeature::register(&mut manager, "usuario", "12");
        assert!(res.is_err());
    }

    #[test]
    fn test_login_ok() {
        let mut manager = setup_manager();
        let _ = AuthFeature::register(&mut manager, "usuario", "1234");
        let res = AuthFeature::login(&mut manager, "usuario", "1234");
        assert_eq!(res.unwrap(), "Login exitoso");
    }

    #[test]
    fn test_login_error_empty_fields() {
        let mut manager = setup_manager();
        let res = AuthFeature::login(&mut manager, "", "");
        assert!(res.is_err());
    }

    #[test]
    fn test_login_error_wrong_password() {
        let mut manager = setup_manager();
        let _ = AuthFeature::register(&mut manager, "usuario", "1234");
        let res = AuthFeature::login(&mut manager, "usuario", "wrong");
        assert!(res.is_err());
    }

    #[test]
    fn test_logout_ok() {
        let mut manager = setup_manager();
        let _ = AuthFeature::register(&mut manager, "usuario", "1234");
        let res = AuthFeature::logout(&manager, "usuario");
        assert_eq!(res.unwrap(), "Logout exitoso");
    }

    #[test]
    fn test_logout_error_user_not_exists() {
        let manager = setup_manager();
        let res = AuthFeature::logout(&manager, "noexiste");
        assert!(res.is_err());
    }
}
