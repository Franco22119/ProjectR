// Este modulo contiene toda las funciones y estructuras necesarias para realizar los checks de conectividad ICE
// siguiendo el estandar RFC 5389 STUN principalmente y con añadidos del RFC 8445.

// Librerias externas usadas para HMAC-SHA1
use hmac::{Hmac, Mac};
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

// Solo contemplo el caso de Ipv4 por simplicidad, pero se puede extender a Ipv6.
use std::net::Ipv4Addr;

use crate::components::connecting::errors::StunMessageError;

// --- CONSTANTES Y ESTRUCTURAS STUN --- //

// Constante del magic cookie definido en el RFC 5389.
const STUN_MAGIC_COOKIE: u32 = 0x2112A442;

// Constantes para los tipos conocidos de atributos STUN
const TYPE_USERNAME: u16 = 0x0006; // Tipo de atributo USERNAME. RFC 5389
const TYPE_PRIORITY: u16 = 0x0024; // Tipo de atributo PRIORITY. RFC 8445
const TYPE_MESSAGE_INTEGRITY: u16 = 0x0008; // Tipo de atributo MESSAGE-INTEGRITY. RFC 5389
const TYPE_XOR_MAPPED_ADDRESS: u16 = 0x0020; // Tipo de atributo XOR-MAPPED-ADDRESS. RFC 5389
const TYPE_USE_CANDIDATE: u16 = 0x0025; // Tipo de atributo USE-CANDIDATE. RFC 8445
const IPV4_FAMILY: u8 = 0x01; // Familia de direcciones IPv4. RFC 5389

// Longitudes conocidas/fijas de atributos STUN
const HEADER_LENGTH: usize = 20; // Longitud fija de 20 bytes.
const PRIORITY_LENGTH: usize = 4; // Longitud fija de 4 bytes.
const MESSAGE_INTEGRITY_LENGTH: usize = 20; // Longitud fija de 20 bytes (HMAC-SHA1)
const XOR_MAPPED_ADDRESS_LENGTH: usize = 8; // Longitud fija de 8 bytes (1 byte reserved + 1 byte family + 2 bytes port + 4 bytes IPv4 address)

// Tipos de mensajes STUN definidos en el RFC 5389
const TYPE_BINDING_REQUEST: u16 = 0x0001;
const TYPE_BINDING_RESPONSE: u16 = 0x0101;

/// Enum para representar los tipos de mensajes STUN soportados.
/// Actualmente solo se soportan Binding Request y Binding Response.
/// Se utiliza en el encabezado STUN para identificar el tipo de mensaje.
#[derive(Debug, PartialEq)]
pub enum StunMessageType {
    BindingRequest,
    BindingResponse,
}

/// Estructura que representa el encabezado (header) de un mensaje STUN.
/// Contiene el tipo de mensaje, longitud, magic cookie y transaction ID.
/// Se utiliza en los mensajes STUN de binding request y binding response.
#[derive(Debug, PartialEq)]
pub struct StunHeader {
    msg_type: StunMessageType, // Tipo de mensaje.
    length: u16,               // Longitud del mensaje, sin contar el encabezado (header)
    magic_cookie: u32,         // Valor fijo 0x2112A442
    transaction_id: [u8; 12],  // Identificador aleatorio de 96 bits
}

/// Estructura para representar un binding request STUN
/// Contiene el encabezado STUN y los atributos necesarios para el binding request.
/// Se utiliza para enviar solicitudes de binding al otro peer en ICE.
#[derive(Debug, PartialEq)]
pub struct StunBindingRequest {
    header: StunHeader,  // Encabezado STUN
    username: String,    // Atributo USERNAME -> concatenado de ufrag_local
    priority: u32,       // Es la prioridad del candidato que envía el request
    use_candidate: bool, // Atributo USE-CANDIDATE. RFC 8445
}

/// Estructura para representar un binding response STUN
/// Contiene el encabezado STUN y los atributos necesarios para el binding response.
/// Se utiliza para responder a solicitudes de binding en ICE.
#[derive(Debug, PartialEq)]
pub struct StunBindingResponse {
    header: StunHeader,                  // Encabezado STUN
    xor_mapped_address: (Ipv4Addr, u16), // Atributo XOR-MAPPED-ADDRESS -> Dirección IP y puerto vistos por el servidor STUN, enmascarados con el magic cookie
}

// --- FUNCIONES Y MÉTODOS STUN --- //

impl StunMessageType {
    pub fn as_u16(&self) -> u16 {
        match self {
            StunMessageType::BindingRequest => TYPE_BINDING_REQUEST,
            StunMessageType::BindingResponse => TYPE_BINDING_RESPONSE,
        }
    }
}

// ------------------------------------------------------------------------------- //

impl StunHeader {
    /// Función para crear un nuevo encabezado STUN
    pub fn new(
        msg_type: StunMessageType,
        length: u16,
        magic_cookie: u32,
        transaction_id: [u8; 12],
    ) -> Self {
        StunHeader {
            msg_type,
            length,
            magic_cookie,
            transaction_id,
        }
    }

