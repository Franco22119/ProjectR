use crate::components::sdp::capabilities::{CapacidadesLocales, VideoCodec};
use crate::components::sdp::errors::SdpError;
use crate::components::sdp::models::Fmtp;
use crate::components::sdp::models::Media;
use crate::components::sdp::models::RtpMap;
use crate::components::sdp::models::Sdp;
use crate::components::sdp::utils::{generar_sesion_id, ip_local, parsear_ice_info};
use crate::components::security::fingerprint::compute_fingerprint;
use crate::config::SDPConfig as Config;
use openssl::x509::X509;
use std::net::Ipv4Addr;

/// Genera una respuesta SDP (Session Description Protocol) a partir de una oferta recibida.
///
/// Esta funcion construye la answer SDPp segun el protocolo WebRTC,
/// negociando los codecs y parametros de sesion en base a la oferta del SDP.
/// Incluye los atributos de sesion, los medios aceptados, las credenciales ICE y la configuracion DTLS.
///
/// # Argumentos
///
/// * `oferta` - Estructura `Sdp` que representa la oferta remota recibida.
/// * `local` - Capacidades locales (`CapacidadesLocales`) del agente,
///   usadas para determinar los codecs soportados (actualmente H264).
/// * `ice_string` - Cadena de texto con la informacion ICE local, que contiene las lineas:
///   `a=ice-ufrag`, `a=ice-pwd` y `a=candidate`.
/// * `cfg` - Configuracion local (`Config`) que define los parametros de sesion, red, DTLS, etc.
///
/// # Retorna
///
/// Devuelve un `Result` que contiene la cadena SDP generada (`String`) si la respuesta fue creada correctamente,
/// o un `SdpError` en caso de error.
///
/// # Errores
///
/// Puede devolver un `SdpError` si ocurre un problema al generar el SDP,
/// por ejemplo si no se detecta soporte de codec compatible o si falla la configuracion.
///
/// # Ejemplos
///
/// ```ignore
/// use projectr::components::sdp::respuesta::crear_respuesta;
/// use projectr::components::sdp::capabilities::CapacidadesLocales;
/// use projectr::components::sdp::parse::parse_sdp;
/// use projectr::config::SDPConfig;
///
/// // Cargar configuración y capacidades locales
/// let local = CapacidadesLocales::default();
///
/// // Oferta mínima válida
/// let oferta_text = "\
/// v=0
/// o=- 1 0 IN IP4 0.0.0.0
/// s=ProjectR
/// t=0 0
/// a=group:BUNDLE 0
/// m=video 9 UDP/TLS/RTP/SAVPF 97
/// a=mid:0
/// a=rtpmap:97 H264/90000
/// a=rtcp-mux
/// ";
/// let oferta = parse_sdp(oferta_text).unwrap();
///
/// let ice = "\
/// a=ice-ufrag:u1234
/// a=ice-pwd:p5678
/// a=candidate:1 1 udp 2122260223 192.168.0.10 54321 typ host";
///
/// let respuesta = crear_respuesta(&oferta, &local, ice, &SDPConfig::default(), cert).unwrap();
/// println!("{}", respuesta);
/// ```
///
/// Este ejemplo muestra como generar una **respuesta SDP** compatible con WebRTC
/// a partir de una oferta y de la configuracion local del agente.
pub fn crear_respuesta(
    oferta: &Sdp,
    local: &CapacidadesLocales,
    ice_string: &str,
    cfg: &Config,
    cert: &X509,
) -> Result<String, SdpError> {
    let mut soporta_h264 = false;
    for codec in &local.video_codecs {
        match codec {
            VideoCodec::H264 => soporta_h264 = true,
        }
    }

    let mut salida = String::new();

    escribir_session(&mut salida, cfg);

    escribir_bundle(oferta, &mut salida);

    for m in &oferta.medias {
        match m.tipo.as_str() {
            "video" => {
                escribir_media_video_respuesta(&mut salida, m, soporta_h264)?;
            }
            _ => {
                salida.push_str(&formatear_media_rechazada(&m.tipo, &m.proto, &m.pts));
            }
        }
    }

    let (ufrag, pwd, candidate) = parsear_ice_info(ice_string);

    // Alinear a=setup con IceAgent: offerer/controlling = DTLS client, answerer/controlled = DTLS server
    let setup_role = match oferta.dtls_setup.as_deref() {
        Some("active") => "passive",
        Some("passive") => "active",
        Some("actpass") | None => "passive",
        Some(_) => "passive",
    };

    //ICE DTLS
    escribir_dtls_ice(&mut salida, &ufrag, &pwd, &candidate, cfg, setup_role, cert)?;

    Ok(salida)
}

