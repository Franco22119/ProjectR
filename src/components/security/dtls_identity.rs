use crate::components::security::errors::SecurityError;
use openssl::{pkcs12::Pkcs12, pkey::PKey, stack::Stack, x509::X509};
use udp_dtls::Identity;

/// Construye una identidad DTLS (`Identity`) a partir de un certificado X509 y su clave privada.
///
/// Esta función genera un contenedor PKCS#12 utilizando:
/// - Certificado X.509 local.
/// - Clave privada asociada.
/// - Cadena de certificados necesaria para completar la identidad.
///
/// El paquete PKCS#12 resultante es luego convertido a DER y usado para
/// inicializar una estructura `Identity`, requerida por la capa DTLS en ProjectR.
///
/// # Detalles de Protocolo
///
/// WebRTC requiere autenticación mutua en DTLS utilizando certificados.
/// Estos certificados son intercambiados mediante fingerprint SDP,
/// y verificados posteriormente durante el handshake DTLS.
///
/// La identidad DTLS resultante:
/// - Permite presentar el certificado local durante el handshake.
/// - Habilita la negociación de perfiles SRTP (AES_CM_128_HMAC_SHA1_80).
/// - Mantiene la clave privada asociada al certificado para completar el rol cliente/servidor.
///
///
/// # Argumentos
///
/// * `cert` — Certificado X.509 local a presentar ante el peer.
/// * `key` — Clave privada asociada al certificado.
///
/// # Retorna
///
/// Devuelve un `Identity` listo para ser usado en `DtlsConnector` (cliente)
/// o `DtlsAcceptor` (servidor).
pub fn build_dtls_identity(
    cert: &X509,
    key: &PKey<openssl::pkey::Private>,
) -> Result<Identity, SecurityError> {
    let password = "projectr";

    let mut chain = Stack::new()?;
    chain.push(cert.to_owned())?;

    // Crear PKCS#12 completo
    let builder = Pkcs12::builder()
        .name("projectr")
        .pkey(key)
        .cert(cert)
        .ca(chain)
        .build2(password)
        .map_err(|e| SecurityError::Validation(format!("pkcs12 build2: {:?}", e)))?;

    let der = builder
        .to_der()
        .map_err(|e| SecurityError::Validation(format!("pkcs12 der: {:?}", e)))?;

    Identity::from_pkcs12(&der, password)
        .map_err(|e| SecurityError::Validation(format!("Identity::from_pkcs12: {:?}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openssl::{pkey::PKey, rsa::Rsa, x509::X509, x509::X509NameBuilder};

    fn generar_cert_y_key() -> (X509, PKey<openssl::pkey::Private>) {
        use openssl::asn1::Asn1Time;

        let rsa = Rsa::generate(2048).unwrap();
        let key = PKey::from_rsa(rsa).unwrap();

        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "projectr").unwrap();
        let name = name.build();

        let mut builder = X509::builder().unwrap();
        builder.set_version(2).unwrap();
        builder.set_subject_name(&name).unwrap();
        builder.set_issuer_name(&name).unwrap();
        builder.set_pubkey(&key).unwrap();
        builder
            .set_not_before(&Asn1Time::days_from_now(0).unwrap())
            .unwrap();
        builder
            .set_not_after(&Asn1Time::days_from_now(365).unwrap())
            .unwrap();

        builder
            .sign(&key, openssl::hash::MessageDigest::sha256())
            .unwrap();

        (builder.build(), key)
    }

    fn generar_cert_y_key_distintos() -> (X509, PKey<openssl::pkey::Private>) {
        let (cert, _key_valida) = generar_cert_y_key();
        let rsa2 = Rsa::generate(2048).unwrap();
        let key2 = PKey::from_rsa(rsa2).unwrap();
        (cert, key2)
    }

    #[test]
    fn test_build_identity_ok() {
        let (cert, key) = generar_cert_y_key();
        assert!(cert.verify(&key).unwrap());

        let identity = build_dtls_identity(&cert, &key);
        assert!(identity.is_ok(), "Identity debería crearse correctamente");
    }

    #[test]
    fn test_identity_cert_y_key_no_corresponden() {
        let (cert, key_invalida) = generar_cert_y_key_distintos();

        let identity = build_dtls_identity(&cert, &key_invalida);

        assert!(
            identity.is_err(),
            "Debe fallar si la key no pertenece al certificado"
        );
    }

    #[test]
    fn test_identity_falla_con_key_invalida() {
        let (cert, _key_valida) = generar_cert_y_key();

        let key_invalida = PKey::from_rsa(Rsa::generate(512).unwrap()).unwrap();

        let identity = build_dtls_identity(&cert, &key_invalida);
        assert!(identity.is_err());
    }
}
