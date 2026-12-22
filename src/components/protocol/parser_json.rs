use crate::components::protocol::errors::JsonError;
use std::str;

// Representa cualquier valor JSON válido
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

// Función principal: toma un &str y devuelve un JsonValue.
// Controla que el texto completo sea consumido sin basura extra.
// solo parsea.
pub fn parse_json(entrada: &str) -> Result<JsonValue, JsonError> {
    let mut analizador = Parser::new(entrada);

    let valor = analizador.parse_value()?;
    analizador.saltar_espacios_en_blanco();
    if !analizador.sin_c_por_leer() {
        return Err(JsonError::TrailingData);
    }

    Ok(valor)
}

struct Parser<'a> {
    caracteres: Vec<char>, // Texto convertido en vector de chars
    posicion: usize,       // Índice actual
    depth: usize,          // Profundidad actual de anidamiento
    _fuente: &'a str,      // Texto original (para loguear)
}

const MAX_JSON_DEPTH: usize = 32;

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            caracteres: src.chars().collect(),
            posicion: 0,
            depth: 0,
            _fuente: src,
        }
    }

    fn sin_c_por_leer(&self) -> bool {
        self.posicion >= self.caracteres.len()
    }

    // caracter actual sin avanzarlo.
    fn caract_actual(&self) -> Option<char> {
        self.caracteres.get(self.posicion).copied()
    }

    fn next(&mut self) -> Option<char> {
        if self.sin_c_por_leer() {
            None
        } else {
            let c = self.caracteres[self.posicion];
            self.posicion += 1;
            Some(c)
        }
    }

    // Salta espacios en blanco (JSON permite whitespace).
    fn saltar_espacios_en_blanco(&mut self) {
        while let Some(c) = self.caract_actual() {
            if c == ' ' || c == '\n' || c == '\t' || c == '\r' {
                self.posicion += 1;
            } else {
                break;
            }
        }
    }

    // machea cualquier valor JSON:
    fn parse_value(&mut self) -> Result<JsonValue, JsonError> {
        self.saltar_espacios_en_blanco();
        let c = self.caract_actual().ok_or(JsonError::UnexpectedEnd)?;

        match c {
            'n' => self.parse_null(),
            't' | 'f' => self.parse_bool(),
            '"' => self.parse_string().map(JsonValue::String),
            '{' => self.parse_object(),
            '[' => self.parse_array(),
            '-' | '0'..='9' => self.parsea_numero(),
            other => Err(JsonError::UnexpectedChar(other)),
        }
    }

    fn parse_null(&mut self) -> Result<JsonValue, JsonError> {
        let esperado = ['n', 'u', 'l', 'l'];
        for e in &esperado {
            match self.next() {
                Some(c) if c == *e => {}
                Some(c) => return Err(JsonError::UnexpectedChar(c)),
                None => return Err(JsonError::UnexpectedEnd),
            }
        }
        Ok(JsonValue::Null)
    }

    fn parse_bool(&mut self) -> Result<JsonValue, JsonError> {
        match self.caract_actual() {
            Some('t') => {
                let esperado = ['t', 'r', 'u', 'e'];
                for e in &esperado {
                    match self.next() {
                        Some(c) if c == *e => {}
                        Some(c) => return Err(JsonError::UnexpectedChar(c)),
                        None => return Err(JsonError::UnexpectedEnd),
                    }
                }
                Ok(JsonValue::Bool(true))
            }
            Some('f') => {
                let esperado = ['f', 'a', 'l', 's', 'e'];
                for e in &esperado {
                    match self.next() {
                        Some(c) if c == *e => {}
                        Some(c) => return Err(JsonError::UnexpectedChar(c)),
                        None => return Err(JsonError::UnexpectedEnd),
                    }
                }
                Ok(JsonValue::Bool(false))
            }
            Some(c) => Err(JsonError::UnexpectedChar(c)),
            None => Err(JsonError::UnexpectedEnd),
        }
    }

    fn parsea_numero(&mut self) -> Result<JsonValue, JsonError> {
        let inicio = self.posicion;

        // signo opcional
        if let Some('-') = self.caract_actual() {
            self.next();
        }

        // parte entera
        match self.caract_actual() {
            Some('0') => {
                self.next();
            }
            Some('1'..='9') => {
                self.next();
                while matches!(self.caract_actual(), Some('0'..='9')) {
                    self.next();
                }
            }
            Some(c) => return Err(JsonError::UnexpectedChar(c)),
            None => return Err(JsonError::UnexpectedEnd),
        }

        // decimal
        if let Some('.') = self.caract_actual() {
            self.next();
            match self.caract_actual() {
                Some('0'..='9') => {
                    self.next();
                    while matches!(self.caract_actual(), Some('0'..='9')) {
                        self.next();
                    }
                }
                Some(c) => return Err(JsonError::UnexpectedChar(c)),
                None => return Err(JsonError::UnexpectedEnd),
            }
        }

        // exponente
        if let Some('e') | Some('E') = self.caract_actual() {
            self.next();
            if let Some('+' | '-') = self.caract_actual() {
                self.next();
            }
            match self.caract_actual() {
                Some('0'..='9') => {
                    self.next();
                    while matches!(self.caract_actual(), Some('0'..='9')) {
                        self.next();
                    }
                }
                Some(c) => return Err(JsonError::UnexpectedChar(c)),
                None => return Err(JsonError::UnexpectedEnd),
            }
        }

        // convertir texto → número
        let s: String = self.caracteres[inicio..self.posicion].iter().collect();
        let n: f64 = s.parse().map_err(|_| JsonError::InvalidNumber(s.clone()))?;

        Ok(JsonValue::Number(n))
    }

    // Parsea una string JSON, con manejo de escapes básicos.
    fn parse_string(&mut self) -> Result<String, JsonError> {
        // Debe empezar con "
        match self.next() {
            Some('"') => {}
            Some(c) => return Err(JsonError::UnexpectedChar(c)),
            None => return Err(JsonError::UnexpectedEnd),
        }

        let mut resultado = String::new();

        while let Some(c) = self.next() {
            match c {
                '"' => return Ok(resultado), // fin de string
                '\\' => {
                    // escape: \n, \t, \", etc.
                    let esc = self.next().ok_or(JsonError::UnexpectedEnd)?;
                    let real = match esc {
                        '"' => '"',
                        '\\' => '\\',
                        '/' => '/',
                        'b' => '\u{0008}',
                        'f' => '\u{000C}',
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        // no implementamos \uXXXX (unicode)
                        otro => return Err(JsonError::UnexpectedChar(otro)),
                    };
                    resultado.push(real);
                }
                otro => resultado.push(otro),
            }
        }

        Err(JsonError::UnexpectedEnd)
    }

    fn parse_array(&mut self) -> Result<JsonValue, JsonError> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(JsonError::InvalidLiteral("max depth exceeded".to_string()));
        }
        self.depth += 1;
        let res = self.parse_array_inner();
        self.depth -= 1;
        res
    }

    fn parse_array_inner(&mut self) -> Result<JsonValue, JsonError> {
        match self.next() {
            Some('[') => {}
            Some(c) => return Err(JsonError::UnexpectedChar(c)),
            None => return Err(JsonError::UnexpectedEnd),
        }

        let mut valores = Vec::new();
        self.saltar_espacios_en_blanco();

        //  vacío
        if let Some(']') = self.caract_actual() {
            self.next();
            return Ok(JsonValue::Array(valores));
        }

        // valores dentro
        loop {
            let v = self.parse_value()?;
            valores.push(v);

            self.saltar_espacios_en_blanco();
            match self.caract_actual() {
                Some(',') => {
                    self.next();
                    self.saltar_espacios_en_blanco();
                }
                Some(']') => {
                    self.next();
                    break;
                }
                Some(_) => return Err(JsonError::ExpectedCommaOrEnd),
                None => return Err(JsonError::UnexpectedEnd),
            }
        }

        Ok(JsonValue::Array(valores))
    }

    // Parsea un objeto
    fn parse_object(&mut self) -> Result<JsonValue, JsonError> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(JsonError::InvalidLiteral("max depth exceeded".to_string()));
        }
        self.depth += 1;
        let res = self.parse_object_inner();
        self.depth -= 1;
        res
    }

    fn parse_object_inner(&mut self) -> Result<JsonValue, JsonError> {
        match self.next() {
            Some('{') => {}
            Some(c) => return Err(JsonError::UnexpectedChar(c)),
            None => return Err(JsonError::UnexpectedEnd),
        }

        let mut pares = Vec::new();
        self.saltar_espacios_en_blanco();

        //  vacío
        if let Some('}') = self.caract_actual() {
            self.next();
            return Ok(JsonValue::Object(pares));
        }

        //  clave-valor
        loop {
            self.saltar_espacios_en_blanco();

            // clave si o si  string
            let clave = match self.caract_actual() {
                Some('"') => self.parse_string()?,
                _ => return Err(JsonError::ExpectedStringKey),
            };

            self.saltar_espacios_en_blanco();
            match self.next() {
                Some(':') => {}
                Some(_) => return Err(JsonError::ExpectedColon),
                None => return Err(JsonError::UnexpectedEnd),
            }

            // valor de la clave
            let valor = self.parse_value()?;
            pares.push((clave, valor));

            self.saltar_espacios_en_blanco();
            match self.caract_actual() {
                Some(',') => {
                    self.next();
                    self.saltar_espacios_en_blanco();
                }
                Some('}') => {
                    self.next();
                    break;
                }
                Some(_) => return Err(JsonError::ExpectedCommaOrEnd),
                None => return Err(JsonError::UnexpectedEnd),
            }
        }

        Ok(JsonValue::Object(pares))
    }
}

