use crate::components::connecting::errors::CandidatesError;
use crate::config::ICEConfig;
use local_ip_address::local_ip;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::Arc;
// Funciones STUN para obtener candidatos server reflexive
use crate::components::connecting::connectivity_checks::read_binding_response_simple;
use crate::components::connecting::connectivity_checks::send_binding_request_simple_inicial;
use std::net::ToSocketAddrs;

// Definición de las estructuras y funciones relacionadas con los candidatos ICE, de acuerdo al estandar RFC 8445.

/// Candidate Types, solamente host pero existen otros que usaremos a futuro, como STUN.
/// Utilizado para los candidatos y comprobaciones de testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandType {
    Host,
    ServerReflexive,
    // Relayed(TURN) -> No implementado en este proyecto.
}

/// Estructura que representa un candidato ICE.
///
/// Contiene la información necesaria para identificar y utilizar el candidato en el proceso ICE.
///
/// # Campos
/// * `foundation`: String arbitrario para agrupar candidatos similares.
/// * `component_id`: ID del componente (1 para RTP, 2 para RTCP).
/// * `transport`: Protocolo de transporte ("UDP" o "TCP", pero para el proyecto solo UDP).
/// * `priority`: Prioridad del candidato.
/// * `ip`: Dirección IP.
/// * `port`: Puerto.
/// * `cand_type`: Tipo de candidato, solo host de momento.
/// * `base`: Dirección de origen del candidato, para host es el mismo transporte.  

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    foundation: String,
    pub component_id: u16,
    pub transport: String,
    pub priority: u32,
    pub ip: Ipv4Addr,
    pub port: u16,
    pub cand_type: CandType,
    base: Option<String>,
}

impl Candidate {
    /// Constructor para crear un nuevo candidato ICE.
    pub fn new(
        component_id: u16,
        transport: String,
        ip: Ipv4Addr,
        port: u16,
        cand_type: CandType,
        base: Option<String>,
    ) -> Self {
        // Calculo la prioridad del candidato, consultar el local_pref
        let priority = calcular_prioridad(&cand_type, 65535, component_id);
        Candidate {
            foundation: format!("{}:{}:{}", ip, port, component_id), // Generar una fundación con IP, puerto y componente
            component_id,
            transport,
            priority,
            ip,
            port,
            cand_type,
            base,
        }
    }

    /// Crea un candidato a partir de una línea SDP.
    ///
    /// # Ejemplo
    /// // No incluye un sdp completo y es unicamente demostrativo.
    ///
    /// let sdp_line = "a=candidate:<base> <component_id> <transport> <priority> <ip> <port> typ <type>";
    ///
    /// let candidate = Candidate::new_from_sdp(sdp_line).unwrap();
    pub fn new_from_sdp(linea: &str) -> Result<Self, CandidatesError> {
        let content = linea.strip_prefix("a=candidate:").ok_or_else(|| {
            CandidatesError::InvalidCandidateFormat(format!("Falta prefijo a=candidate: {}", linea))
        })?;
        let parts: Vec<&str> = content.split_whitespace().collect();
        if parts.len() < 8 {
            return Err(CandidatesError::InvalidCandidateFormat(format!(
                "Línea SDP incompleta: {}",
                linea
            )));
        }
        let base = parts[0].to_string();
        let component_id: u16 = parts[1].parse()?;
        let transport = parts[2].to_string();
        let priority: u32 = parts[3].parse()?;
        let ip: Ipv4Addr = parts[4].parse()?;
        let port: u16 = parts[5].parse()?;
        let typ = parts[6];
        if typ != "typ" {
            return Err(CandidatesError::InvalidCandidateFormat(format!(
                "Falta 'typ' en línea: {}",
                linea
            )));
        }
        let cand_type = match parts[7] {
            "host" => CandType::Host,
            "srflx" => CandType::ServerReflexive,
            _ => {
                return Err(CandidatesError::InvalidCandidateFormat(format!(
                    "Unicamente tipo host y srflx implementados: {}",
                    linea
                )));
            }
        };
        Ok(Candidate {
            foundation: format!("{}:{}:{}", ip, port, component_id), // Generar una fundación con IP, puerto y componente
            component_id,
            transport: transport.to_uppercase(),
            priority,
            ip,
            port,
            cand_type,
            base: Some(base),
        })
    }

