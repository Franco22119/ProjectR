use crate::components::protocol::parser_json::JsonValue;
pub type StatusCode = u16;

/// Tipos de mensaje posibles
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgType {
    // User
    Login,
    Logout,
    Register,
    ListUsers,
    CallRequest,
    CallResponse,
    CallEnd,
    SdpOffer,
    SdpAnswer,
    // Server
    LoginResponse,
    LogoutResponse,
    RegisterResponse,
    ListUsersResponse,
    UserStateChanged,
    UserListUpdate,
    CallRequestResponse,
    CallIncoming,
    CallResponseResult,
    CallEndResponse,
    Error,
    DataFile,
    DataFileResponse,
}

impl MsgType {
    ///  enum a su string JSON
    pub fn as_str(&self) -> &'static str {
        use MsgType::*;
        match self {
            Login => "LOGIN",
            Logout => "LOGOUT",
            Register => "REGISTER",
            ListUsers => "LIST_USERS",
            CallRequest => "CALL_REQUEST",
            CallResponse => "CALL_RESPONSE",
            CallEnd => "CALL_END",
            SdpOffer => "SDP_OFFER",
            SdpAnswer => "SDP_ANSWER",

            LoginResponse => "LOGIN_RESPONSE",
            LogoutResponse => "LOGOUT_RESPONSE",
            RegisterResponse => "REGISTER_RESPONSE",
            ListUsersResponse => "LIST_USERS_RESPONSE",
            UserStateChanged => "USER_STATE_CHANGED",
            UserListUpdate => "USER_LIST_UPDATE",
            CallRequestResponse => "CALL_REQUEST_RESPONSE",
            CallIncoming => "CALL_INCOMING",
            CallResponseResult => "CALL_RESPONSE_RESULT",
            CallEndResponse => "CALL_END_RESPONSE",
            Error => "ERROR",
            DataFile => "DATA_FILE",
            DataFileResponse => "DATA_FILE_RESPONSE",
        }
    }

    pub fn from_s(s: &str) -> Option<Self> {
        use MsgType::*;
        Some(match s {
            "LOGIN" => Login,
            "LOGOUT" => Logout,
            "REGISTER" => Register,
            "LIST_USERS" => ListUsers,
            "CALL_REQUEST" => CallRequest,
            "CALL_RESPONSE" => CallResponse,
            "CALL_END" => CallEnd,
            "SDP_OFFER" => SdpOffer,
            "SDP_ANSWER" => SdpAnswer,

            "LOGIN_RESPONSE" => LoginResponse,
            "LOGOUT_RESPONSE" => LogoutResponse,
            "REGISTER_RESPONSE" => RegisterResponse,
            "LIST_USERS_RESPONSE" => ListUsersResponse,
            "USER_STATE_CHANGED" => UserStateChanged,
            "USER_LIST_UPDATE" => UserListUpdate,
            "CALL_REQUEST_RESPONSE" => CallRequestResponse,
            "CALL_INCOMING" => CallIncoming,
            "CALL_RESPONSE_RESULT" => CallResponseResult,
            "CALL_END_RESPONSE" => CallEndResponse,
            "ERROR" => Error,
            "DATA_FILE" => DataFile,
            "DATA_FILE_RESPONSE" => DataFileResponse,
            _ => return None,
        })
    }
}

/// Header del mensaje: tipo + status
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub msg_type: MsgType,
    pub status: Option<StatusCode>, // None para  sin status
}

/// Mensaje completo: header + body
///
/// Ejemplo JSON:
/// {
///   "header": { "type": "LOGIN", "status": 200 },
///   "body": { "username": "user1", "password": "123" }
/// }
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub header: Header,
    pub body: JsonValue, //cuerpo como JSON genérico
}
impl Message {
    /// Crea un mensaje genérico con tipo y body
    pub fn new(msg_type: MsgType, body: JsonValue) -> Self {
        Self {
            header: Header {
                msg_type,
                status: None,
            },
            body,
        }
    }