    /// Función para convertir el encabezado STUN a bytes.
    /// En el RFC 5389 se define que el encabezado STUN tiene un tamaño fijo de 20 bytes.
    pub fn to_bytes(&self) -> [u8; 20] {
        let mut bytes = [0u8; 20];
        bytes[0..2].copy_from_slice(&(self.msg_type.as_u16()).to_be_bytes());
        bytes[2..4].copy_from_slice(&self.length.to_be_bytes());
        bytes[4..8].copy_from_slice(&self.magic_cookie.to_be_bytes());
        bytes[8..20].copy_from_slice(&self.transaction_id);
        bytes
    }

    /// Función para parsear un encabezado STUN desde un slice de bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self, StunMessageError> {
        if data.len() < HEADER_LENGTH {
            return Err(StunMessageError::LengthError);
        }
        let msg_type = u16::from_be_bytes([data[0], data[1]]);
        let length = u16::from_be_bytes([data[2], data[3]]);
        let magic_cookie = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        // Validar el magic cookie
        if magic_cookie != STUN_MAGIC_COOKIE {
            return Err(StunMessageError::MagicCookieError);
        }
        let mut transaction_id = [0u8; 12];
        transaction_id.copy_from_slice(&data[8..20]);

        let msg_type_enum = match msg_type {
            TYPE_BINDING_REQUEST => StunMessageType::BindingRequest,
            TYPE_BINDING_RESPONSE => StunMessageType::BindingResponse,
            _ => return Err(StunMessageError::MessageTypeError),
        };

        Ok(StunHeader {
            msg_type: msg_type_enum,
            length,
            magic_cookie,
            transaction_id,
        })
    }
}

// ------------------------------------------------------------------------------- //

impl StunBindingRequest {
    /// Función para crear un nuevo binding request STUN
    pub fn new(transaction_id: [u8; 12], username: &str, priority: u32) -> Self {
        // La longitud del mensaje se calcula sumando la longitud de cada atributo más el padding necesario para alinear a 32 bits.
        // El header STUN no se cuenta en la longitud.
        let username_length = 4 + username.len() + ((4 - (username.len() % 4)) % 4); // Atributo tipo + username largo + padding
        let priority_length = 4 + PRIORITY_LENGTH; // 2 bytes tipo + 2 bytes longitud + 4 bytes valor
        let message_integrity_length = 4 + MESSAGE_INTEGRITY_LENGTH; // 2 bytes tipo + 2 bytes longitud + 20 bytes valor

        let length = (username_length + priority_length + message_integrity_length) as u16;
        StunBindingRequest {
            header: StunHeader::new(
                StunMessageType::BindingRequest,
                length,
                STUN_MAGIC_COOKIE,
                transaction_id,
            ),
            username: username.to_string(),
            priority,
            use_candidate: false, // Inicialmente en false
        }
    }

    /// Nueva función para crear un binding request STUN con el atributo USE-CANDIDATE.
    pub fn new_with_use_candidate(transaction_id: [u8; 12], username: &str, priority: u32) -> Self {
        // La longitud del mensaje se calcula sumando la longitud de cada atributo más el padding necesario para alinear a 32 bits.
        // El header STUN no se cuenta en la longitud.
        let username_length = 4 + username.len() + ((4 - (username.len() % 4)) % 4); // Atributo tipo + username largo + padding
        let priority_length = 4 + PRIORITY_LENGTH; // 2 bytes tipo + 2 bytes longitud + 4 bytes valor
        let use_candidate_length = 4; // 2 bytes tipo + 2 bytes longitud + 0 bytes valor
        let message_integrity_length = 4 + MESSAGE_INTEGRITY_LENGTH; // 2 bytes tipo + 2 bytes longitud + 20 bytes valor

        let length =
            (username_length + priority_length + use_candidate_length + message_integrity_length)
                as u16;
        StunBindingRequest {
            header: StunHeader::new(
                StunMessageType::BindingRequest,
                length,
                STUN_MAGIC_COOKIE,
                transaction_id,
            ),
            username: username.to_string(),
            priority,
            use_candidate: true, // Ahora en true
        }
    }

    /// Función para crear un binding request STUN simple, solo con el header. Sin atributos.
    /// Usado para el STUN connectivity check inicial.
    pub fn new_simple_request_bytes(transaction_id: [u8; 12]) -> Result<Vec<u8>, StunMessageError> {
        let mut bytes = Vec::with_capacity(20);
        let header = StunHeader::new(
            StunMessageType::BindingRequest,
            0,
            STUN_MAGIC_COOKIE,
            transaction_id,
        );
        bytes.extend_from_slice(&header.to_bytes());
        Ok(bytes)
    }

