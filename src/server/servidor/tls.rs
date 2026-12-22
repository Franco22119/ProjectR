use crate::components::security::certificate::generate_or_load_certificate;
use crate::config::ServerConfig as sv;
use crate::server::servidor::errors::TlsError;
use rustls::RootCertStore;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{ServerConfig as RustlsServerConfig, pki_types::pem::PemObject};
use std::fs;
use std::{io::BufReader, sync::Arc};

/// Construye la configuración TLS para el servidor.
pub fn build_tls_config_server(cfg: &sv) -> Result<Arc<RustlsServerConfig>, TlsError> {
    // Generamos o cargamos el certificado y la clave privada del servidor
    let (cert, key) = generate_or_load_certificate(
        &cfg.cert_path,
        &cfg.key_path,
        &cfg.server_name,
        Some(&cfg.ip),
        &cfg.ca_crt_path,
        &cfg.ca_key_path,
        &cfg.dns,
    )
    .map_err(|e| TlsError::CertificateLoadFailed(format!("{:?}", e)))?;

    // Aprovisionar certificado de cliente si no existe (evita distribuir ca.key al cliente)
    if cfg.cert_path.ends_with("server.crt") {
        let cert_dir = std::path::Path::new(&cfg.cert_path).parent();
        if let Some(dir) = cert_dir {
            let client_crt = dir.join("client.crt");
            let client_key = dir.join("client.key");
            if !client_crt.exists() || !client_key.exists() {
                let _ = generate_or_load_certificate(
                    &client_crt.to_string_lossy(),
                    &client_key.to_string_lossy(),
                    "ProjectR Client",
                    None,
                    &cfg.ca_crt_path,
                    &cfg.ca_key_path,
                    &cfg.dns,
                );
            }
        }
    }

    // Pasamos el CERT del server a DER
    let server_cert_der = cert
        .to_der()
        .map_err(|e| TlsError::CertificateLoadFailed(format!("Cert to DER failed: {:?}", e)))?;
    let cert_chain = vec![CertificateDer::from(server_cert_der)];

    // Pasamos la KEY del server a DER
    let server_key_pem = key
        .private_key_to_pem_pkcs8()
        .map_err(|e| TlsError::PrivateKeyLoadFailed(format!("Client key PEM fail: {:?}", e)))?;
    let mut key_reader = BufReader::new(&server_key_pem[..]);
    let key_der = PrivateKeyDer::from_pem_reader(&mut key_reader).map_err(|e| {
        TlsError::PrivateKeyLoadFailed(format!("Client key DER parse fail: {:?}", e))
    })?;

    // Crear store de raices para confiar en los clientes de la lista
    let mut root_store = RootCertStore::empty();
    let client_cert_path = &cfg.ca_crt_path;
    let pem = fs::read(client_cert_path)
        .map_err(|e| TlsError::CertificateLoadFailed(format!("client cert load fail: {:?}", e)))?;

    let certs: Vec<CertificateDer> = CertificateDer::pem_slice_iter(&pem)
        .collect::<Result<_, _>>()
        .map_err(|e| TlsError::CertificateLoadFailed(format!("client cert parse fail: {:?}", e)))?;

    for cert in certs {
        root_store.add(cert).map_err(|e| {
            TlsError::CertificateLoadFailed(format!("Root store add fail: {:?}", e))
        })?;
    }

    // Armar el verifier
    let verifier = WebPkiClientVerifier::builder(Arc::new(root_store))
        .build()
        .map_err(|e| {
            TlsError::CertificateLoadFailed(format!("Verificar fallo al build: {:?}", e))
        })?;

    // Crear config TLS
    let cfg = RustlsServerConfig::builder()
        .with_client_cert_verifier(verifier)
        .with_single_cert(cert_chain, key_der)
        .map_err(|e| TlsError::PrivateKeyLoadFailed(format!("{:?}", e)))?;

    Ok(Arc::new(cfg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openssl::asn1::Asn1Time;
    use openssl::hash::MessageDigest;
    use openssl::pkey::PKey;
    use openssl::rsa::Rsa;
    use openssl::x509::extension::{BasicConstraints, KeyUsage};
    use openssl::x509::{X509, X509NameBuilder};

    #[test]
    fn test_build_tls_config() {
        let temp = tempfile::tempdir().unwrap();
        let rsa = Rsa::generate(2048).unwrap();
        let ca_key = PKey::from_rsa(rsa).unwrap();
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "TestCA").unwrap();
        let name = name.build();
        let mut b = X509::builder().unwrap();
        b.set_version(2).unwrap();
        b.set_subject_name(&name).unwrap();
        b.set_issuer_name(&name).unwrap();
        b.set_pubkey(&ca_key).unwrap();
        b.set_not_before(Asn1Time::days_from_now(0).unwrap().as_ref())
            .unwrap();
        b.set_not_after(Asn1Time::days_from_now(365).unwrap().as_ref())
            .unwrap();
        b.append_extension(BasicConstraints::new().ca().build().unwrap())
            .unwrap();
        b.append_extension(
            KeyUsage::new()
                .key_cert_sign()
                .crl_sign()
                .build()
                .unwrap(),
        )
        .unwrap();
        b.sign(&ca_key, MessageDigest::sha256()).unwrap();
        let ca_cert = b.build();

        let ca_crt_path = temp.path().join("ca.crt");
        let ca_key_path = temp.path().join("ca.key");
        let cert_path = temp.path().join("server.crt");
        let key_path = temp.path().join("server.key");
        fs::write(&ca_crt_path, ca_cert.to_pem().unwrap()).unwrap();
        fs::write(&ca_key_path, ca_key.private_key_to_pem_pkcs8().unwrap()).unwrap();

        let cfg = sv {
            ca_crt_path: ca_crt_path.to_string_lossy().to_string(),
            ca_key_path: ca_key_path.to_string_lossy().to_string(),
            cert_path: cert_path.to_string_lossy().to_string(),
            key_path: key_path.to_string_lossy().to_string(),
            ..sv::default()
        };
        let result = build_tls_config_server(&cfg);
        assert!(result.is_ok(), "Fallo el config TLS: {:?}", result.err());
    }
}
