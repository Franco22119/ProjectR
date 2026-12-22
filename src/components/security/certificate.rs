use crate::components::security::errors::SecurityError;
use openssl::{
    asn1::{Asn1Integer, Asn1Time},
    bn::BigNum,
    hash::MessageDigest,
    pkey::{PKey, Private},
    rsa::Rsa,
    x509::{
        X509, X509NameBuilder, X509Req,
        extension::{BasicConstraints, ExtendedKeyUsage, KeyUsage, SubjectAlternativeName},
    },
};
use std::{fs, path::Path};

fn random_serial() -> Result<Asn1Integer, SecurityError> {
    let mut bn = BigNum::new()?;
    bn.rand(128, openssl::bn::MsbOption::MAYBE_ZERO, false)?;
    Ok(bn.to_asn1_integer()?)
}

/// Genera un certificado X.509 autofirmado efímero para DTLS P2P (RFC 8122),
/// sin requerir acceso a la clave privada de ninguna CA.
pub fn generate_ephemeral_dtls_cert() -> Result<(X509, PKey<Private>), SecurityError> {
    let rsa = Rsa::generate(2048)?;
    let pkey = PKey::from_rsa(rsa)?;

    let mut name_builder = X509NameBuilder::new()?;
    name_builder.append_entry_by_text("CN", "ProjectR DTLS Peer")?;
    let name = name_builder.build();

    let mut builder = X509::builder()?;
    builder.set_version(2)?;
    let serial = random_serial()?;
    builder.set_serial_number(serial.as_ref())?;
    builder.set_subject_name(&name)?;
    builder.set_issuer_name(&name)?;
    builder.set_pubkey(&pkey)?;
    builder.set_not_before(Asn1Time::days_from_now(0)?.as_ref())?;
    builder.set_not_after(Asn1Time::days_from_now(30)?.as_ref())?;

    let bc = BasicConstraints::new().build()?;
    builder.append_extension(bc)?;
    let ku = KeyUsage::new()
        .digital_signature()
        .key_encipherment()
        .build()?;
    builder.append_extension(ku)?;
    let eku = ExtendedKeyUsage::new()
        .server_auth()
        .client_auth()
        .build()?;
    builder.append_extension(eku)?;

    builder.sign(&pkey, MessageDigest::sha256())?;
    Ok((builder.build(), pkey))
}

/// Genera o carga un certificado y lo firma con la CA existente
/// `ca_cert_path` y `ca_key_path` son los archivos de la CA ya creada
pub fn generate_or_load_certificate(
    cert_path: &str,
    key_path: &str,
    name_v: &str,
    lan_ip: Option<&str>,
    ca_cert_path: &str,
    ca_key_path: &str,
    dns: &str,
) -> Result<(X509, PKey<Private>), SecurityError> {
    // Si ya existe, lo cargamos
    if Path::new(cert_path).exists() && Path::new(key_path).exists() {
        let cert_pem = fs::read(cert_path)?;
        let key_pem = fs::read(key_path)?;
        return Ok((
            X509::from_pem(&cert_pem)?,
            PKey::private_key_from_pem(&key_pem)?,
        ));
    }

    let rsa = Rsa::generate(2048)?;
    let pkey = PKey::from_rsa(rsa)?;

    let mut name_builder = X509NameBuilder::new()?;
    name_builder.append_entry_by_text("CN", name_v)?;
    let name = name_builder.build();

    let mut csr_builder = X509Req::builder()?;
    csr_builder.set_subject_name(&name)?;
    csr_builder.set_pubkey(&pkey)?;

    let mut san = SubjectAlternativeName::new();
    san.dns(dns);
    san.ip("127.0.0.1");
    if let Some(ip) = lan_ip {
        san.ip(ip);
    }
    let csr = csr_builder.build();
    let mut x509_builder = X509::builder()?;

    let ca_cert_pem = fs::read(ca_cert_path)?;
    let ca_cert = X509::from_pem(&ca_cert_pem)?;
    let ca_key_pem = fs::read(ca_key_path)?;
    let ca_key = PKey::private_key_from_pem(&ca_key_pem)?;

    x509_builder.set_version(2)?;
    let serial = random_serial()?;
    x509_builder.set_serial_number(serial.as_ref())?;
    x509_builder.set_subject_name(csr.subject_name())?;
    x509_builder.set_issuer_name(ca_cert.subject_name())?;
    x509_builder.set_pubkey(&pkey)?;
    x509_builder.set_not_before(Asn1Time::days_from_now(0)?.as_ref())?;
    x509_builder.set_not_after(Asn1Time::days_from_now(365)?.as_ref())?;

    let bc = BasicConstraints::new().build()?;
    x509_builder.append_extension(bc)?;
    let ku = KeyUsage::new()
        .digital_signature()
        .key_encipherment()
        .build()?;
    x509_builder.append_extension(ku)?;
    let eku = ExtendedKeyUsage::new()
        .server_auth()
        .client_auth()
        .build()?;
    x509_builder.append_extension(eku)?;

    let san_ext = san.build(&x509_builder.x509v3_context(Some(&ca_cert), None))?;
    x509_builder.append_extension(san_ext)?;

    x509_builder.sign(&ca_key, MessageDigest::sha256())?;
    let cert = x509_builder.build();

    if let Some(parent) = Path::new(cert_path).parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = Path::new(key_path).parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(cert_path, cert.to_pem()?)?;
    fs::write(key_path, pkey.private_key_to_pem_pkcs8()?)?;

    Ok((cert, pkey))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openssl::{
        hash::MessageDigest,
        pkey::PKey,
        rsa::Rsa,
        x509::{X509, X509NameBuilder},
    };
    use std::fs;
    use tempfile::tempdir;

    fn generar(dir: &std::path::Path) -> (String, String) {
        use openssl::{
            asn1::Asn1Time,
            x509::extension::{
                AuthorityKeyIdentifier, BasicConstraints, KeyUsage, SubjectKeyIdentifier,
            },
        };
        let rsa = Rsa::generate(2048).unwrap();
        let key = PKey::from_rsa(rsa).unwrap();
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "Test CA").unwrap();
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
        let ca_cert = builder.build();
        let ca_cert_path = dir.join("ca_cert.pem");
        let ca_key_path = dir.join("ca_key.pem");

        fs::write(&ca_cert_path, ca_cert.to_pem().unwrap()).unwrap();
        fs::write(&ca_key_path, key.private_key_to_pem_pkcs8().unwrap()).unwrap();

        (
            ca_cert_path.to_string_lossy().to_string(),
            ca_key_path.to_string_lossy().to_string(),
        )
    }

    #[test]
    fn test_generate_new_certificate() {
        let temp = tempdir().unwrap();
        let cert_path = temp.path().join("cert.pem");
        let key_path = temp.path().join("key.pem");

        let (ca_cert, ca_key) = generar(temp.path());

        let (cert, key) = generate_or_load_certificate(
            cert_path.to_str().unwrap(),
            key_path.to_str().unwrap(),
            "projectr",
            Some("192.168.1.10"),
            &ca_cert,
            &ca_key,
            "localhost",
        )
        .expect("debería generar cert nuevo");

        assert!(cert_path.exists());
        assert!(key_path.exists());
        cert.public_key().unwrap();
        cert.verify(&key).expect("key debe verificar cert");
    }
}
