use crate::components::sdp::capabilities::{CapacidadesLocales, VideoCodec};
use crate::components::sdp::errors::SdpError;
use crate::components::sdp::utils::{generar_sesion_id, ip_local, parsear_ice_info};
use crate::components::security::fingerprint::compute_fingerprint;
use crate::config::SDPConfig as Config;
use openssl::x509::X509;
use std::net::Ipv4Addr;

fn escribir_info_de_video(salida: &mut String, video_codecs: &VideoCodec, cfg: &Config, mid: &str) {
    match video_codecs {
        VideoCodec::H264 => {
            let medio = "video";
            let puerto = 9;
            let estandar = cfg.media_video_proto.as_str();
            let pt = cfg.pt_h264;

            salida.push_str(&format!("m={} {} {} {}\n", medio, puerto, estandar, pt));
            salida.push_str(&format!("a=mid:{}\n", mid));
            salida.push_str(&format!("a=rtpmap:{} H264/{}\n", pt, cfg.h264_clock));

            if let Some(fmtp) = cfg.h264_fmtp.as_deref() {
                salida.push_str(&format!("a=fmtp:{} {}\n", pt, fmtp));
            }

            salida.push_str("a=rtcp-mux\n");
            salida.push_str(&format!("a={}\n", cfg.direction_video.as_str()));
        }
    }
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

fn escribir_dtls_ice(
    salida: &mut String,
    ice_info: &str,
    cfg: &Config,
    cert: &X509,
) -> Result<(), SdpError> {
    let fingerprint = compute_fingerprint(cert)
        .map_err(|e| SdpError::Fingerprint(format!("Fingerprint error: {}", e)))?;
    //dtls
    salida.push_str(&format!("a=fingerprint:sha-256 {}\n", fingerprint));
    salida.push_str("a=setup:actpass\n");

    //ICE

    let (ufrag, pwd, candidate) = parsear_ice_info(ice_info);

    salida.push_str(&format!("{}\n", ufrag));
    salida.push_str(&format!("{}\n", pwd));

    for cand in candidate.iter() {
        salida.push_str(&format!("{}\n", cand));
    }

    if cfg.ice_options_trickle {
        salida.push_str("a=ice-options:trickle\n");
    }
    if cfg.end_of_candidates {
        salida.push_str("a=end-of-candidates\n");
    }
    Ok(())
}

fn escribir_bundle(salida: &mut String, mids: &[String]) {
    if mids.is_empty() {
        return;
    }
    salida.push_str("a=group:BUNDLE");
    for mid in mids {
        salida.push(' ');
        salida.push_str(mid);
    }
    salida.push('\n');
}

/// Genera una oferta SDP a partir de las capacidades locales,
/// información ICE y configuracion general.
///
/// La oferta incluye la descripcion de sesion, la informacion de media
// los atributos de BUNDLE, ICE y DTLS, respetando la estructura
/// esperada por el protocolo WebRTC.
///
/// # Argumentos
///
/// * `local` - Estructura con las capacidades locales (`CapacidadesLocales`),
///   que define los codecs disponibles.
/// * `ice_info` - Cadena que contiene la información ICE local, incluyendo
///   `ufrag`, `pwd` y `candidate`.
/// * `cfg` - Configuracion del agente local (`Config`), con parametros de red,
///   DTLS, puertos, etc.
///
/// # Retorna
///
/// Retorna un `Result` con el SDP generado como `String` si la operación fue exitosa,
/// o un `SdpError` si no existen capacidades locales de video.
///
/// # Errores
///
/// Devuelve `SdpError::SinCapacidades("video_codecs")` si no se encuentra ningun
/// codec de video disponible.
///
/// # Ejemplos
///
/// ```ignore
/// use projectr::components::sdp::oferta::crear_oferta;
/// use projectr::components::sdp::capabilities::CapacidadesLocales;
/// use projectr::config::SDPConfig;
///
/// let local = CapacidadesLocales::default();
/// let ice_info = "\
/// a=ice-ufrag:u1234
/// a=ice-pwd:p5678
/// a=candidate:1 1 udp 2122260223 192.168.0.10 54321 typ host";
///
/// let sdp = crear_oferta(&local, ice_info, &SDPConfig::default(), cert);
/// match sdp {
///     Ok(texto) => println!("{}", texto),
///     Err(err) => eprintln!("Error creando oferta: {:?}", err),
/// }
/// ```
///
/// Este ejemplo muestra cómo generar una oferta SDP valida a partir de los
/// parametros locales y de red.
pub fn crear_oferta(
    local: &CapacidadesLocales,
    ice_info: &str,
    cfg: &Config,
    cert: &X509,
) -> Result<String, SdpError> {
    let video_codecs = match local.video_codecs.first() {
        Some(v) => v,
        None => return Err(SdpError::SinCapacidades("video_codecs".to_string())),
    };

    let mut salida = String::new();

    escribir_session(&mut salida, cfg);

    let mid_video = "0";
    let mids: Vec<String> = vec![mid_video.to_string()];
    // RFC 5888/8843: a=group:BUNDLE a nivel sesión antes de m=
    escribir_bundle(&mut salida, &mids);

    escribir_info_de_video(&mut salida, video_codecs, cfg, mid_video);

    escribir_dtls_ice(&mut salida, ice_info, cfg, cert)?;

    Ok(salida)
}
