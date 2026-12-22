use openssl::hash::MessageDigest;
use openssl::memcmp;
use openssl::pkcs5::pbkdf2_hmac;
use rand::RngCore;
use std::collections::HashMap;
use std::fs::{File, OpenOptions, read_to_string};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

const PBKDF2_ITERATIONS: usize = 100_000;
const HASH_PREFIX: &str = "pbkdf2$";

fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

fn hash_password(password: &str) -> Result<String, String> {
    let mut salt = [0u8; 16];
    rand::rng().fill_bytes(&mut salt);
    let mut out = [0u8; 32];
    pbkdf2_hmac(
        password.as_bytes(),
        &salt,
        PBKDF2_ITERATIONS,
        MessageDigest::sha256(),
        &mut out,
    )
    .map_err(|e| format!("Error al hashear contraseña: {}", e))?;
    Ok(format!(
        "{}{}${}",
        HASH_PREFIX,
        bytes_to_hex(&salt),
        bytes_to_hex(&out)
    ))
}

fn verify_password(stored: &str, password: &str) -> bool {
    if let Some(rest) = stored.strip_prefix(HASH_PREFIX) {
        let Some((salt_hex, hash_hex)) = rest.split_once('$') else {
            return false;
        };
        let (Some(salt), Some(expected)) = (hex_to_bytes(salt_hex), hex_to_bytes(hash_hex)) else {
            return false;
        };
        if salt.is_empty() || expected.is_empty() {
            return false;
        }
        let mut derived = vec![0u8; expected.len()];
        if pbkdf2_hmac(
            password.as_bytes(),
            &salt,
            PBKDF2_ITERATIONS,
            MessageDigest::sha256(),
            &mut derived,
        )
        .is_err()
        {
            return false;
        }
        derived.len() == expected.len() && memcmp::eq(&derived, &expected)
    } else {
        // Compatibilidad con registros heredados en texto plano en bdd/user_db.txt
        let stored_bytes = stored.as_bytes();
        let password_bytes = password.as_bytes();
        stored_bytes.len() == password_bytes.len() && memcmp::eq(stored_bytes, password_bytes)
    }
}

fn has_forbidden_chars(s: &str) -> bool {
    s.chars().any(|c| c == ':' || c == '\n' || c == '\r' || c.is_control())
}

/// Representa un usuario registrado
#[derive(Debug, Clone)]
pub struct User {
    pub username: String,
    pub password: String,
}

/// Maneja los usuarios registrados
pub struct UserManager {
    pub users: HashMap<String, User>,
    path: String,
}

impl UserManager {
    /// Crea una nueva instancia de UserManager
    pub fn new(path: &str) -> Self {
        let mut manager = Self {
            users: HashMap::new(),
            path: path.to_string(),
        };

        manager.load_from_file();
        manager
    }

    /// Carga usuarios del archivo TXT
    fn load_from_file(&mut self) {
        if !Path::new(&self.path).exists() {
            return;
        }

        let content = read_to_string(&self.path).unwrap_or_default();

        for line in content.lines() {
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((username, password)) = line.split_once(':') {
                self.users.insert(
                    username.to_string(),
                    User {
                        username: username.to_string(),
                        password: password.to_string(),
                    },
                );
            }
        }
    }

    /// Guarda un usuario nuevo en la "BDD" (archivo .txt)
    fn save_user(&self, user: &User) -> Result<(), String> {
        if let Some(parent) = Path::new(&self.path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando directorio de BD: {}", e))?;
        }
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)
            .map_err(|e| format!("Error abriendo archivo de BD: {}", e))?;

