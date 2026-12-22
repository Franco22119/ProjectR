use crate::components::sdp::errors::SdpError;
use crate::components::sdp::models::Fmtp;
use crate::components::sdp::models::Media;
use crate::components::sdp::models::RtpMap;
use crate::components::sdp::models::Sdp;

/// Parsea un texto SDP y construye un estructura 'Sdp'.
///
/// Esta funcion toma el contenido de un archivo o mensaje SDP en formato texto
/// y lo convierte en una estructura 'Sdp' completa
///
/// # Argumentos
///
/// * `sdp_input` - Cadena con el contenido completo del SDP que se desea parsear.
///
/// # Retorna
///
/// Devuelve un `Result` con la estructura 'Sdp' parseada si el formato es valido,
/// o un `SdpError` si se encuentra una linea incorrecta o faltan campos requeridos.
///
/// # Errores
///
/// Puede devolver 'SdpError::LineaIncorrecta' si alguna linea del SDP no cumple
/// con el formato esperado.
///
/// # Ejemplos
///
/// ```rust
/// use projectr::components::sdp::parse::parse_sdp;
///
/// let sdp_text = "\
/// v=0
/// o=- 12345 2 IN IP4 127.0.0.1
/// s=ProjectR
/// t=0 0
/// a=group:BUNDLE 0
/// m=video 9 UDP/TLS/RTP/SAVPF 96
/// a=mid:0
/// a=rtpmap:96 H264/90000
/// ";
///
/// let parsed = parse_sdp(sdp_text).unwrap();
/// assert_eq!(parsed.version.as_deref(), Some("0"));
/// assert_eq!(parsed.medias.len(), 1);
/// ```
///
/// Este ejemplo muestra como convertir un texto SDP en una estructura 'Sdp'
/// para su posterior procesamiento o generacion de respuesta.
pub fn parse_sdp(sdp_input: &str) -> Result<Sdp, SdpError> {
    let mut sdp = Sdp::default();
    let mut media_actual: Option<Media> = None;

    for raw in sdp_input.lines() {
        let line = normalizar_linea(raw);
        if line.is_empty() {
            continue;
        }

        let (clave, valor) = match dividir_en_clave_valor(&line) {
            Some(p) => p,
            None => continue,
        };

        match clave {
            "v" | "o" | "s" | "t" | "c" => parse_linea_sesion(&mut sdp, clave, valor),
            "a" => parse_linea_atributo(&mut sdp, &mut media_actual, valor),
            "m" => agregar_media(&mut sdp, &mut media_actual, valor)?,
            _ => {}
        }
    }

    cerrar_media(&mut sdp, media_actual);
    Ok(sdp)
}

fn normalizar_linea(raw: &str) -> String {
    raw.trim_end_matches(&['\r', '\n'][..]).trim().to_string()
}

fn dividir_en_clave_valor(line: &str) -> Option<(&str, &str)> {
    line.split_once('=')
}

fn parse_linea_sesion(sdp: &mut Sdp, clave: &str, valor: &str) {
    match clave {
        "v" => sdp.version = Some(valor.to_string()),
        "o" => sdp.origen = Some(valor.to_string()),
        "s" => sdp.nombre_session = Some(valor.to_string()),
        "t" => sdp.tiempo = Some(valor.to_string()),
        "c" => sdp.conexion = Some(valor.to_string()),
        _ => {}
    }
}

fn agregar_rtpmap(media_actual: &mut Option<Media>, rhs: &str) {
    let m = match media_actual.as_mut() {
        Some(m) => m,
        None => return,
    };

    let mut it = rhs.splitn(2, char::is_whitespace);
    let pt_s = match it.next() {
        Some(s) if !s.is_empty() => s,
        _ => return,
    };
    let resto = match it.next() {
        Some(s) if !s.is_empty() => s,
        _ => return,
    };

    let pt: u16 = match pt_s.parse() {
        Ok(n) => n,
        Err(_) => return,
    };

    let (nombre, reloj_s) = match resto.split_once('/') {
        Some(pair) => pair,
        None => return,
    };

    let reloj: u32 = match reloj_s.parse() {
        Ok(n) => n,
        Err(_) => return,
    };

    m.rtpmap.push(RtpMap {
        pt,
        nombre: nombre.to_string(),
        reloj,
    });
}

