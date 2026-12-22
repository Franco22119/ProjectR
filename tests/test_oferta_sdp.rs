use projectr::components::sdp::capabilities::CapacidadesLocales;
use projectr::components::sdp::oferta::crear_oferta;
use projectr::config::SDPConfig;

fn cert_dummy() -> openssl::x509::X509 {
    use openssl::asn1::Asn1Time;
    use openssl::hash::MessageDigest;
    use openssl::pkey::PKey;
    use openssl::rsa::Rsa;
    use openssl::x509::X509Builder;
    use openssl::x509::X509NameBuilder;
    let rsa = Rsa::generate(2048).unwrap();
    let pkey = PKey::from_rsa(rsa).unwrap();
    let mut name_builder = X509NameBuilder::new().unwrap();
    name_builder
        .append_entry_by_text("CN", "localhost")
        .unwrap();
    let name = name_builder.build();
    let mut builder = X509Builder::new().unwrap();
    builder.set_version(2).unwrap();
    builder.set_subject_name(&name).unwrap();
    builder.set_issuer_name(&name).unwrap();
    builder.set_pubkey(&pkey).unwrap();
    builder
        .set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    builder
        .set_not_after(&Asn1Time::days_from_now(365).unwrap())
        .unwrap();
    builder.sign(&pkey, MessageDigest::sha256()).unwrap();
    builder.build()
}

#[test]
fn oferta_tiene_cabecera_basica() {
    let cfg = SDPConfig::default();
    let ice = "
    a=ice-ufrag:u1234\na=ice-pwd:p5678\na=candidate:1 1 udp 2122260223 192.168.0.10 54321 typ host\n
    a=candidate:186.18.92.54:46178:1 1 udp 1694498815 186.18.92.54 46178 typ srflx";

    let caps = CapacidadesLocales::default();

    let cert = cert_dummy();
    let sdp = crear_oferta(&caps, ice, &cfg, &cert).expect("offer");
    println!("SDP generado:\n{}", sdp);

    let mut iterador = sdp.lines();
    assert_eq!(iterador.next().unwrap(), "v=0");

    let o = iterador.next().unwrap();
    // Ejemplo: o= test 123456 654321 IN IP4
    assert!(o.starts_with("o="), "El SDP no contiene línea o=: \n{sdp}");

    assert_eq!(iterador.next().unwrap(), "s=ProjectRTest");
    assert_eq!(iterador.next().unwrap(), "t=0 0");
    assert!(
        sdp.lines().any(|l| l.starts_with("a=group:BUNDLE")),
        "El SDP no contiene a=group:BUNDLE: \n{sdp}"
    );
}
#[test]
fn oferta_incluye_media_video_h264() {
    let cfg = SDPConfig::default();
    let ice = "a=ice-ufrag:u1234\na=ice-pwd:p5678\na=candidate:1 1 udp 2122260223 192.168.0.10 54321 typ host\n";
    let cert = cert_dummy();
    let sdp = crear_oferta(&CapacidadesLocales::default(), ice, &cfg, &cert).unwrap();
    assert!(sdp.contains("m=video 9 UDP/TLS/RTP/SAVPF 97"));
    assert!(sdp.contains("a=mid:0"));
    assert!(sdp.contains("a=rtpmap:97 H264/90000"));
    assert!(sdp.contains("a=rtcp-mux"));
}

#[test]
fn oferta_incluye_dtls_y_ice_placeholder() {
    let cfg = SDPConfig::default();
    let ice = "a=ice-ufrag:u1234\na=ice-pwd:p5678\na=candidate:1 1 udp 2122260223 192.168.0.10 54321 typ host\n";
    let cert = cert_dummy();
    let sdp = crear_oferta(&CapacidadesLocales::default(), ice, &cfg, &cert).unwrap();

    assert!(
        sdp.lines().any(|l| l.starts_with("a=fingerprint:")),
        "falta fingerprint:\n{sdp}"
    );
    assert!(
        sdp.contains("a=setup:actpass"),
        "falta setup actpass:\n{sdp}"
    );

    assert!(sdp.contains("a=ice-ufrag:u1234"), "falta ufrag:\n{sdp}");
    assert!(sdp.contains("a=ice-pwd:p5678"), "falta pwd:\n{sdp}");
    assert!(
        sdp.contains("a=candidate:1 1 udp"),
        "falta candidate base:\n{sdp}"
    );
    assert!(sdp.contains("typ host"), "falta candidate typ host:\n{sdp}");

    if cfg.end_of_candidates {
        assert!(
            sdp.contains("a=end-of-candidates"),
            "falta end-of-candidates:\n{sdp}"
        );
    }
    if cfg.ice_options_trickle {
        assert!(
            sdp.contains("a=ice-options:trickle"),
            "falta ice-options:trickle:\n{sdp}"
        );
    }
}

#[test]
fn oferta_falla_si_no_hay_codecs() {
    let cfg = SDPConfig::default();
    let ice = "a=ice-ufrag:u1234\na=ice-pwd:p5678\na=candidate:1 1 udp 2122260223 192.168.0.10 54321 typ host\n";

    let caps = CapacidadesLocales {
        video_codecs: vec![],
    };
    let cert = cert_dummy();
    let res = crear_oferta(&caps, ice, &cfg, &cert);
    assert!(res.is_err());
}