    /// Crea un mensaje genérico con tipo, status y body (por si lo necesitás para respuestas)
    pub fn with_status(msg_type: MsgType, status: StatusCode, body: JsonValue) -> Self {
        Self {
            header: Header {
                msg_type,
                status: Some(status),
            },
            body,
        }
    }

    // --------------- LOGIN / LOGOUT / REGISTER ---------------

    pub fn login(username: &str, password: &str) -> Self {
        let body = JsonValue::Object(vec![
            (
                "username".to_string(),
                JsonValue::String(username.to_string()),
            ),
            (
                "password".to_string(),
                JsonValue::String(password.to_string()),
            ),
        ]);

        Message::new(MsgType::Login, body)
    }

    pub fn logout() -> Self {
        // En tu protocolo, LOGOUT no lleva body
        Message::new(MsgType::Logout, JsonValue::Object(vec![]))
    }

    pub fn register(username: &str, password: &str) -> Self {
        let body = JsonValue::Object(vec![
            (
                "username".to_string(),
                JsonValue::String(username.to_string()),
            ),
            (
                "password".to_string(),
                JsonValue::String(password.to_string()),
            ),
        ]);

        Message::new(MsgType::Register, body)
    }

    // --------------- LIST_USERS ---------------

    pub fn list_users() -> Self {
        // Sin body según tu diseño
        Message::new(MsgType::ListUsers, JsonValue::Object(vec![]))
    }

    // --------------- CALL_* ---------------

    pub fn call_request(target: &str) -> Self {
        let body = JsonValue::Object(vec![(
            "target".to_string(),
            JsonValue::String(target.to_string()),
        )]);

        Message::new(MsgType::CallRequest, body)
    }

    pub fn call_response(from: &str, accepted: bool) -> Self {
        let body = JsonValue::Object(vec![
            ("from".to_string(), JsonValue::String(from.to_string())),
            ("accepted".to_string(), JsonValue::Bool(accepted)),
        ]);

        Message::new(MsgType::CallResponse, body)
    }

    pub fn call_end(target: &str) -> Self {
        let body = JsonValue::Object(vec![(
            "target".to_string(),
            JsonValue::String(target.to_string()),
        )]);

        Message::new(MsgType::CallEnd, body)
    }

    // --------------- SDP_* ---------------

    pub fn sdp_offer(to: &str, sdp: &str) -> Self {
        let body = JsonValue::Object(vec![
            ("to".to_string(), JsonValue::String(to.to_string())),
            ("sdp".to_string(), JsonValue::String(sdp.to_string())),
        ]);

        Message::new(MsgType::SdpOffer, body)
    }

    pub fn sdp_answer(to: &str, sdp: &str) -> Self {
        let body = JsonValue::Object(vec![
            ("to".to_string(), JsonValue::String(to.to_string())),
            ("sdp".to_string(), JsonValue::String(sdp.to_string())),
        ]);

        Message::new(MsgType::SdpAnswer, body)
    }

    // --------------- DATA_FILE / DATA_FILE_RESPONSE ---------------

    pub fn data_file(to: &str, filename: &str, size: usize) -> Self {
        let body = JsonValue::Object(vec![
            (
                "filename".to_string(),
                JsonValue::String(filename.to_string()),
            ),
            ("filesize".to_string(), JsonValue::String(size.to_string())),
            ("to".to_string(), JsonValue::String(to.to_string())),
        ]);

        Message::new(MsgType::DataFile, body)
    }

    pub fn data_file_response(from: &str, accepted: bool) -> Self {
        let body = JsonValue::Object(vec![
            ("to".to_string(), JsonValue::String(from.to_string())),
            ("accepted".to_string(), JsonValue::Bool(accepted)),
        ]);

        Message::new(MsgType::DataFileResponse, body)
    }
}
