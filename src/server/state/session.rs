use crate::components::protocol::message::{Header, Message, MsgType};
use crate::components::protocol::parser_json::JsonValue;
use crate::components::protocol::serializer::mensaje_a_bytes;
use crate::server::servidor::errors::ConnectionError;
use std::collections::HashMap;
use std::sync::mpsc::Sender;

/// Representa un usuario conectado en una sesión
#[derive(Debug)]
pub struct SessionUser {
    pub username: String,
    pub tx: Sender<Vec<u8>>,
    pub in_call: bool,
    pub pending_call_from: Option<String>,
    pub active_peer: Option<String>,
}

/// Maneja las sesiones de usuarios conectados
pub struct SessionManager {
    pub active_users: HashMap<String, SessionUser>,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    /// Crea una nueva instancia de SessionManager
    pub fn new() -> Self {
        Self {
            active_users: HashMap::new(),
        }
    }

    /// Agregar usuario conectado
    pub fn connect_user(&mut self, username: String, tx: Sender<Vec<u8>>) {
        self.active_users.insert(
            username.clone(),
            SessionUser {
                username,
                tx,
                in_call: false,
                pending_call_from: None,
                active_peer: None,
            },
        );
    }

    /// Eliminar usuario desconectado y notificar a su par si estaba en llamada
    pub fn disconnect_user(&mut self, username: &str) {
        let peer_to_notify = self.active_users.get(username).and_then(|user| {
            user.active_peer
                .clone()
                .or_else(|| user.pending_call_from.clone())
        });
        // Si otro usuario tenía llamada pendiente o activa apuntando a este usuario
        let back_ref_peer = self
            .active_users
            .values()
            .find(|u| {
                u.username != username
                    && (u.active_peer.as_deref() == Some(username)
                        || u.pending_call_from.as_deref() == Some(username))
            })
            .map(|u| u.username.clone());

        self.active_users.remove(username);

        for other in [peer_to_notify, back_ref_peer].into_iter().flatten() {
            if let Some(other_user) = self.active_users.get_mut(&other) {
                if other_user.active_peer.as_deref() == Some(username)
                    || other_user.pending_call_from.as_deref() == Some(username)
                {
                    other_user.in_call = false;
                    other_user.active_peer = None;
                    other_user.pending_call_from = None;
                    let end_msg = Message {
                        header: Header {
                            msg_type: MsgType::CallEndResponse,
                            status: Some(200),
                        },
                        body: JsonValue::Object(vec![
                            ("from".to_string(), JsonValue::String(username.to_string())),
                            (
                                "message".to_string(),
                                JsonValue::String("El usuario se desconectó".to_string()),
                            ),
                        ]),
                    };
                    let _ = other_user
                        .tx
                        .send(mensaje_a_bytes(&end_msg).into_bytes());
                }
            }
        }
    }

    /// Buscar usuario conectado
    pub fn get_user(&self, username: &str) -> Option<&SessionUser> {
        self.active_users.get(username)
    }

    /// Listar usuarios conectados
    pub fn list_connected(&self) -> Vec<&SessionUser> {
        self.active_users.values().collect()
    }

    /// Verificar si un usuario está ocupado (en llamada o con solicitud pendiente)
    pub fn is_user_busy(&self, username: &str) -> bool {
        if let Some(user) = self.get_user(username) {
            user.in_call || user.pending_call_from.is_some()
        } else {
            false
        }
    }

    /// Verificar si un usuario está disponible (opuesto a ocupado)
    pub fn is_user_available(&self, username: &str) -> bool {
        !self.is_user_busy(username)
    }

    /// Marcar usuario como en llamada
    pub fn set_in_call(&mut self, username: &str, in_call: bool) {
        if let Some(user) = self.active_users.get_mut(username) {
            user.in_call = in_call;
        }
    }

    /// Establecer solicitud pendiente para un usuario
    pub fn set_pending_call_from(&mut self, username: &str, from: Option<String>) {
        if let Some(user) = self.active_users.get_mut(username) {
            user.pending_call_from = from;
        }
    }

    /// Establecer el par activo de llamada para un usuario
    pub fn set_active_peer(&mut self, username: &str, peer: Option<String>) {
        if let Some(user) = self.active_users.get_mut(username) {
            user.active_peer = peer;
        }
    }

    /// Verificar si dos usuarios comparten una llamada activa o pendiente
    pub fn are_in_call_together(&self, a: &str, b: &str) -> bool {
        let Some(ua) = self.active_users.get(a) else {
            return false;
        };
        let Some(ub) = self.active_users.get(b) else {
            return false;
        };
        (ua.active_peer.as_deref() == Some(b) && ub.active_peer.as_deref() == Some(a))
            || ua.pending_call_from.as_deref() == Some(b)
            || ub.pending_call_from.as_deref() == Some(a)
    }

    /// Limpiar estado de llamada entre dos usuarios
    pub fn clear_call_pair(&mut self, a: &str, b: &str) {
        if let Some(ua) = self.active_users.get_mut(a) {
            ua.in_call = false;
            if ua.active_peer.as_deref() == Some(b) {
                ua.active_peer = None;
            }
            if ua.pending_call_from.as_deref() == Some(b) {
                ua.pending_call_from = None;
            }
        }
        if let Some(ub) = self.active_users.get_mut(b) {
            ub.in_call = false;
            if ub.active_peer.as_deref() == Some(a) {
                ub.active_peer = None;
            }
            if ub.pending_call_from.as_deref() == Some(a) {
                ub.pending_call_from = None;
            }
        }
    }

    /// Enviar mensaje a un usuario específico
    pub fn send_message_to_user(
        &self,
        username: &str,
        bytes: Vec<u8>,
    ) -> Result<(), ConnectionError> {
        let user = self
            .active_users
            .get(username)
            .ok_or(ConnectionError::ClientDisconnected)?;

        user.tx
            .send(bytes)
            .map_err(|e| ConnectionError::WriteFailed(e.to_string()))
    }

    /// Enviar mensaje genérico a todos los usuarios conectados
    pub fn generic_message(&self, msg: Vec<u8>) -> Result<(), String> {
        for user in self.active_users.values() {
            let _ = user.tx.send(msg.clone());
        }
        Ok(())
    }

    /// Obtener lista de nombres de usuarios conectados
    pub fn get_connected_usernames(&self) -> Vec<String> {
        self.active_users.keys().cloned().collect()
    }

    /// Enviar actualización de lista de usuarios a todos los conectados
    pub fn user_list_update(&self) -> Result<(), String> {
        let mut user_list = Vec::new();
        for username in self.active_users.keys() {
            user_list.push(JsonValue::Object(vec![
                ("username".into(), JsonValue::String(username.clone())),
                (
                    "available".into(),
                    JsonValue::Bool(self.is_user_available(username)),
                ),
            ]));
        }

        let update_msg = Message {
            header: Header {
                msg_type: MsgType::UserListUpdate,
                status: None,
            },
            body: JsonValue::Object(vec![("users".into(), JsonValue::Array(user_list))]),
        };

        let bytes = mensaje_a_bytes(&update_msg).into_bytes();

        self.generic_message(bytes)
    }
}