    // Logica usada para convertir el binding request a bytes, para enviarlo por UDP.
    // Todo el struct debe ser convertido a bytes para pasarlo por la red.
    // La logica de conversion es la siguiente:
    //      1. Convertir el header a bytes.
    //      2. Convertir cada atributo a bytes, siguiendo el formato definido en el RFC 5389.
    //      3. Concatenar todos los bytes en un solo vector de bytes.
    //      4. Devolver el vector de bytes.
    // El formato de cada atributo es:
    //      Tipo (2 bytes) + Longitud (2 bytes) + Valor (longitud variable) + Padding (0-3 bytes).
    // Los atributos deben ser alineados a múltiples de 4 bytes, por lo que se deben agregar bytes de 0's como relleno si es necesario. (padding).
    // El padding se calcula como (4 - (length % 4)) % 4.
    /// Función para convertir el binding request STUN a bytes.
    pub fn to_bytes(&self, pwd: &str) -> Result<Vec<u8>, StunMessageError> {
        // Vector para almacenar los bytes del mensaje STUN.
        //No tiene tamaño fijo ya que la longitud puede ser variable dependiendo de los atributos.
        let mut bytes = Vec::new();

        // Parsear el encabezado STUN y agregamos.
        bytes.extend_from_slice(&self.header.to_bytes());

        // Agregar el atributo USERNAME + padding si es necesario.
        let username_bytes = self.username.as_bytes();
        bytes.extend_from_slice(&TYPE_USERNAME.to_be_bytes());
        bytes.extend_from_slice(&(username_bytes.len() as u16).to_be_bytes());
        bytes.extend_from_slice(username_bytes);
        let padding = (4 - (username_bytes.len() % 4)) % 4;
        bytes.extend_from_slice(&vec![0u8; padding]);

        // Agregar el atributo PRIORITY.
        bytes.extend_from_slice(&TYPE_PRIORITY.to_be_bytes());
        bytes.extend_from_slice(&(PRIORITY_LENGTH as u16).to_be_bytes());
        bytes.extend_from_slice(&self.priority.to_be_bytes());

        // Agregar el atributo USE-CANDIDATE si es true.
        if self.use_candidate {
            bytes.extend_from_slice(&TYPE_USE_CANDIDATE.to_be_bytes());
            bytes.extend_from_slice(&(0u16).to_be_bytes()); // Longitud 0                                               // No hay valor ni padding
        }

        // Calcular el HMAC-SHA1 del mensaje hasta ahora, para el atributo MESSAGE-INTEGRITY y lo agregamos.
        let message_integrity = calcular_message_integrity(&bytes, pwd)?;
        bytes.extend_from_slice(&TYPE_MESSAGE_INTEGRITY.to_be_bytes());
        bytes.extend_from_slice(&(MESSAGE_INTEGRITY_LENGTH as u16).to_be_bytes());
        bytes.extend_from_slice(&message_integrity);

        Ok(bytes)
    }

    /// Crea un nuevo mensaje STUN a partir de un slice de bytes.
    pub fn from_bytes(data: &[u8], pwd: &str) -> Result<Self, StunMessageError> {
        if data.len() < 20 {
            return Err(StunMessageError::DataLengthTooShort);
        }
        // Parsear el encabezado STUN
        let header = StunHeader::from_bytes(&data[0..20])?;
        if header.msg_type != StunMessageType::BindingRequest {
            return Err(StunMessageError::MessageTypeNotBindingRequest);
        }

        // Parsear los atributos
        let mut offset = 20;
        let mut username = String::new();
        let mut priority = 0;
        let mut use_candidate = false;
        let mut has_integrity = false;

        while offset < data.len() {
            let (a_type, length) = parsear_header_atributo(data, &mut offset)?;
            if offset + length > data.len() {
                return Err(StunMessageError::AttributeError(
                    "Longitud de atributo excede paquete".to_string(),
                ));
            }

            match a_type {
                TYPE_USERNAME => {
                    username = String::from_utf8(data[offset..offset + length].to_vec())
                        .map_err(|_| StunMessageError::UsernameParseError)?;
                }
                TYPE_PRIORITY => {
                    if length < 4 {
                        return Err(StunMessageError::AttributeError(
                            "PRIORITY inválido".to_string(),
                        ));
                    }
                    priority = u32::from_be_bytes([
                        data[offset],
                        data[offset + 1],
                        data[offset + 2],
                        data[offset + 3],
                    ]);
                }
                TYPE_USE_CANDIDATE => {
                    use_candidate = true;
                }
                TYPE_MESSAGE_INTEGRITY => {
                    verificar_message_integrity(data, offset, length, pwd)?;
                    has_integrity = true;
                }
                _ => {} // Ignoramos si tiene atributos desconocidos o no implementados.
            }
            offset += length;
            let padding = (4 - (length % 4)) % 4;
            offset += padding; // Saltar el padding si es necesario.
        }

        if !has_integrity {
            return Err(StunMessageError::IntegrityCheckFailed(
                "Falta MESSAGE-INTEGRITY obligatorio".to_string(),
            ));
        }

        Ok(StunBindingRequest {
            header,
            username,
            priority,
            use_candidate,
        })
    }

    /// Función para validar el atributo USERNAME del binding request.
    pub fn validar_username(&self, expected: &str) -> Result<(), StunMessageError> {
        if self.username != expected {
            return Err(StunMessageError::AttributeError(
                "USERNAME no coincide".to_string(),
            ));
        }
        Ok(())
    }

