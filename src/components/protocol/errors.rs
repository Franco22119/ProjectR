use std::fmt;
use std::str;

/// Errores posibles
#[derive(Debug)]
pub enum ProtocoloError {
    Utf8(str::Utf8Error),
    Json(JsonError),
    FormatoInvalido(&'static str),
    TipoDesconocido(String),
    ParserError(String),
}

impl fmt::Display for ProtocoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocoloError::Utf8(e) => write!(f, "Error de UTF-8: {}", e),
            ProtocoloError::Json(e) => write!(f, "Error de JSON: {}", e),
            ProtocoloError::FormatoInvalido(msg) => write!(f, "Formato inválido: {}", msg),
            ProtocoloError::TipoDesconocido(tipo) => write!(f, "Tipo desconocido: {}", tipo),
            ProtocoloError::ParserError(msg) => write!(f, "Error de parser: {}", msg),
        }
    }
}

impl From<str::Utf8Error> for ProtocoloError {
    fn from(e: str::Utf8Error) -> Self {
        ProtocoloError::Utf8(e)
    }
}

impl From<JsonError> for ProtocoloError {
    fn from(e: JsonError) -> Self {
        ProtocoloError::Json(e)
    }
}

// Errores posibles
#[derive(Debug, Clone, PartialEq)]
pub enum JsonError {
    UnexpectedEnd,
    UnexpectedChar(char),
    InvalidNumber(String),
    InvalidLiteral(String),
    ExpectedColon,      // falta :
    ExpectedCommaOrEnd, // Falta ',' o cierre de '}' o ']'
    ExpectedStringKey,  // clave no es string
    TrailingData,       // Hay datos después del JSON válido
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JsonError::UnexpectedEnd => write!(f, "Fin inesperado del JSON"),
            JsonError::UnexpectedChar(c) => write!(f, "Carácter inesperado en JSON: '{}'", c),
            JsonError::InvalidNumber(s) => write!(f, "Número inválido en JSON: '{}'", s),
            JsonError::InvalidLiteral(s) => write!(f, "Literal inválido en JSON: '{}'", s),
            JsonError::ExpectedColon => write!(f, "Se esperaba ':' en JSON"),
            JsonError::ExpectedCommaOrEnd => {
                write!(f, "Se esperaba ',' o fin de estructura en JSON")
            }
            JsonError::ExpectedStringKey => write!(f, "Se esperaba clave string en objeto JSON"),
            JsonError::TrailingData => write!(f, "Datos adicionales después del JSON válido"),
        }
    }
}
