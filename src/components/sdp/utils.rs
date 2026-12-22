use rand::Rng;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};

pub fn ip_local() -> std::io::Result<Ipv4Addr> {
    let s = UdpSocket::bind(("0.0.0.0", 0))?;
    s.connect(("8.8.8.8", 80))?;
    match s.local_addr()?.ip() {
        IpAddr::V4(v4) => Ok(v4),
        IpAddr::V6(_) => Err(std::io::Error::other("Solo IPv4 soportado")),
    }
}

pub fn generar_sesion_id() -> u64 {
    rand::rng().random::<u64>()
}

pub fn parsear_ice_info(ice_string: &str) -> (String, String, Vec<String>) {
    let mut ufrag = String::new();
    let mut pwd = String::new();
    let mut candidate = Vec::new();

    for linea in ice_string.lines() {
        let linea = linea.trim();
        if linea.starts_with("a=ice-ufrag:") {
            ufrag = linea.to_string();
        } else if linea.starts_with("a=ice-pwd:") {
            pwd = linea.to_string();
        } else if linea.starts_with("a=candidate:") {
            candidate.push(linea.to_string());
        }
    }

    (ufrag, pwd, candidate)
}

use crate::components::sdp::capabilities::CapacidadesLocales;
use crate::components::sdp::errors::SdpError;
use crate::components::sdp::models::Sdp;
use crate::components::sdp::parse::parse_sdp;
pub fn validar_oferta(oferta_text: &str) -> Result<Sdp, SdpError> {
    let sdp = parse_sdp(oferta_text)?;

    if sdp.medias.is_empty() {
        return Err(SdpError::Vacio);
    }
    let capacidades = CapacidadesLocales::default();
    // Validamos las capacidades de video
    let tiene_video = sdp.medias.iter().any(|m| m.tipo == "video");
    if tiene_video {
        match capacidades.video_codecs.first() {
            Some(v) => v,
            None => return Err(SdpError::SinCapacidades("video_codecs".to_string())),
        };
    } else {
        return Err(SdpError::SinCapacidades("media video".to_string()));
    }

    if sdp.ice_ufrag.is_none() || sdp.ice_pwd.is_none() {
        return Err(SdpError::LineaIncorrecta(
            "Faltan líneas de ICE (ice-ufrag o ice-pwd)".to_string(),
        ));
    }

    if sdp.dtls_fingerprint.is_none() {
        return Err(SdpError::LineaIncorrecta(
            "Falta línea de DTLS fingerprint".to_string(),
        ));
    }

    if sdp.ice_candidates.is_empty() {
        return Err(SdpError::LineaIncorrecta(
            "Faltan líneas de ICE candidates".to_string(),
        ));
    }

    Ok(sdp)
}