    /// Función para obtener el valor del atributo USE-CANDIDATE.
    pub fn is_request_use_candidate(&self) -> bool {
        self.use_candidate
    }

    /// Función para obtener el transaction ID del binding request.
    pub fn get_transaction_id(&self) -> [u8; 12] {
        self.header.transaction_id
    }
}

// ------------------------------------------------------------------------------- //

impl StunBindingResponse {
    /// Función para crear una nueva respuesta de binding STUN
    pub fn new(transaction_id: [u8; 12], xor_mapped_address: (Ipv4Addr, u16)) -> Self {
        let xor_mapped_length = 4 + XOR_MAPPED_ADDRESS_LENGTH; // Directamente se condira todo junto en la constante (2 bytes tipo + 2 bytes longitud + 4 bytes ipv4)
        let message_integrity_length = 4 + MESSAGE_INTEGRITY_LENGTH; // (2 bytes tipo + 2 bytes longitud + 20 bytes valor)

        let length = (xor_mapped_length + message_integrity_length) as u16;
        StunBindingResponse {
            header: StunHeader::new(
                StunMessageType::BindingResponse,
                length,
                STUN_MAGIC_COOKIE,
                transaction_id,
            ),
            xor_mapped_address,
        }
    }

    // Logica usada para convertir el binding request a bytes, para enviarlo por UDP. Simil para response.
    // Todo el struct debe ser convertido a bytes para pasarlo por la red.
    //
    // La logica de conversion es la siguiente:
    // 1. Convertir el header a bytes.
    // 2. Convertir cada atributo a bytes, siguiendo el formato definido en el RFC 5389.
    // 3. Concatenar todos los bytes en un solo vector de bytes.
    // 4. Devolver el vector de bytes.
    //
    // El formato de cada atributo es:
    // Tipo (2 bytes) + Longitud (2 bytes) + Valor (longitud variable) + Padding (0-3 bytes).
    // Los atributos deben ser alineados a 32 bits, por lo que se deben agregar bytes de 0's como relleno si es necesario. (padding).
    // El padding se calcula como (4 - (length % 4)) % 4.
    /// Función para convertir el binding response STUN a bytes.
    pub fn to_bytes(&self, pwd: &str) -> Result<Vec<u8>, StunMessageError> {
        let mut bytes = Vec::new();

        // Convertir el header a bytes.
        bytes.extend_from_slice(&self.header.to_bytes());

        // Logica para convertir el atributo XOR-MAPPED-ADDRESS a bytes.
        // El formato del atributo es:
        // Tipo (2 bytes) + Longitud (2 bytes) + Reserved (1 byte) + Family (1 byte) + X-Port (2 bytes) + X-Address (4 o 16 bytes) + Padding (0-3 bytes).
        // El valor de X-Port y X-Address se obtiene aplicando una operación XOR con el magic cookie y el transaction ID.
        let (ip, port) = &self.xor_mapped_address;
        let family = IPV4_FAMILY;
        // Aplicar XOR con el magic cookie y según el RFC 5389 sección 15.2
        let xored_port = port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
        let xored_ip: Vec<u8> = ip
            .octets()
            .to_vec()
            .iter()
            .enumerate()
            .map(|(i, byte)| byte ^ (STUN_MAGIC_COOKIE >> (8 * (3 - i))) as u8) // Solo IPv4, 4 bytes.
            .collect();

        // Atributo XOR-MAPPED-ADDRESS
        let x_len = 1 + 1 + 2 + xored_ip.len() as u16; // 1 byte reserved + 1 byte family + 2 bytes port + 4 bytes IPv4 address
        bytes.extend_from_slice(&TYPE_XOR_MAPPED_ADDRESS.to_be_bytes());
        bytes.extend_from_slice(&x_len.to_be_bytes());
        // Valores del atributo
        bytes.push(0); // Reserved
        bytes.push(family); // Family
        bytes.extend_from_slice(&(xored_port.to_be_bytes()));
        bytes.extend_from_slice(&xored_ip);

        // Calcular el HMAC-SHA1 del mensaje hasta ahora, para el atributo MESSAGE-INTEGRITY y lo agregamos
        let message_integrity = calcular_message_integrity(&bytes, pwd)?;
        bytes.extend_from_slice(&TYPE_MESSAGE_INTEGRITY.to_be_bytes());
        bytes.extend_from_slice(&(MESSAGE_INTEGRITY_LENGTH as u16).to_be_bytes());
        bytes.extend_from_slice(&message_integrity);

        Ok(bytes)
    }

