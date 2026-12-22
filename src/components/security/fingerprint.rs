use openssl::sha::Sha256;
use openssl::x509::X509;

use crate::components::security::errors::SecurityError;

/// Calcula el fingerprint del certificado X.509 utilizando el hash SHA-256.
///
///
/// Internamente:
/// - Se serializa el certificado a DER (`to_der()`).
/// - Se aplica SHA-256 sobre el buffer resultante.
/// - Se codifica la huella en formato hexadecimal con separador `:` en cada byte.
///
/// # Argumentos
/// * `cert` — Certificado X.509 del peer o del agente local.
///
/// # Retorna
/// * `Ok(String)` — Fingerprint en formato `XX:YY:ZZ:...` (mayúsculas, bytes hex).  
/// * `Err(SecurityError)` — Si falla la conversión DER o el hash no puede calcularse.
///
pub fn compute_fingerprint(cert: &X509) -> Result<String, SecurityError> {
    let der = cert.to_der().map_err(SecurityError::from)?;

    let mut hasher = Sha256::new();
    hasher.update(&der);
    let hash_bytes = hasher.finish();

    let mut fp = String::new();
    for (i, b) in hash_bytes.iter().enumerate() {
        if i > 0 {
            fp.push(':');
        }
        fp.push_str(&format!("{:02X}", b));
    }

    Ok(fp)
}

/// Valida que el fingerprint remoto coincida con el valor esperado.
///
/// # Argumentos
/// * `expected_fp` — Fingerprint anunciado por señalización (SDP).
/// * `remote_fp` — Fingerprint obtenido del certificado durante DTLS.
///
/// # Retorna
/// * `Ok(())` — Fingerprint verificado correctamente.  
/// * `Err(SecurityError)` — Si los valores difieren.
///
pub fn validate_remote_fingerprint(
    expected_fp: &str,
    remote_fp: &str,
) -> Result<(), SecurityError> {
    // Normalizamos: mayúsculas
    let e = expected_fp.trim().to_uppercase();
    let r = remote_fp.trim().to_uppercase();

    if e != r {
        return Err(SecurityError::Validation(format!(
            "Fingerprint no coinciden.\nesperado: {}\nrecibido: {}",
            e, r
        )));
    }

    Ok(())
}

/// Extrae el fingerprint remoto desde una descripción SDP.
///
/// Busca una línea con el formato:
/// `a=fingerprint:<HashFunc> <Fingerprint>`
///
/// # Argumentos
/// * `sdp` — Texto SDP recibido.
///
/// # Retorna
/// * `Ok(String)` — Fingerprint encontrado en la línea `a=fingerprint:`  
/// * `Err(SecurityError)` — Si el atributo no está presente.
///
pub fn parse_fingerprint_from_sdp(sdp: &str) -> Result<String, SecurityError> {
    for line in sdp.lines() {
        if let Some(rest) = line.strip_prefix("a=fingerprint:") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 {
                if !parts[0].eq_ignore_ascii_case("sha-256") {
                    return Err(SecurityError::Validation(format!(
                        "Algoritmo de fingerprint no soportado: {} (se requiere sha-256)",
                        parts[0]
                    )));
                }
                return Ok(parts[1].to_string());
            }
        }
    }
    Err(SecurityError::Validation(
        "Fingerprint no encontrado en SDP".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::security::certificate::generate_or_load_certificate;
    use std::fs;
    use tempfile::tempdir;

    fn generar_ca(temp: &std::path::Path) -> (String, String) {
        use openssl::{
            asn1::Asn1Time,
            hash::MessageDigest,
            pkey::PKey,
            rsa::Rsa,
            x509::extension::{
                AuthorityKeyIdentifier, BasicConstraints, KeyUsage, SubjectKeyIdentifier,
            },
            x509::{X509, X509NameBuilder},
        };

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
            .set_not_before(Asn1Time::days_from_now(0).unwrap().as_ref())
            .unwrap();
        builder
            .set_not_after(Asn1Time::days_from_now(365).unwrap().as_ref())
            .unwrap();

        let bc = BasicConstraints::new().ca().build().unwrap();
        builder.append_extension(bc).unwrap();

        let ku = KeyUsage::new().key_cert_sign().crl_sign().build().unwrap();
        builder.append_extension(ku).unwrap();

        let skid = SubjectKeyIdentifier::new()
            .build(&builder.x509v3_context(None, None))
            .unwrap();
        builder.append_extension(skid).unwrap();

        let akid = AuthorityKeyIdentifier::new()
            .keyid(true)
            .build(&builder.x509v3_context(None, None))
            .unwrap();
        builder.append_extension(akid).unwrap();

        builder.sign(&key, MessageDigest::sha256()).unwrap();
        let cert = builder.build();

        let ca_cert = temp.join("ca_test.pem");
        let ca_key = temp.join("ca_test.key");

        fs::write(&ca_cert, cert.to_pem().unwrap()).unwrap();
        fs::write(&ca_key, key.private_key_to_pem_pkcs8().unwrap()).unwrap();

        (
            ca_cert.to_str().unwrap().to_string(),
            ca_key.to_str().unwrap().to_string(),
        )
    }

    #[test]
    fn test_fingerprint_valid() {
        let temp = tempdir().unwrap();

        let (ca_cert_path, ca_key_path) = generar_ca(temp.path());

        let cert_path = temp.path().join("cert.pem");
        let key_path = temp.path().join("key.pem");

        let (cert, _) = generate_or_load_certificate(
            cert_path.to_str().unwrap(),
            key_path.to_str().unwrap(),
            "ProjectR Client",
            None,
            &ca_cert_path,
            &ca_key_path,
            "localhost",
        )
        .expect("Debe generar cert firmado por CA");

        let fp = compute_fingerprint(&cert).unwrap();

        assert!(validate_remote_fingerprint(&fp, &fp).is_ok());
    }

    #[test]
    fn test_fingerprint_invalid() {
        let err = validate_remote_fingerprint("AA:BB:CC", "11:22:33").unwrap_err();

        match err {
            SecurityError::Validation(_) => {}
            _ => panic!("Debe ser SecurityError::Validation"),
        }
    }

    #[test]
    fn test_parse_fingerprint_rejects_sha1() {
        let sdp = "a=fingerprint:sha-1 AA:BB:CC\n";
        assert!(parse_fingerprint_from_sdp(sdp).is_err());
        let sdp_ok = "a=fingerprint:sha-256 AA:BB:CC\n";
        assert_eq!(parse_fingerprint_from_sdp(sdp_ok).unwrap(), "AA:BB:CC");
    }
}