    /// Genera la línea SDP para este candidato.
    pub fn to_sdp(&self) -> String {
        format!(
            "a=candidate:{} {} {} {} {} {} typ {}",
            self.foundation,
            self.component_id,
            self.transport.to_lowercase(),
            self.priority,
            self.ip,
            self.port,
            match self.cand_type {
                CandType::Host => "host",
                CandType::ServerReflexive => "srflx",
            }
        )
    }
}

/// Función para calcular la prioridad de un candidato ICE según el estándar ICE 8445. En este caso,
///
/// solo contemplo el caso del Host y le asigno la máxima prioridad posible.
///
/// La fórmula es: (2^24 * type_pref) + (2^8 * local_pref) + (256 - component_id).
///
/// El type_pref depende del tipo de candidato, para host es 126.
///
/// El local_pref es un valor entre 0 y 65535.
///
/// El component_id es 1 para RTP y 2 para RTCP.
fn calcular_prioridad(cand_type: &CandType, local_pref: u16, component_id: u16) -> u32 {
    let type_pref = match cand_type {
        CandType::Host => 126,
        CandType::ServerReflexive => 100,
    };
    (1 << 24) * type_pref + (1 << 8) * local_pref as u32 + (256 - component_id as u32)
}

/// Obtiene los candidatos locales del host. Actualmente solo obtiene un candidato host con la IP local y un puerto dinámico.
pub fn obtener_local_candidates(
    config: Arc<ICEConfig>,
) -> Result<(UdpSocket, Vec<Candidate>), CandidatesError> {
    let mut candidatos = Vec::new();

    let local_ip = local_ip().map_err(|e| CandidatesError::LocalCandidateError(e.to_string()))?;
    let local_ip = match local_ip {
        IpAddr::V4(ipv4) => ipv4,
        IpAddr::V6(_) => {
            return Err(CandidatesError::LocalCandidateError(
                "Solo se soportan IPs IPv4".to_string(),
            ));
        }
    };
    let socket = UdpSocket::bind((local_ip, 0))
        .map_err(|e| CandidatesError::SocketLocalCandidateError(e.to_string()))?;
    let local_port = socket
        .local_addr()
        .map_err(|e| CandidatesError::SocketLocalCandidateError(e.to_string()))?
        .port();

    let local_candidate = obtener_candidato_host(local_ip, local_port)?;
    candidatos.push(local_candidate);

    if let Ok(stun_candidate) = obtener_candidato_stun(local_ip, &socket, config) {
        candidatos.push(stun_candidate);
    }

    Ok((socket, candidatos))
}

/// Obtiene un candidato host utilizando la IP local y un puerto dinámico.
fn obtener_candidato_host(
    local_ip: Ipv4Addr,
    local_port: u16,
) -> Result<Candidate, CandidatesError> {
    let local_candidate = Candidate::new(
        1,
        "UDP".to_string(),
        local_ip,
        local_port,
        CandType::Host,
        None,
    );
    Ok(local_candidate)
}

/// Obtiene un candidato server reflexive utilizando un servidor STUN definedo en la configuración ICE.
/// Realiza una solicitud de binding request STUN simple (solo header) y obtiene la dirección IP y puerto devueltos por el servidor STUN.
/// Crea el candidato server reflexive con esa información.
fn obtener_candidato_stun(
    local_ip: Ipv4Addr,
    socket: &UdpSocket,
    config: Arc<ICEConfig>,
) -> Result<Candidate, CandidatesError> {
    socket
        .set_read_timeout(Some(config.stun_read_timeout))
        .map_err(|e| CandidatesError::STUNCandidateError(e.to_string()))?;

    let socket_addr = (config.stun_server.trim_matches('"'))
        .to_socket_addrs()
        .map_err(|e| {
            CandidatesError::STUNCandidateError(format!("Error resolviendo STUN al parsear: {}", e))
        })?
        .find(|addr| addr.is_ipv4())
        .ok_or_else(|| {
            CandidatesError::STUNCandidateError(
                "No se pudo resolver IPv4 para el STUN server".to_string(),
            )
        })?;

    send_binding_request_simple_inicial(socket, socket_addr)
        .map_err(|e| CandidatesError::STUNCandidateError(e.to_string()))?;

    // Leemos la respuesta del servidor STUN
    let xor_mapped_address = read_binding_response_simple(socket).map_err(|e| {
        CandidatesError::STUNCandidateError(format!("Error leyendo respuesta STUN: {}", e))
    })?;

    let (stun_ip, stun_port) = xor_mapped_address;

    let local_port = socket
        .local_addr()
        .map_err(|e| CandidatesError::STUNCandidateError(e.to_string()))?
        .port();
    let stun_candidate = Candidate::new(
        1,
        "UDP".to_string(),
        stun_ip,
        stun_port,
        CandType::ServerReflexive,
        Some(format!("{}:{}", local_ip, local_port)),
    );
    Ok(stun_candidate)
}