    /// Crea un nuevo mensaje STUN a partir de un slice de bytes.
    pub fn from_bytes(data: &[u8], pwd: &str) -> Result<Self, StunMessageError> {
        if data.len() < 20 {
            return Err(StunMessageError::DataLengthTooShort);
        }
        // Parsear el encabezado STUN
        let header = StunHeader::from_bytes(&data[0..20])?;
        if header.msg_type != StunMessageType::BindingResponse {
            return Err(StunMessageError::MessageTypeNotBindingResponse);
        };

        // Parsear los atributos
        let mut offset = 20; // Empezamos después del header
        let mut xor_mapped_address = (Ipv4Addr::UNSPECIFIED, 0);
        let mut has_integrity = false;

        while offset < data.len() {
            let (a_type, length) = parsear_header_atributo(data, &mut offset)?;
            if offset + length > data.len() {
                return Err(StunMessageError::AttributeError(
                    "Longitud de atributo excede paquete".to_string(),
                ));
            }

            match a_type {
                TYPE_XOR_MAPPED_ADDRESS => {
                    if length != XOR_MAPPED_ADDRESS_LENGTH {
                        return Err(StunMessageError::XorMappedAddressLengthInvalid);
                    }
                    let family = data[offset + 1];
                    if family != IPV4_FAMILY {
                        return Err(StunMessageError::XorMappedAddressFamilyInvalid);
                    }
                    let xored_port = u16::from_be_bytes([data[offset + 2], data[offset + 3]]);
                    let xored_ip = &data[offset + 4..offset + 8];

                    // Revertir el XOR con el magic cookie
                    let port = xored_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
                    let ip_bytes: Vec<u8> = xored_ip
                        .iter()
                        .enumerate()
                        .map(|(i, byte)| byte ^ (STUN_MAGIC_COOKIE >> (8 * (3 - i))) as u8) // Solo IPv4, 4 bytes.
                        .collect();
                    let ip = Ipv4Addr::new(ip_bytes[0], ip_bytes[1], ip_bytes[2], ip_bytes[3]);
                    xor_mapped_address = (ip, port);
                }
                TYPE_MESSAGE_INTEGRITY => {
                    verificar_message_integrity(data, offset, length, pwd)?;
                    has_integrity = true;
                }
                _ => {} // Ignoramos si tiene atributos desconocidos o no implementados.
            }
            offset += length;
            let padding = (4 - (length % 4)) % 4;
            offset += padding; // Saltar el padding si es necesario.
        }

        if !has_integrity {
            return Err(StunMessageError::IntegrityCheckFailed(
                "Falta MESSAGE-INTEGRITY obligatorio".to_string(),
            ));
        }

        Ok(StunBindingResponse {
            header,
            xor_mapped_address,
        })
    }

    /// Función para crear un binding response STUN simple, sin Message-Integrity, usada en STUN connectivity check simple.
    pub fn from_bytes_simple(data: &[u8]) -> Result<Self, StunMessageError> {
        if data.len() < 20 {
            return Err(StunMessageError::DataLengthTooShort);
        }
        // Parsear el encabezado STUN
        let header = StunHeader::from_bytes(&data[0..20])?;
        if header.msg_type != StunMessageType::BindingResponse {
            return Err(StunMessageError::MessageTypeNotBindingResponse);
        };

        // Parsear los atributos
        let mut offset = 20; // Empezamos después del header
        let mut xor_mapped_address = (Ipv4Addr::UNSPECIFIED, 0);

        while offset < data.len() {
            let (a_type, length) = parsear_header_atributo(data, &mut offset)?;

            if a_type == TYPE_XOR_MAPPED_ADDRESS {
                if length != XOR_MAPPED_ADDRESS_LENGTH {
                    return Err(StunMessageError::XorMappedAddressLengthInvalid);
                }
                let family = data[offset + 1];
                if family != IPV4_FAMILY {
                    return Err(StunMessageError::XorMappedAddressFamilyInvalid);
                }
                let xored_port = u16::from_be_bytes([data[offset + 2], data[offset + 3]]);
                let xored_ip = &data[offset + 4..offset + 8];

                // Revertir el XOR con el magic cookie
                let port = xored_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
                let ip_bytes: Vec<u8> = xored_ip
                    .iter()
                    .enumerate()
                    .map(|(i, byte)| byte ^ (STUN_MAGIC_COOKIE >> (8 * (3 - i))) as u8) // Solo IPv4, 4 bytes.
                    .collect();
                let ip = Ipv4Addr::new(ip_bytes[0], ip_bytes[1], ip_bytes[2], ip_bytes[3]);
                xor_mapped_address = (ip, port);
            }
            offset += length;
            let padding = (4 - (length % 4)) % 4;
            offset += padding; // Saltar el padding si es necesario.
        }
        Ok(StunBindingResponse {
            header,
            xor_mapped_address,
        })
    }

    /// Función para obtener la dirección IP y puerto del atributo XOR-MAPPED-ADDRESS.
    /// Devuelve una tupla (Ipv4Addr, u16).
    pub fn get_xor_mapped_address(&self) -> (Ipv4Addr, u16) {
        self.xor_mapped_address
    }
}

// --- FUNCIONES AUXILIARES --- //

