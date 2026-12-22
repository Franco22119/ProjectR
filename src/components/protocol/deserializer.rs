use std::str;

use crate::components::protocol::errors::ProtocoloError;
use crate::components::protocol::message::{Header, Message, MsgType, StatusCode};
use crate::components::protocol::parser_json::{JsonValue, parse_json};

/// Convierte bytes a Message.
///
/// 1. bytes → &str (UTF-8)
/// 2. &str → JsonValue (parser JSON propio)
/// 3. JsonValue → Message (header + body)
pub fn bytes_a_mensaje(bytes: &[u8]) -> Result<Message, ProtocoloError> {
    let texto = str::from_utf8(bytes)?;
    let json = parse_json(texto).map_err(|e| ProtocoloError::ParserError(e.to_string()))?;
    json_a_mensaje(json)
}

fn json_a_mensaje(raiz: JsonValue) -> Result<Message, ProtocoloError> {
    let pares = match raiz {
        JsonValue::Object(pares) => pares,
        _ => return Err(ProtocoloError::FormatoInvalido("root debe ser un objeto")),
    };

    let header_val =
        obtener_campo(&pares, "header").ok_or(ProtocoloError::FormatoInvalido("falta 'header'"))?;
    let body_val =
        obtener_campo(&pares, "body").ok_or(ProtocoloError::FormatoInvalido("falta 'body'"))?;

    let header = parsear_header(header_val)?;
    let body = body_val.clone(); // dejamos como JsonValue genérico

    Ok(Message { header, body })
}

fn parsear_header(valor: &JsonValue) -> Result<Header, ProtocoloError> {
    let pares = match valor {
        JsonValue::Object(pares) => pares,
        _ => return Err(ProtocoloError::FormatoInvalido("header debe ser objeto")),
    };

    let tipo_val =
        obtener_campo(pares, "type").ok_or(ProtocoloError::FormatoInvalido("falta header.type"))?;

    let tipo_str = match tipo_val {
        JsonValue::String(s) => s.as_str(),
        _ => {
            return Err(ProtocoloError::FormatoInvalido(
                "header.type debe ser string",
            ));
        }
    };

    let msg_type = MsgType::from_s(tipo_str)
        .ok_or_else(|| ProtocoloError::TipoDesconocido(tipo_str.to_string()))?;

    let status = match obtener_campo(pares, "status") {
        None => None,
        Some(JsonValue::Number(n)) => Some(*n as StatusCode),
        Some(_) => {
            return Err(ProtocoloError::FormatoInvalido(
                "header.status debe ser número",
            ));
        }
    };

    Ok(Header { msg_type, status })
}

/// Busca un campo por nombre dentro del Json
fn obtener_campo<'a>(objeto: &'a [(String, JsonValue)], nombre: &str) -> Option<&'a JsonValue> {
    objeto.iter().find(|(k, _)| k == nombre).map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::protocol::message::MsgType;

    #[test]
    fn login_bytes_a_mensaje_ok() {
        let json_bytes = br#"
        {
          "header": { "type": "LOGIN" },
          "body": {
            "username": "user1",
            "password": "123"
          }
        }
        "#;

        let mensaje = bytes_a_mensaje(json_bytes).expect("no debería fallar");

        println!("Mensaje parseado:\n{:#?}", mensaje);

        assert_eq!(mensaje.header.msg_type, MsgType::Login);
        assert_eq!(mensaje.header.status, None);

        // body debe contener username/password
        match mensaje.body {
            JsonValue::Object(ref pares) => {
                assert!(pares.iter().any(|(k, _)| k == "username"));
                assert!(pares.iter().any(|(k, _)| k == "password"));
            }
            _ => panic!("body debería ser un objeto"),
        }
    }
    #[test]
    fn register_bytes_a_mensaje_ok() {
        let json_bytes = br#"
        {
        "header": { "type": "REGISTER" },
        "body": {
            "username": "user1",
            "password": "123"
        }
        }
        "#;

        let mensaje = bytes_a_mensaje(json_bytes).expect("no debería fallar");

        assert_eq!(mensaje.header.msg_type, MsgType::Register);
        assert_eq!(mensaje.header.status, None);

        match mensaje.body {
            JsonValue::Object(ref pares) => {
                assert!(pares.iter().any(|(k, _)| k == "username"));
                assert!(pares.iter().any(|(k, _)| k == "password"));
            }
            _ => panic!("body debería ser un objeto"),
        }
    }
    #[test]
    fn login_response_200_bytes_a_mensaje_ok() {
        let json_bytes = br#"
        {
        "header": { "type": "LOGIN_RESPONSE", "status": 200 },
        "body": { "message": "Bienvenido user1" }
        }
        "#;

        let mensaje = bytes_a_mensaje(json_bytes).expect("no debería fallar");

        assert_eq!(mensaje.header.msg_type, MsgType::LoginResponse);
        assert_eq!(mensaje.header.status, Some(200));

        match mensaje.body {
            JsonValue::Object(ref pares) => {
                assert!(pares.iter().any(|(k, _)| k == "message"));
            }
            _ => panic!("body debería ser un objeto"),
        }
    }

    #[test]
    fn list_users_response_bytes_a_mensaje_ok() {
        let json_bytes = br#"
        {
        "header": { "type": "LIST_USERS_RESPONSE", "status": 200 },
        "body": {
            "users": [
            { "username": "user1", "online": false },
            { "username": "user2", "online": true }
            ]
        }
        }
        "#;

        let mensaje = bytes_a_mensaje(json_bytes).expect("no debería fallar");

        assert_eq!(mensaje.header.msg_type, MsgType::ListUsersResponse);
        assert_eq!(mensaje.header.status, Some(200));

        // body.users debería ser un array
        match mensaje.body {
            JsonValue::Object(ref pares) => {
                let users_val = pares
                    .iter()
                    .find(|(k, _)| k == "users")
                    .map(|(_, v)| v)
                    .expect("falta campo 'users'");

                match users_val {
                    JsonValue::Array(lista) => {
                        assert!(!lista.is_empty());
                    }
                    _ => panic!("'users' debería ser un array"),
                }
            }
            _ => panic!("body debería ser un objeto"),
        }
    }
}