fn agregar_fmtp(media_actual: &mut Option<Media>, rhs: &str) {
    let m = match media_actual.as_mut() {
        Some(m) => m,
        None => return,
    };

    let mut it = rhs.splitn(2, char::is_whitespace);
    let pt_s = match it.next() {
        Some(s) if !s.is_empty() => s,
        _ => return,
    };
    let params = match it.next() {
        Some(s) if !s.is_empty() => s,
        _ => return,
    };

    let pt: u16 = match pt_s.parse() {
        Ok(n) => n,
        Err(_) => return,
    };

    m.fmtp.push(Fmtp {
        pt,
        params: params.to_string(),
    });
}

fn parse_linea_atributo(sdp: &mut Sdp, media_actual: &mut Option<Media>, valor: &str) {
    if valor.starts_with("group:BUNDLE") {
        agregar_bundle_mids(sdp, valor);
    } else if let Some(rest) = valor.strip_prefix("mid:") {
        set_media_mid(media_actual, rest);
    } else if let Some(rest) = valor.strip_prefix("rtpmap:") {
        agregar_rtpmap(media_actual, rest);
    } else if let Some(rest) = valor.strip_prefix("fmtp:") {
        agregar_fmtp(media_actual, rest);
    } else if valor == "rtcp-mux" {
        if let Some(m) = media_actual.as_mut() {
            m.rtcp_mux = true;
        }
    } else if es_direccion(valor) {
        set_media_direccion(media_actual, valor);
    } else if let Some(rest) = valor.strip_prefix("setup:") {
        sdp.dtls_setup = Some(rest.to_string());
    } else if let Some(rest) = valor.strip_prefix("fingerprint:") {
        sdp.dtls_fingerprint = Some(rest.trim().to_string());
    } else if let Some(rest) = valor.strip_prefix("ice-ufrag:") {
        sdp.ice_ufrag = Some(rest.to_string());
    } else if let Some(rest) = valor.strip_prefix("ice-pwd:") {
        sdp.ice_pwd = Some(rest.to_string());
    } else if valor == "ice-options:trickle" {
        sdp.ice_options_trickle = true;
    } else if valor.starts_with("candidate:") {
        let candidate_completo = format!("a={}", valor.trim());
        sdp.ice_candidates.push(candidate_completo);
    } else if valor == "end-of-candidates" {
        sdp.end_of_candidates = true;
    }
}

fn agregar_bundle_mids(sdp: &mut Sdp, valor: &str) {
    for mid in valor.split_whitespace().skip(1) {
        sdp.bundle_mids.push(mid.to_string());
    }
}

fn set_media_mid(media_actual: &mut Option<Media>, mid_val: &str) {
    if let Some(m) = media_actual.as_mut() {
        m.mid = Some(mid_val.to_string());
    }
}

fn es_direccion(v: &str) -> bool {
    matches!(v, "sendrecv" | "sendonly" | "recvonly" | "inactive")
}

fn set_media_direccion(media_actual: &mut Option<Media>, dir: &str) {
    if let Some(m) = media_actual.as_mut() {
        m.direccion = Some(dir.to_string());
    }
}

fn agregar_media(
    sdp: &mut Sdp,
    media_actual: &mut Option<Media>,
    valor: &str,
) -> Result<(), SdpError> {
    if let Some(prev) = media_actual.take() {
        sdp.medias.push(prev);
    }
    let nueva = parsear_linea_media(valor)?;
    *media_actual = Some(nueva);
    Ok(())
}

fn parsear_linea_media(valor: &str) -> Result<Media, SdpError> {
    let mut it = valor.split_whitespace();
    let tipo = it
        .next()
        .ok_or_else(|| SdpError::LineaIncorrecta("m=: falta tipo de medio".into()))?
        .to_string();

    let puerto = it
        .next()
        .ok_or_else(|| SdpError::LineaIncorrecta("m=: falta puertoo".into()))?
        .to_string();

    let proto = it
        .next()
        .ok_or_else(|| SdpError::LineaIncorrecta("m=: falta protocolo".into()))?
        .to_string();

    let mut pts = Vec::<u16>::new();
    for t in it {
        match t.parse::<u16>() {
            Ok(pt) => pts.push(pt),
            Err(_) => {
                return Err(SdpError::LineaIncorrecta(format!(
                    "m=: payload type inválido '{}'",
                    t
                )));
            }
        }
    }
    Ok(Media {
        tipo,
        puerto,
        proto,
        pts,
        ..Default::default()
    })
}

fn cerrar_media(sdp: &mut Sdp, media_actual: Option<Media>) {
    if let Some(m) = media_actual {
        sdp.medias.push(m);
    }
}