/// Función para parsear el tipo de mensaje STUN desde los primeros 2 bytes.
/// Si el mensaje no es válido, devuelve un error.
pub fn parse_stun_message_type(data: &[u8]) -> Result<StunMessageType, StunMessageError> {
    if data.len() < 20 {
        return Err(StunMessageError::DataLengthTooShort);
    }

    // Parsear el encabezado STUN
    let msg_type = u16::from_be_bytes([data[0], data[1]]);
    match msg_type {
        TYPE_BINDING_REQUEST => Ok(StunMessageType::BindingRequest),
        TYPE_BINDING_RESPONSE => Ok(StunMessageType::BindingResponse),
        _ => Err(StunMessageError::UnknownMessageType),
    }
}

// Función para calcular el HMAC-SHA1 de un mensaje STUN, dado el mensaje en bytes y la clave compartida (pwd).
fn calcular_message_integrity(message: &[u8], pwd: &str) -> Result<[u8; 20], StunMessageError> {
    let mut mac =
        HmacSha1::new_from_slice(pwd.as_bytes()).map_err(|_| StunMessageError::HmacError)?;

    // El HMAC-SHA1 calcula sobre el mensaje completo, excepto el propio atributo MESSAGE-INTEGRITY.
    // Es la seguridad minima que implementamos, y nos permite verificar la integridad del mensaje.
    mac.update(message); // Usamos el mensaje completo: header + atributos (sin el atributo MESSAGE-INTEGRITY)
    let result = mac.finalize();
    let mut array = [0u8; 20];
    array.copy_from_slice(&result.into_bytes()[..20]);
    Ok(array)
}

// Función para verificar el HMAC-SHA1 de un mensaje STUN, dado el mensaje en bytes, el offset del atributo MESSAGE-INTEGRITY,
// la longitud del atributo y la clave compartida (pwd). Devuelve el HMAC calculado si es válido, o un error si no lo es.
fn verificar_message_integrity(
    data: &[u8],
    offset: usize,
    length: usize,
    pwd: &str,
) -> Result<[u8; 20], StunMessageError> {
    if length != MESSAGE_INTEGRITY_LENGTH {
        return Err(StunMessageError::IntegrityCheckFailed(
            "Longitud de MESSAGE-INTEGRITY inválida".to_string(),
        ));
    }

    let bytes_hmac = &data[0..offset - 4];
    let hmac_esperado: [u8; 20] = calcular_message_integrity(bytes_hmac, pwd)?;
    let hmac_recibido: [u8; 20] = data[offset..offset + length]
        .try_into()
        .map_err(|_| StunMessageError::HmacError)?;
    if !openssl::memcmp::eq(&hmac_esperado, &hmac_recibido) {
        return Err(StunMessageError::IntegrityCheckFailed(
            "MESSAGE-INTEGRITY comprometido".to_string(),
        ));
    }
    Ok(hmac_recibido)
}

// Función para parsear el header de un atributo STUN y devolver su tipo y longitud.
// Avanza desde el offset hasta el inicio del valor del atributo.
fn parsear_header_atributo(
    data: &[u8],
    offset: &mut usize,
) -> Result<(u16, usize), StunMessageError> {
    if *offset + 4 > data.len() {
        return Err(StunMessageError::AttributeError(
            "Tipo incompleto".to_string(),
        ));
    }
    let a_type = u16::from_be_bytes([data[*offset], data[*offset + 1]]);
    let length = u16::from_be_bytes([data[*offset + 2], data[*offset + 3]]) as usize;
    *offset += 4;

    if *offset + length > data.len() {
        return Err(StunMessageError::AttributeError(
            "Longitud incompleta".to_string(),
        ));
    }

    Ok((a_type, length))
}

// Testing
#[cfg(test)]
mod tests {
    use super::*;

    // --- Test de creación y parseo de headers STUN ---
    #[test]
    fn test_stun_header_new() {
        let tx_id = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C,
        ];
        let header = StunHeader::new(
            StunMessageType::BindingRequest,
            12,
            STUN_MAGIC_COOKIE,
            tx_id,
        );

