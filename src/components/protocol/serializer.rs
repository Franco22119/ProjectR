use crate::components::protocol::message::Message;
use crate::components::protocol::parser_json::JsonValue;

/// Convierte un `Message`
/// a un `Vec<u8>` listo
/// Proceso:
/// 1. Message → JsonValue
/// 2. JsonValue → String (JSON)
/// 3. String → bytes con newline al final
pub fn mensaje_a_bytes(mensaje: &Message) -> String {
    let json = mensaje_a_json(mensaje);
    let texto = json_a_string(&json);
    format!("{}\n", texto)
}

/// Convierte un `Message` a un `JsonValue`
/// {
///   "header": { "type": "  ", "status":   ? },
///   "body":   { lo que tenga el body }
/// }
fn mensaje_a_json(mensaje: &Message) -> JsonValue {
    // armamos el  header
    let mut campos_header = Vec::new();

    // header.type
    let tipo_str = mensaje.header.msg_type.as_str().to_string();
    campos_header.push(("type".to_string(), JsonValue::String(tipo_str)));

    // header.status
    if let Some(status) = mensaje.header.status {
        campos_header.push(("status".to_string(), JsonValue::Number(status as f64)));
    }

    let header_json = JsonValue::Object(campos_header);

    // lo clonamos
    let body_json = mensaje.body.clone();

    // objeto raíz con header y body
    JsonValue::Object(vec![
        ("header".to_string(), header_json),
        ("body".to_string(), body_json),
    ])
}

///  un `JsonValue` a un String con formato JSON válido.
fn json_a_string(valor: &JsonValue) -> String {
    match valor {
        JsonValue::Null => "null".to_string(),
        JsonValue::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        JsonValue::Number(n) => {
            if n.is_finite() {
                n.to_string()
            } else {
                "null".to_string()
            }
        }
        JsonValue::String(s) => {
            format!("\"{}\"", escapar_string_json(s))
        }
        JsonValue::Array(valores) => {
            let mut partes = Vec::new();
            for v in valores {
                partes.push(json_a_string(v));
            }
            format!("[{}]", partes.join(","))
        }
        JsonValue::Object(pares) => {
            let mut partes = Vec::new();
            for (clave, valor) in pares {
                let clave_escapada = escapar_string_json(clave);
                let valor_str = json_a_string(valor);
                partes.push(format!("\"{}\":{}", clave_escapada, valor_str));
            }
            format!("{{{}}}", partes.join(","))
        }
    }
}

/// Escapa una string para que sea válida en JSON:
/// - comillas dobles → \"
/// - slash      → \\
/// - salto de línea → \n
/// - tab            → \t
fn escapar_string_json(s: &str) -> String {
    let mut resultado = String::new();
    for c in s.chars() {
        match c {
            '\"' => resultado.push_str("\\\""),
            '\\' => resultado.push_str("\\\\"),
            '\n' => resultado.push_str("\\n"),
            '\r' => resultado.push_str("\\r"),
            '\t' => resultado.push_str("\\t"),
            '\u{0008}' => resultado.push_str("\\b"),
            '\u{000C}' => resultado.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                // Evitar caracteres de control sin escapar en JSON
                let _ = std::fmt::Write::write_fmt(&mut resultado, format_args!("\\u{:04x}", c as u32));
            }
            otro => resultado.push(otro),
        }
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::protocol::message::{Header, MsgType};
    use crate::components::protocol::parser_json::parse_json;

    #[test]
    fn login_message_a_bytes_y_vuelta() {
        let header = Header {
            msg_type: MsgType::Login,
            status: None,
        };

        let body = JsonValue::Object(vec![
            (
                "username".to_string(),
                JsonValue::String("user1".to_string()),
            ),
            ("password".to_string(), JsonValue::String("123".to_string())),
        ]);

        let mensaje = Message { header, body };

        let bytes = mensaje_a_bytes(&mensaje);
        // let texto = String::from_utf8(bytes.clone()).unwrap();
        println!("JSON generado:\n{}", bytes);

        // Remover el newline al final para parsear
        let bytes_sin_newline = bytes.trim_end();
        let json_parseado = parse_json(bytes_sin_newline).unwrap();

        match json_parseado {
            JsonValue::Object(pares) => {
                assert!(pares.iter().any(|(k, _)| k == "header"));
                assert!(pares.iter().any(|(k, _)| k == "body"));
            }
            _ => panic!("El root debería ser un objeto"),
        }
    }
}
