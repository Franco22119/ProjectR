#[derive(Debug, Clone)]
pub struct SrtpKeys {
    pub client_key: [u8; 16],
    pub server_key: [u8; 16],
    pub client_salt: [u8; 14],
    pub server_salt: [u8; 14],
}

/// Decodifica el material criptográfico SRTP exportado desde DTLS-SRTP.
///
/// # Argumentos
/// * `raw` — slice de bytes (60 bytes) provenientes de DTLS-SRTP.
///
/// # Retorna
/// `Ok(SrtpKeys)` si el buffer cumple el tamaño esperado.  
/// `Err(String)` si la longitud del material no es válida.
pub fn decode_exported_keys(raw: &[u8]) -> Result<SrtpKeys, String> {
    if raw.len() < 60 {
        return Err("error en el tamaño".into());
    }

    let mut keys = SrtpKeys {
        client_key: [0; 16],
        server_key: [0; 16],
        client_salt: [0; 14],
        server_salt: [0; 14],
    };

    keys.client_key.copy_from_slice(&raw[0..16]);
    keys.server_key.copy_from_slice(&raw[16..32]);
    keys.client_salt.copy_from_slice(&raw[32..46]);
    keys.server_salt.copy_from_slice(&raw[46..60]);

    Ok(keys)
}