        let add_leading_newline = match File::open(&self.path) {
            Ok(mut f) => match f.metadata() {
                Ok(meta) if meta.len() == 0 => false,
                Ok(_) => {
                    if f.seek(SeekFrom::End(-1)).is_ok() {
                        let mut buf = [0u8; 1];
                        if f.read_exact(&mut buf).is_ok() {
                            buf[0] != b'\n'
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                }
                Err(_) => false,
            },
            Err(_) => false,
        };

        if add_leading_newline {
            file.write_all(b"\n")
                .map_err(|e| format!("Error escribiendo salto de línea en BD: {}", e))?;
        }

        let line = format!("{}:{}\n", user.username, user.password);
        file.write_all(line.as_bytes())
            .map_err(|e| format!("Error escribiendo usuario en BD: {}", e))?;
        Ok(())
    }

    /// Registrar un usuario nuevo
    pub fn register(&mut self, username: &str, password: &str) -> Result<(), String> {
        if has_forbidden_chars(username) || has_forbidden_chars(password) {
            return Err("Usuario o contraseña contienen caracteres inválidos".to_string());
        }
        if self.users.contains_key(username) {
            return Err("Usuario ya existente".to_string());
        }

        let hashed = hash_password(password)?;
        let new_user = User {
            username: username.to_string(),
            password: hashed,
        };

        self.save_user(&new_user)?;
        self.users.insert(username.to_string(), new_user);

        Ok(())
    }

    /// Login: valida usuario + contraseña
    pub fn login(&self, username: &str, password: &str) -> Result<User, String> {
        match self.users.get(username) {
            Some(u) if verify_password(&u.password, password) => Ok(u.clone()),
            _ => Err("Credenciales inválidas".into()),
        }
    }

    /// Verifica si un usuario existe
    pub fn user_exists(&self, username: &str) -> bool {
        self.users.contains_key(username)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_db_path() -> String {
        let id: u64 = rand::random();
        std::env::temp_dir()
            .join(format!("projectr_user_db_{}.txt", id))
            .to_string_lossy()
            .to_string()
    }

    fn cleanup_db(path: &str) {
        let _ = fs::remove_file(path);
    }

    #[test]
    fn test_register_ok() {
        let path = temp_db_path();
        cleanup_db(&path);
        let mut manager = UserManager::new(&path);
        let res = manager.register("usuario", "1234");
        assert!(res.is_ok());
        cleanup_db(&path);
    }

    #[test]
    fn test_register_error_existing_user() {
        let path = temp_db_path();
        cleanup_db(&path);
        let mut manager = UserManager::new(&path);
        manager.register("usuario", "1234").unwrap();
        let res = manager.register("usuario", "5678");
        assert!(res.is_err());
        cleanup_db(&path);
    }

    #[test]
    fn test_login_ok() {
        let path = temp_db_path();
        cleanup_db(&path);
        let mut manager = UserManager::new(&path);
        manager.register("usuario", "1234").unwrap();
        let res = manager.login("usuario", "1234");
        assert!(res.is_ok());
        let user = res.unwrap();
        assert_eq!(user.username, "usuario");
        assert!(user.password.starts_with(HASH_PREFIX));
        cleanup_db(&path);
    }

    #[test]
    fn test_login_error_wrong_password() {
        let path = temp_db_path();
        cleanup_db(&path);
        let mut manager = UserManager::new(&path);
        manager.register("usuario", "1234").unwrap();
        let res = manager.login("usuario", "wrong");
        assert!(res.is_err());
        cleanup_db(&path);
    }

    #[test]
    fn test_login_error_user_not_exists() {
        let path = temp_db_path();
        cleanup_db(&path);
        let manager = UserManager::new(&path);
        let res = manager.login("noexiste", "1234");
        assert!(res.is_err());
        cleanup_db(&path);
    }

    #[test]
    fn test_user_exists_true_false() {
        let path = temp_db_path();
        cleanup_db(&path);
        let mut manager = UserManager::new(&path);
        manager.register("usuario", "1234").unwrap();
        assert!(manager.user_exists("usuario"));
        assert!(!manager.user_exists("otro"));
        cleanup_db(&path);
    }

    #[test]
    fn test_rejects_injection_chars() {
        let path = temp_db_path();
        cleanup_db(&path);
        let mut manager = UserManager::new(&path);
        assert!(manager.register("bad:user", "1234").is_err());
        assert!(manager.register("bad\nuser", "1234").is_err());
        assert!(manager.register("gooduser", "bad\npass").is_err());
        cleanup_db(&path);
    }

    #[test]
    fn test_legacy_login_different_length_does_not_panic() {
        let path = temp_db_path();
        cleanup_db(&path);
        fs::write(&path, "legacy_user:secreto\n").unwrap();
        let manager = UserManager::new(&path);
        assert!(manager.login("legacy_user", "123").is_err());
        assert!(
            manager
                .login("legacy_user", "una_contrasena_mucho_mas_larga")
                .is_err()
        );
        assert!(manager.login("legacy_user", "1234567").is_err());
        cleanup_db(&path);
    }

    #[test]
    fn test_legacy_login_ok() {
        let path = temp_db_path();
        cleanup_db(&path);
        fs::write(&path, "legacy_user:secreto\n").unwrap();
        let manager = UserManager::new(&path);
        let res = manager.login("legacy_user", "secreto");
        assert!(res.is_ok());
        assert_eq!(res.unwrap().username, "legacy_user");
        cleanup_db(&path);
    }

    #[test]
    fn test_hex_to_bytes_handles_utf8_and_invalid_inputs() {
        assert_eq!(hex_to_bytes("deadbeef"), Some(vec![0xde, 0xad, 0xbe, 0xef]));
        assert_eq!(hex_to_bytes("aéa"), None);
        assert_eq!(hex_to_bytes("€a"), None);
        assert_eq!(hex_to_bytes("abc"), None);
        assert_eq!(hex_to_bytes("zz"), None);
        assert_eq!(hex_to_bytes("+1"), None);
    }

    #[test]
    fn test_verify_password_malformed_pbkdf2_returns_false() {
        assert!(!verify_password("pbkdf2$$aabb", "1234"));
        assert!(!verify_password("pbkdf2$aabb$", "1234"));
        assert!(!verify_password("pbkdf2$aéa$aabb", "1234"));
        assert!(!verify_password("pbkdf2$sin_separador", "1234"));
    }

    #[test]
    fn test_load_from_file_ignores_comments_and_blank_lines() {
        let path = temp_db_path();
        cleanup_db(&path);
        fs::write(
            &path,
            "\n   \t  \n# comentario:con_dos_puntos\n   # indentado:pass\nalice:1234\n",
        )
        .unwrap();
        let manager = UserManager::new(&path);
        assert_eq!(manager.users.len(), 1);
        assert!(manager.user_exists("alice"));
        assert!(!manager.user_exists("# comentario"));
        assert!(!manager.user_exists("   # indentado"));
        cleanup_db(&path);
    }
}