        // Revisar si los campos son asignados correctamente.
        assert_eq!(header.msg_type, StunMessageType::BindingRequest);
        assert_eq!(header.length, 12);
        assert_eq!(header.magic_cookie, STUN_MAGIC_COOKIE);
        assert_eq!(header.transaction_id, tx_id);
    }

    #[test]
    fn test_stun_header_to_bytes() {
        let tx_id = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C,
        ];
        let header = StunHeader::new(
            StunMessageType::BindingRequest,
            12,
            STUN_MAGIC_COOKIE,
            tx_id,
        );
        let bytes = header.to_bytes();

        // Revisar si los bytes son transformados correctamente.
        assert_eq!(bytes.len(), 20);
        assert_eq!(&bytes[0..2], &TYPE_BINDING_REQUEST.to_be_bytes());
        assert_eq!(&bytes[2..4], &12u16.to_be_bytes());
        assert_eq!(&bytes[4..8], &STUN_MAGIC_COOKIE.to_be_bytes());
        assert_eq!(&bytes[8..20], &tx_id);
    }

    #[test]
    fn test_stun_header_from_bytes() {
        let tx_id = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C,
        ];
        let header = StunHeader::new(
            StunMessageType::BindingRequest,
            12,
            STUN_MAGIC_COOKIE,
            tx_id,
        );
        let bytes = header.to_bytes(); // Consideramos que to_bytes funciona correctamente.
        let parsed_header = StunHeader::from_bytes(&bytes).unwrap();

        // Revisamos si los campos del header parseado coinciden con los originales.
        assert_eq!(parsed_header.msg_type, StunMessageType::BindingRequest);
        assert_eq!(parsed_header.length, 12);
        assert_eq!(parsed_header.magic_cookie, STUN_MAGIC_COOKIE);
        assert_eq!(parsed_header.transaction_id, tx_id);
    }

    // --- Test de creación y parseo de Binding Request STUN ---
    #[test]
    fn test_stun_binding_request_new() {
        let tx_id = [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
        ];
        let username = "localUfrag:remoteUfrag".to_string();
        let priority = 1845501695;
        let request = StunBindingRequest::new(tx_id, &username, priority);

        // Creamos el header esperado
        let length = (4
            + username.len()
            + ((4 - (username.len() % 4)) % 4)
            + 4
            + PRIORITY_LENGTH
            + 4
            + MESSAGE_INTEGRITY_LENGTH) as u16;
        let header = StunHeader::new(
            StunMessageType::BindingRequest,
            length,
            STUN_MAGIC_COOKIE,
            tx_id,
        );

        // Revisamos los campos del request que coincidan
        assert_eq!(request.header, header);
        assert_eq!(request.username, username);
        assert_eq!(request.priority, priority);
        assert_eq!(request.header.msg_type, StunMessageType::BindingRequest);
    }

    #[test]
    fn test_stun_binding_request_new_with_use_candidate() {
        let tx_id = [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
        ];
        let username = "localUfrag:remoteUfrag".to_string();
        let priority = 1845501695;
        let request = StunBindingRequest::new_with_use_candidate(tx_id, &username, priority);

        // Creamos el header esperado
        let length = (4
            + username.len()
            + ((4 - (username.len() % 4)) % 4)
            + 4
            + PRIORITY_LENGTH
            + 4
            // + 0  USE-CANDIDATE no tiene valor
            + 4
            + MESSAGE_INTEGRITY_LENGTH) as u16;
        let header = StunHeader::new(
            StunMessageType::BindingRequest,
            length,
            STUN_MAGIC_COOKIE,
            tx_id,
        );

        // Revisamos los campos del request que coincidan
        assert_eq!(request.header, header);
        assert_eq!(request.username, username);
        assert_eq!(request.priority, priority);
        assert!(request.use_candidate); // Ahora debe ser true.
        assert_eq!(request.header.msg_type, StunMessageType::BindingRequest);
    }

    #[test]
    fn test_stun_binding_request_to_bytes_and_from_bytes() {
        let tx_id = [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
        ];
        let username = "localUfrag:remoteUfrag".to_string();
        let priority = 1845505;
        let pwd = "testpwd";

        let request = StunBindingRequest::new(tx_id, &username, priority);
        let bytes = request.to_bytes(pwd).unwrap();

        // Comprobamos que la longitud de los bytes generados es correcta.
        let longitud_esperada = 20
            + 4
            + username.len()
            + ((4 - (username.len() % 4)) % 4)
            + 4
            + PRIORITY_LENGTH
            + 4
            + MESSAGE_INTEGRITY_LENGTH;
        assert_eq!(bytes.len(), longitud_esperada);

        // Parseamos los bytes de vuelta a un struct StunBindingRequest
        let parsed_request = StunBindingRequest::from_bytes(&bytes, pwd).unwrap();

        // Revisamos si los campos del request parseado coinciden con los originales.
        assert_eq!(
            parsed_request.header.msg_type,
            StunMessageType::BindingRequest
        );
        assert_eq!(parsed_request.header.transaction_id, tx_id);
        assert_eq!(parsed_request.username, username);
        assert_eq!(parsed_request.priority, priority);

        assert_eq!(
            parsed_request.header.length,
            bytes.len() as u16 - HEADER_LENGTH as u16
        ); // La longitud del header debe coincidir con la longitud del mensaje menos el header.
    }

    #[test]
    fn test_stun_binding_request_to_bytes_and_from_bytes_with_use_candidate() {
        let tx_id = [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
        ];
        let username = "localUfrag:remoteUfrag".to_string();
        let priority = 1845505;
        let pwd = "testpwd";

        let request = StunBindingRequest::new_with_use_candidate(tx_id, &username, priority);
        let bytes = request.to_bytes(pwd).unwrap();

        // Comprobamos que la longitud de los bytes generados es correcta.
        let longitud_esperada = 20
            + 4
            + username.len()
            + ((4 - (username.len() % 4)) % 4)
            + 4
            + PRIORITY_LENGTH
            + 4
            // + 0 USE-CANDIDATE no tiene valor
            + 4
            + MESSAGE_INTEGRITY_LENGTH;
        assert_eq!(bytes.len(), longitud_esperada);

        // Parseamos los bytes de vuelta a un struct StunBindingRequest
        let parsed_request = StunBindingRequest::from_bytes(&bytes, pwd).unwrap();

        // Revisamos si los campos del request parseado coinciden con los originales.
        assert_eq!(
            parsed_request.header.msg_type,
            StunMessageType::BindingRequest
        );
        assert_eq!(parsed_request.header.transaction_id, tx_id);
        assert_eq!(parsed_request.username, username);
        assert_eq!(parsed_request.priority, priority);
        assert!(parsed_request.use_candidate); // Debe ser true.

        assert_eq!(
            parsed_request.header.length,
            bytes.len() as u16 - HEADER_LENGTH as u16
        ); // La longitud del header debe coincidir con la longitud del mensaje menos el header.
    }

    // --- Test de creación y parseo de Binding Response STUN ---
    #[test]
    fn test_stun_binding_response_new() {
        let tx_id = [
            0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25,
        ];
        let ip = Ipv4Addr::new(192, 168, 1, 100);
        let port = 54321;
        let response = StunBindingResponse::new(tx_id, (ip, port));

        // Creamos el header esperado
        let length = (4 + XOR_MAPPED_ADDRESS_LENGTH + 4 + MESSAGE_INTEGRITY_LENGTH) as u16;
        let header = StunHeader::new(
            StunMessageType::BindingResponse,
            length,
            STUN_MAGIC_COOKIE,
            tx_id,
        );

        // Revisamos los campos del response que coincidan
        assert_eq!(response.header, header);
        assert_eq!(response.xor_mapped_address, (ip, port));
        assert_eq!(response.header.msg_type, StunMessageType::BindingResponse);
        assert_eq!(response.header.length, length);
    }

    #[test]
    fn test_stun_binding_response_to_bytes_and_from_bytes() {
        let tx_id = [
            0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25,
        ];
        let ip = Ipv4Addr::new(192, 168, 1, 100);
        let port = 54321;
        let pwd = "testpwd";

        let response = StunBindingResponse::new(tx_id, (ip, port));
        let bytes = response.to_bytes(pwd).unwrap();

        // Comprobamos que la longitud de los bytes generados es correcta.
        let longitud_esperada = 20 + 4 + XOR_MAPPED_ADDRESS_LENGTH + 4 + MESSAGE_INTEGRITY_LENGTH;
        assert_eq!(bytes.len(), longitud_esperada);

        // Parseamos los bytes de vuelta a un struct StunBindingResponse
        let parsed_response = StunBindingResponse::from_bytes(&bytes, pwd).unwrap();
        assert_eq!(
            parsed_response.header.length,
            bytes.len() as u16 - HEADER_LENGTH as u16
        ); // La longitud del header debe coincidir con la longitud del mensaje menos el header.

        // Revisamos si los campos del response parseado coinciden con los originales.
        assert_eq!(
            parsed_response.header.msg_type,
            StunMessageType::BindingResponse
        );
        assert_eq!(parsed_response.header.transaction_id, tx_id);
        assert_eq!(parsed_response.xor_mapped_address, (ip, port));
    }

    // --- Test de funciones auxiliares ---

    #[test]
    fn test_invalid_hmac() {
        let tx_id = [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
        ];
        let username = "localUfrag:remoteUfrag".to_string();
        let priority = 1845505;
        let pwd = "testpwd";
        let request = StunBindingRequest::new(tx_id, &username, priority);
        let mut bytes = request.to_bytes(pwd).unwrap();

        // Modificamos un byte del HMAC para simular un mensaje comprometido.
        let hmac_start = bytes.len() - MESSAGE_INTEGRITY_LENGTH;
        bytes[hmac_start] ^= 0xFA; // Cambiamos un byte del HMAC

        // Intentamos parsear los bytes modificados de vuelta a un struct StunBindingRequest
        let parsed_request = StunBindingRequest::from_bytes(&bytes, pwd).unwrap_err();
        assert_eq!(
            parsed_request,
            StunMessageError::IntegrityCheckFailed("MESSAGE-INTEGRITY comprometido".to_string())
        );
    }

    #[test]
    fn test_parse_stun_message_type() {
        let tx_id = [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
        ];
        let username = "localUfrag:remoteUfrag".to_string();
        let priority = 1845505;
        let pwd = "testpwd";
        let request = StunBindingRequest::new(tx_id, &username, priority);
        let bytes = request.to_bytes(pwd).unwrap();
        let parsed_message = parse_stun_message_type(&bytes).unwrap();

        match parsed_message {
            StunMessageType::BindingRequest => {
                let r = StunBindingRequest::from_bytes(&bytes, pwd).unwrap();
                assert_eq!(r.header.msg_type, StunMessageType::BindingRequest);
                assert_eq!(r.header.transaction_id, tx_id);
                assert_eq!(r.username, username);
                assert_eq!(r.priority, priority);
            }
            _ => panic!("Mensaje parseado no es un Binding Request"),
        }
    }
}