// Se pueden agregar más funciones relacionadas a encontrar los candidatos, por ejemplo, para STUN en el futuro.

#[cfg(test)]
mod test {

    use super::*;

    // Test unitarios estructuras
    #[test]
    fn test_candidate_new() {
        let ip: Ipv4Addr = "127.0.0.1".parse().unwrap();
        let candidate = Candidate::new(1, "UDP".to_string(), ip, 5000, CandType::Host, None);
        assert_eq!(candidate.component_id, 1);
        assert_eq!(candidate.transport, "UDP");
        assert_eq!(candidate.ip, ip);
        assert_eq!(candidate.port, 5000);
        assert_eq!(candidate.cand_type, CandType::Host);
        assert_eq!(candidate.priority, 2130706431); // Valor esperado para un candidato host con local_pref 65535 y component_id 1
    }

    // Test funciones
    #[test]
    fn test_calcular_prioridad() {
        let cand_type = CandType::Host;
        let local_pref = 65535;
        let component_id = 1;
        let prioridad = calcular_prioridad(&cand_type, local_pref, component_id);
        assert_eq!(prioridad, 2130706431); // Valor esperado para un candidato host con local_pref 65535 y component_id 1
    }

    #[test]
    fn test_obtener_local_candidates() {
        let (_socket, candidatos) =
            obtener_local_candidates(Arc::new(ICEConfig::default())).unwrap();
        assert!(!candidatos.is_empty());

        // Test primer candidato es Host
        let primer_candidato = &candidatos[0];
        println!("{:?}\n", primer_candidato); // Mostrar el candidato para ver su IP y puerto
        assert_eq!(primer_candidato.cand_type, CandType::Host);
        assert_eq!(primer_candidato.transport, "UDP");
        assert!(primer_candidato.port > 0);
        assert!(primer_candidato.priority > 0);

        // Test segundo candidato es Server Reflexive
        let segundo_candidato = &candidatos[1];
        println!("{:?}\n", segundo_candidato); // Mostrar el candidato para ver su IP y puerto
        assert_eq!(segundo_candidato.cand_type, CandType::ServerReflexive);
        assert_eq!(segundo_candidato.transport, "UDP");
        assert!(segundo_candidato.port > 0);
        assert!(segundo_candidato.priority > 0);
    }

    #[test]
    fn test_candidate_to_sdp() {
        let ip: Ipv4Addr = "192.168.1.2".parse().unwrap();

        let candidate = Candidate::new(1, "UDP".to_string(), ip, 5000, CandType::Host, None);
        let sdp_line = candidate.to_sdp();
        assert_eq!(
            sdp_line,
            format!(
                "a=candidate:{} 1 udp {} {} {} typ host",
                candidate.foundation, candidate.priority, candidate.ip, candidate.port
            )
        );
    }

    #[test]
    fn test_candidate_new_from_sdp() {
        let ip: Ipv4Addr = "192.168.1.2".parse().unwrap();
        let foundation = format!("{}:{}:{}", ip, 5000, 1);
        let sdp_line = format!(
            "a=candidate:{} 1 UDP 2130706431 192.168.1.2 5000 typ host",
            foundation
        );

        let candidate = Candidate::new_from_sdp(&sdp_line).unwrap();
        assert_eq!(candidate.component_id, 1);
        assert_eq!(candidate.transport, "UDP");
        assert_eq!(candidate.priority, 2130706431);
        assert_eq!(candidate.ip, ip);
        assert_eq!(candidate.port, 5000);
        assert_eq!(candidate.cand_type, CandType::Host);
        assert_eq!(candidate.base, foundation.into());
    }
}