fn escribir_session(salida: &mut String, cfg: &Config) {
    salida.push_str("v=0\n");

    let sesion_id = generar_sesion_id();
    let sesion_version: u64 = 0;
    let addr: Ipv4Addr = match ip_local() {
        Ok(ip) => ip,
        Err(e) => {
            eprintln!("Error al obtener IP local: {}", e);
            Ipv4Addr::UNSPECIFIED
        }
    };
    salida.push_str(&format!(
        "o={} {} {} {} {} {}\n",
        cfg.origin_username, sesion_id, sesion_version, cfg.net_type, cfg.addr_type, addr
    ));

    salida.push_str(&format!("s={}\n", cfg.session_name));
    salida.push_str("t=0 0\n");
}

fn escribir_bundle(oferta: &Sdp, salida: &mut String) {
    if !oferta.bundle_mids.is_empty() {
        salida.push_str("a=group:BUNDLE");
        for mid in &oferta.bundle_mids {
            salida.push(' ');
            salida.push_str(mid);
        }
        salida.push('\n');
    }
}

fn escribir_dtls_ice(
    out: &mut String,
    ufrag: &str,
    pwd: &str,
    candidates: &[String],
    cfg: &Config,
    setup_role: &str,
    cert: &X509,
) -> Result<(), SdpError> {
    let fingerprint = compute_fingerprint(cert)
        .map_err(|e| SdpError::Fingerprint(format!("Fingerprint error: {}", e)))?;

    out.push_str(&format!("a=fingerprint:sha-256 {}\n", fingerprint));
    out.push_str(&format!("a=setup:{}\n", setup_role));

    out.push_str(&format!("{}\n", ufrag));
    out.push_str(&format!("{}\n", pwd));

    for cand in candidates {
        out.push_str(cand);
        out.push('\n');
    }

    if cfg.ice_options_trickle {
        out.push_str("a=ice-options:trickle\n");
    }
    if cfg.end_of_candidates {
        out.push_str("a=end-of-candidates\n");
    }

    Ok(())
}

// Si no hay match de codecs →rechazaa
// Si hay match → respeta prot, usa puerto 9, y mantiene el PT
fn escribir_media_video_respuesta(
    salida: &mut String,
    oferta_media: &Media,
    soporta_h264: bool,
) -> Result<(), SdpError> {
    //chequeamos que la offer tenga h264
    let h264 = if soporta_h264 {
        elegir_h264_de_oferta(oferta_media)
    } else {
        None
    };

    match h264 {
        Some((pt, rtpmap, fmtp)) => {
            salida.push_str(&format!("m=video {} {} {}\n", 9, oferta_media.proto, pt));

            if let Some(mid) = &oferta_media.mid {
                salida.push_str(&format!("a=mid:{}\n", mid));
            } else {
                salida.push_str("a=mid:0\n");
            }

            let direc = match oferta_media.direccion.as_deref() {
                Some("sendonly") => "recvonly",
                Some("recvonly") => "sendonly",
                Some("inactive") => "inactive",
                _ => "sendrecv",
            };

            salida.push_str(&format!("a={}\n", direc));

            // WebRTC exige rtcp-mux, en tonces lo colocamos igual
            salida.push_str("a=rtcp-mux\n");

            salida.push_str(&format!(
                "a=rtpmap:{} {}/{}\n",
                rtpmap.pt, rtpmap.nombre, rtpmap.reloj
            ));

            if let Some(f) = fmtp {
                salida.push_str(&format!("a=fmtp:{} {}\n", f.pt, f.params));
            }

            Ok(())
        }

        None => {
            salida.push_str(&formatear_media_rechazada(
                &oferta_media.tipo,
                &oferta_media.proto,
                &oferta_media.pts,
            ));
            Ok(())
        }
    }
}

fn elegir_h264_de_oferta(m: &Media) -> Option<(u16, &RtpMap, Option<&Fmtp>)> {
    for r in &m.rtpmap {
        if (r.nombre == "H264" || r.nombre.eq_ignore_ascii_case("h264")) && m.pts.contains(&r.pt) {
            let fmtp = m.fmtp.iter().find(|f| f.pt == r.pt);
            return Some((r.pt, r, fmtp));
        }
    }
    None
}
fn formatear_media_rechazada(tipo: &str, proto: &str, pts: &[u16]) -> String {
    if pts.is_empty() {
        format!("m={} 0 {}\n", tipo, proto)
    } else {
        let lista = pts
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        format!("m={} 0 {} {}\n", tipo, proto, lista)
    }
}