pub fn get_string_field(fields: &Vec<(String, JsonValue)>, key: &str) -> Result<String, String> {
    for (field_key, value) in fields {
        if field_key == key {
            if let JsonValue::String(s) = value {
                return Ok(s.clone());
            } else {
                return Err(format!("El campo '{}' no es un string", key));
            }
        }
    }
    Err(format!("Falta el campo obligatorio '{}'", key))
}

pub fn get_bool_field(fields: &Vec<(String, JsonValue)>, key: &str) -> Result<bool, String> {
    for (field_key, value) in fields {
        if field_key == key {
            if let JsonValue::Bool(b) = value {
                return Ok(*b);
            } else {
                return Err(format!("El campo '{}' no es un booleano", key));
            }
        }
    }
    Err(format!("Falta el campo obligatorio '{}'", key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_null_ok() {
        let v = parse_json("null").unwrap();
        assert_eq!(v, JsonValue::Null);
    }

    #[test]
    fn parse_bool_ok() {
        assert_eq!(parse_json("true").unwrap(), JsonValue::Bool(true));
        assert_eq!(parse_json("false").unwrap(), JsonValue::Bool(false));
    }

    #[test]
    fn parsea_numero_ok() {
        assert_eq!(parse_json("123").unwrap(), JsonValue::Number(123.0));
        assert_eq!(parse_json("-4.5").unwrap(), JsonValue::Number(-4.5));
    }

    #[test]
    fn parse_string_ok() {
        assert_eq!(
            parse_json("\"hola\"").unwrap(),
            JsonValue::String("hola".to_string())
        );
    }

    #[test]
    fn parse_array_ok() {
        let v = parse_json("[1, 2, 3]").unwrap();
        assert_eq!(
            v,
            JsonValue::Array(vec![
                JsonValue::Number(1.0),
                JsonValue::Number(2.0),
                JsonValue::Number(3.0),
            ])
        );
    }

    #[test]
    fn parse_object_ok() {
        let v = parse_json("{\"a\": 1, \"b\": true}").unwrap();
        assert_eq!(
            v,
            JsonValue::Object(vec![
                ("a".to_string(), JsonValue::Number(1.0)),
                ("b".to_string(), JsonValue::Bool(true)),
            ])
        );
    }

    #[test]
    fn parse_login_like_message_ok() {
        let json = r#"
        {
          "header": { "type": "LOGIN" },
          "body": {
            "username": "user1",
            "password": "123"
          }
        }
        "#;

        let v = parse_json(json).unwrap();

        match v {
            JsonValue::Object(pares) => {
                // buscamos header y body
                assert!(pares.iter().any(|(k, _)| k == "header"));
                assert!(pares.iter().any(|(k, _)| k == "body"));
            }
            _ => panic!("Se esperaba un objeto en el root"),
        }
    }

    #[test]
    fn parse_rejects_excessive_nesting_depth() {
        let deep = format!("{}{}", "[".repeat(64), "]".repeat(64));
        assert!(parse_json(&deep).is_err());
    }
}
