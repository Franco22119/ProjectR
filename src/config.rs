use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
    time::Duration,
};

#[derive(Debug, Clone)]
pub struct Config {
    pub usuario: UsuarioConfig,
    pub log: LogConfig,
    pub sdp: SDPConfig,
    pub ice: ICEConfig,
    pub encoder: EncoderConfig,
    pub decoder: DecoderConfig,
    pub audio: AudioConfig,
    pub session: SessionHandlerConfig,
    pub server: ServerConfig,
    pub client: ClientConfig,
}

// -- Configuraciones de los componentes --

#[derive(Debug, Clone)]
pub struct UsuarioConfig {
    pub cname: String,
    pub dir_received_file: String,
}

#[derive(Debug, Clone)]
pub struct LogConfig {
    pub log_level: String,
    pub path: String,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            log_level: "DEBUG".to_string(),
            path: "logs/log_test.txt".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SDPConfig {
    pub setup_offer: String,
    pub direction_video: String,
    pub pt_h264: u8,
    pub h264_clock: u32,
    pub h264_fmtp: Option<String>,
    pub dtls_fingerprint: String,
    pub ice_options_trickle: bool,
    pub end_of_candidates: bool,
    pub session_name: String,
    pub origin_username: String,
    pub net_type: String,
    pub addr_type: String,
    pub media_video_proto: String,
}

impl Default for SDPConfig {
    fn default() -> Self {
        Self {
            setup_offer: "actpass".to_string(),
            direction_video: "sendrecv".to_string(),
            pt_h264: 97,
            h264_clock: 90000,
            h264_fmtp: None,
            dtls_fingerprint: "sha-256 ...".to_string(),
            ice_options_trickle: true,
            end_of_candidates: true,
            session_name: "ProjectRTest".to_string(),
            origin_username: "test".to_string(),
            net_type: "IN".to_string(),
            addr_type: "IP4".to_string(),
            media_video_proto: "UDP/TLS/RTP/SAVPF".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ICEConfig {
    pub agent_timeout: Duration,
    pub agent_from_listener_timeout: Duration,
    pub listener_socket_timeout: Duration,
    pub listener_rx_timeout: Duration,
    pub listener_inactivity_timeout: Duration,
    pub stun_server: String,
    pub stun_read_timeout: Duration,
}

impl Default for ICEConfig {
    fn default() -> Self {
        Self {
            agent_timeout: Duration::from_secs(5),
            agent_from_listener_timeout: Duration::from_millis(500),
            listener_socket_timeout: Duration::from_millis(500),
            listener_rx_timeout: Duration::from_millis(500),
            listener_inactivity_timeout: Duration::from_secs(30),
            stun_server: "stun.l.google.com:19302".to_string(),
            stun_read_timeout: Duration::from_secs(3),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EncoderConfig {
    pub camara_id: i32,
    pub camara_fps: i32,
    pub camara_width: i32,
    pub camara_height: i32,
    pub skip_frames: bool,
    pub bitrate: u32,
    pub max_frame_rate: u32,
    pub num_threads: u8,
    pub adaptative_quantization: bool,
    pub scene_change_detect: bool,
    pub background_detection: bool,
    pub long_term_reference: bool,
    pub qp_min: u8,
    pub qp_max: u8,
    pub intra_frame_period: u32,
    pub max_buffer_size: usize,
    pub notify_thread_timeout: Duration,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            camara_id: 0,
            camara_fps: 30,
            camara_width: 1280,
            camara_height: 720,
            skip_frames: true,
            bitrate: 1500000,
            max_frame_rate: 30,
            num_threads: 2,
            adaptative_quantization: false,
            scene_change_detect: false,
            background_detection: false,
            long_term_reference: false,
            qp_min: 32,
            qp_max: 42,
            intra_frame_period: 120,
            max_buffer_size: 6,
            notify_thread_timeout: Duration::from_millis(100),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecoderConfig {
    pub max_buffer_size: usize,
    pub max_delay: u32,
    pub notify_thread_timeout: Duration,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            max_buffer_size: 6,
            max_delay: 250,
            notify_thread_timeout: Duration::from_millis(100),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RtpConfig {
    pub h264_payload_type: u8,
    pub opus_payload_type: u8,
    pub version: u8,
    pub initial_timestamp: u32,
    pub timestamp_increment: u32,
    pub fps: u16,
    pub max_packet_size: usize,
    pub hash_receiver_timeout: Duration,
}

impl Default for RtpConfig {
    fn default() -> Self {
        Self {
            h264_payload_type: 96,
            opus_payload_type: 111,
            version: 2,
            initial_timestamp: 0,
            timestamp_increment: 3000,
            fps: 30,
            max_packet_size: 1200,
            hash_receiver_timeout: Duration::from_millis(500),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RTCPConfig {
    pub stats_clock_rate: u32,
}

impl Default for RTCPConfig {
    fn default() -> Self {
        Self {
            stats_clock_rate: 90000,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SessionHandlerConfig {
    pub rtp_config: RtpConfig,
    pub rtcp_config: RTCPConfig,
    pub session_config: SessionConfig,
}

#[derive(Debug, Clone)]
pub struct SessionConfig {
    pub write_timeout: Duration,
    pub session_receiver_socket_timeout: Duration,
    pub session_receiver_no_data_timeout: Duration,
    pub session_receiver_report_interval: Duration,
    pub session_sender_rx_timeout: Duration,
    pub max_reintentos: u8,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            write_timeout: Duration::from_millis(500),
            session_receiver_socket_timeout: Duration::from_millis(500),
            session_receiver_no_data_timeout: Duration::from_secs(5),
            session_receiver_report_interval: Duration::from_secs(1),
            session_sender_rx_timeout: Duration::from_millis(500),
            max_reintentos: 20,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub server_name: String,
    pub ip: String,
    pub port: u16,
    pub dns: String,
    pub user_db_path: String,
    pub ca_crt_path: String,
    pub ca_key_path: String,
    pub cert_path: String,
    pub key_path: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            server_name: "ProjectR Server".to_string(),
            ip: "127.0.0.1".to_string(),
            port: 9000,
            dns: "localhost".to_string(),
            user_db_path: "test.txt".to_string(),
            ca_crt_path: "certs/ca.crt".to_string(),
            ca_key_path: "certs/ca.key".to_string(),
            cert_path: "certs/server.crt".to_string(),
            key_path: "certs/server.key".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub client_name: String,
    pub server_ip: String,
    pub server_port: u16,
    pub server_dns: String,
    pub ca_crt_path: String,
    pub cert_path: String,
    pub key_path: String,
    pub user_list_refresh_interval: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            client_name: "ProjectR Client".to_string(),
            server_ip: "127.0.0.1".to_string(),
            server_port: 9000,
            server_dns: "localhost".to_string(),
            cert_path: "certs/client.crt".to_string(),
            key_path: "certs/client.key".to_string(),
            ca_crt_path: "certs/ca.crt".to_string(),
            user_list_refresh_interval: Duration::from_secs(5),
        }
    }
}
#[derive(Debug, Clone)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u8,
    pub frame_size: usize,
    pub encoder_max_buffer_size: u32,
    pub encoder_notify_thread_timeout: Duration,
    pub decoder_max_buffer_size: u32,
    pub decoder_notify_thread_timeout: Duration,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: 1,
            frame_size: 960,
            encoder_max_buffer_size: 6,
            encoder_notify_thread_timeout: Duration::from_millis(5),
            decoder_max_buffer_size: 6,
            decoder_notify_thread_timeout: Duration::from_millis(5),
        }
    }
}

// -- Implementación de carga de configuración desde archivo de configuración --

impl Config {
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("Error al abrir el archivo de configuración: {}", e))?;
        let reader = BufReader::new(file);

        let mut secciones: HashMap<String, HashMap<String, String>> = HashMap::new();
        let mut seccion_actual: Option<String> = None;

        for (i, linea) in reader.lines().enumerate() {
            let linea = linea.map_err(|e| format!("Error al leer línea {}: {}", i + 1, e))?;
            let linea = linea.trim();

            if linea.is_empty() || linea.starts_with('#') {
                continue; // Ignorar líneas vacías y comentarios
            }

            if linea.starts_with('[') && linea.ends_with(']') {
                let nombre_seccion = linea[1..linea.len() - 1].trim().to_string();
                seccion_actual = Some(nombre_seccion.clone());
                secciones.entry(nombre_seccion).or_default();
            } else if let Some(seccion) = &seccion_actual {
                if let Some((clave, valor)) = linea.split_once('=') {
                    let clave = clave.trim().to_string();
                    let valor = valor.trim().to_string();
                    if let Some(config_seccion) = secciones.get_mut(seccion) {
                        config_seccion.insert(clave, valor);
                    }
                } else {
                    return Err(format!(
                        "Línea inválida en sección [{}]: {}",
                        seccion, linea
                    ));
                }
            } else {
                return Err(format!(
                    "Línea fuera de sección en línea {}: {}",
                    i + 1,
                    linea
                ));
            }
        }
        Ok(Config {
            usuario: UsuarioConfig {
                cname: Self::get(&secciones, "usuario", "cname")?,
                dir_received_file: Self::get(&secciones, "usuario", "dir_received_file")?
                    .trim_matches('"')
                    .to_string(),
            },
            log: LogConfig {
                log_level: Self::get(&secciones, "log", "log_level")?,
                path: Self::get(&secciones, "log", "path")?,
            },
            sdp: SDPConfig {
                setup_offer: Self::get(&secciones, "sdp", "setup_offer")?,
                dtls_fingerprint: Self::get(&secciones, "sdp", "dtls_fingerprint")?,
                session_name: Self::get(&secciones, "sdp", "session_name")?,
                origin_username: Self::get(&secciones, "sdp", "origin_username")?,
                net_type: Self::get(&secciones, "sdp", "net_type")?,
                addr_type: Self::get(&secciones, "sdp", "addr_type")?,
                media_video_proto: Self::get(&secciones, "sdp", "media_video_proto")?,
                direction_video: Self::get(&secciones, "sdp", "direction_video")?,
                pt_h264: Self::get_u8(&secciones, "sdp", "pt_h264")?,
                h264_clock: Self::get_u32(&secciones, "sdp", "h264_clock")?,
                ice_options_trickle: Self::get_bool(&secciones, "sdp", "ice_options_trickle")?,
                end_of_candidates: Self::get_bool(&secciones, "sdp", "end_of_candidates")?,
                h264_fmtp: match Self::get(&secciones, "sdp", "h264_fmtp") {
                    Ok(val) if !val.is_empty() => Some(val),
                    _ => None,
                },
            },
            ice: ICEConfig {
                agent_timeout: Self::parse_time(&secciones, "ice", "agent_timeout")?,
                agent_from_listener_timeout: Self::parse_time(
                    &secciones,
                    "ice",
                    "agent_from_listener_timeout",
                )?,
                listener_socket_timeout: Self::parse_time(
                    &secciones,
                    "ice",
                    "listener_socket_timeout",
                )?,
                listener_rx_timeout: Self::parse_time(&secciones, "ice", "listener_rx_timeout")?,
                listener_inactivity_timeout: Self::parse_time(
                    &secciones,
                    "ice",
                    "listener_inactivity_timeout",
                )?,
                stun_server: Self::get(&secciones, "ice", "stun_server")?,
                stun_read_timeout: Self::parse_time(&secciones, "ice", "stun_read_timeout")?,
            },
            encoder: EncoderConfig {
                camara_id: Self::get_i32(&secciones, "encoded", "camera_id")?,
                camara_fps: Self::get_i32(&secciones, "encoded", "camera_fps")?,
                camara_width: Self::get_i32(&secciones, "encoded", "camera_width")?,
                camara_height: Self::get_i32(&secciones, "encoded", "camera_height")?,
                skip_frames: Self::get_bool(&secciones, "encoded", "skip_frames")?,
                bitrate: Self::get_u32(&secciones, "encoded", "bitrate")?,
                max_frame_rate: Self::get_u32(&secciones, "encoded", "max_frame_rate")?,
                num_threads: Self::get_u8(&secciones, "encoded", "num_threads")?,
                adaptative_quantization: Self::get_bool(
                    &secciones,
                    "encoded",
                    "adaptative_quantization",
                )?,
                scene_change_detect: Self::get_bool(&secciones, "encoded", "scene_change_detect")?,
                background_detection: Self::get_bool(
                    &secciones,
                    "encoded",
                    "background_detection",
                )?,
                long_term_reference: Self::get_bool(&secciones, "encoded", "long_term_reference")?,
                qp_min: Self::get_u8(&secciones, "encoded", "qp_min")?,
                qp_max: Self::get_u8(&secciones, "encoded", "qp_max")?,
                intra_frame_period: Self::get_u32(&secciones, "encoded", "intra_frame_period")?,
                max_buffer_size: Self::get_u16(&secciones, "encoded", "max_buffer_size")? as usize,
                notify_thread_timeout: Self::parse_time(
                    &secciones,
                    "encoded",
                    "notify_thread_timeout",
                )?,
            },
            decoder: DecoderConfig {
                max_buffer_size: Self::get_u16(&secciones, "decoded", "max_buffer_size")? as usize,
                max_delay: Self::get_u32(&secciones, "decoded", "max_delay")?,
                notify_thread_timeout: Self::parse_time(
                    &secciones,
                    "decoded",
                    "notify_thread_timeout",
                )?,
            },
            audio: AudioConfig {
                sample_rate: Self::get_u32(&secciones, "audio", "sample_rate")?,
                channels: Self::get_u8(&secciones, "audio", "channels")?,
                frame_size: Self::get_u32(&secciones, "audio", "frame_size")? as usize,
                encoder_max_buffer_size: Self::get_u32(
                    &secciones,
                    "audio",
                    "encoder_max_buffer_size",
                )?,
                encoder_notify_thread_timeout: Self::parse_time(
                    &secciones,
                    "audio",
                    "encoder_notify_thread_timeout",
                )?,
                decoder_max_buffer_size: Self::get_u32(
                    &secciones,
                    "audio",
                    "decoder_max_buffer_size",
                )?,
                decoder_notify_thread_timeout: Self::parse_time(
                    &secciones,
                    "audio",
                    "decoder_notify_thread_timeout",
                )?,
            },
            session: SessionHandlerConfig {
                rtp_config: RtpConfig {
                    h264_payload_type: Self::get_u8(&secciones, "rtp", "h264_payload_type")?,
                    opus_payload_type: Self::get_u8(&secciones, "rtp", "opus_payload_type")?,
                    version: Self::get_u8(&secciones, "rtp", "version")?,
                    initial_timestamp: Self::get_u32(&secciones, "rtp", "initial_timestamp")?,
                    timestamp_increment: Self::get_u32(&secciones, "rtp", "timestamp_increment")?,
                    fps: Self::get_u16(&secciones, "rtp", "fps")?,
                    max_packet_size: Self::get_u32(&secciones, "rtp", "max_packet_size")? as usize,
                    hash_receiver_timeout: Self::parse_time(
                        &secciones,
                        "rtp",
                        "hash_receiver_timeout",
                    )?,
                },
                rtcp_config: RTCPConfig {
                    stats_clock_rate: Self::get_u32(&secciones, "rtcp", "stats_clock_rate")?,
                },
                session_config: SessionConfig {
                    write_timeout: Self::parse_time(&secciones, "session", "write_timeout")?,
                    session_receiver_socket_timeout: Self::parse_time(
                        &secciones,
                        "session",
                        "session_receiver_socket_timeout",
                    )?,
                    session_receiver_no_data_timeout: Self::parse_time(
                        &secciones,
                        "session",
                        "session_receiver_no_data_timeout",
                    )?,
                    session_receiver_report_interval: Self::parse_time(
                        &secciones,
                        "session",
                        "session_receiver_report_interval",
                    )?,
                    session_sender_rx_timeout: Self::parse_time(
                        &secciones,
                        "session",
                        "session_sender_rx_timeout",
                    )?,
                    max_reintentos: Self::get_u8(&secciones, "session", "max_reintentos")?,
                },
            },
            server: ServerConfig {
                server_name: Self::get(&secciones, "server", "server_name")?
                    .trim_matches('"')
                    .to_string(),
                ip: Self::get(&secciones, "server", "ip")?
                    .trim_matches('"')
                    .to_string(),
                port: Self::get_u16(&secciones, "server", "port")?,
                dns: Self::get(&secciones, "server", "dns")?
                    .trim_matches('"')
                    .to_string(),
                user_db_path: Self::get(&secciones, "server", "user_db_path")?
                    .trim_matches('"')
                    .to_string(),
                cert_path: Self::get(&secciones, "server", "cert_path")?
                    .trim_matches('"')
                    .to_string(),
                key_path: Self::get(&secciones, "server", "key_path")?
                    .trim_matches('"')
                    .to_string(),
                ca_crt_path: Self::get(&secciones, "server", "ca_crt_path")?
                    .trim_matches('"')
                    .to_string(),
                ca_key_path: Self::get(&secciones, "server", "ca_key_path")?
                    .trim_matches('"')
                    .to_string(),
            },
            client: ClientConfig {
                server_ip: Self::get(&secciones, "client", "server_ip")?
                    .trim_matches('"')
                    .to_string(),
                server_port: Self::get_u16(&secciones, "client", "server_port")?,
                server_dns: Self::get(&secciones, "client", "server_dns")?
                    .trim_matches('"')
                    .to_string(),
                cert_path: Self::get(&secciones, "client", "cert_path")?
                    .trim_matches('"')
                    .to_string(),
                key_path: Self::get(&secciones, "client", "key_path")?
                    .trim_matches('"')
                    .to_string(),
                client_name: Self::get(&secciones, "client", "client_name")?
                    .trim_matches('"')
                    .to_string(),
                ca_crt_path: Self::get(&secciones, "client", "ca_crt_path")?,
                user_list_refresh_interval: Self::parse_time(
                    &secciones,
                    "client",
                    "user_list_refresh_interval",
                )?,
            },
        })
    }

    fn get(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<String, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .map(|val| val.trim_matches('"').to_string())
            .ok_or_else(|| format!("Clave '{}' no encontrada en sección '{}'", key, seccion))
    }

    fn get_bool(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<bool, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .and_then(|val| val.parse::<bool>().ok())
            .ok_or_else(|| {
                format!(
                    "Clave booleana '{}' no encontrada en sección '{}'",
                    key, seccion
                )
            })
    }

    fn get_u8(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<u8, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .and_then(|val| val.parse::<u8>().ok())
            .ok_or_else(|| format!("Clave u8 '{}' no encontrada en sección '{}'", key, seccion))
    }

    fn get_u16(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<u16, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .and_then(|val| val.parse::<u16>().ok())
            .ok_or_else(|| format!("Clave u16 '{}' no encontrada en sección '{}'", key, seccion))
    }

    fn get_u32(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<u32, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .and_then(|val| val.parse::<u32>().ok())
            .ok_or_else(|| format!("Clave u32 '{}' no encontrada en sección '{}'", key, seccion))
    }

    fn _get_u64(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<u64, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .and_then(|val| val.parse::<u64>().ok())
            .ok_or_else(|| format!("Clave u64 '{}' no encontrada en sección '{}'", key, seccion))
    }

    fn get_i32(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<i32, String> {
        map.get(seccion)
            .and_then(|sec| sec.get(key))
            .and_then(|val| val.parse::<i32>().ok())
            .ok_or_else(|| format!("Clave i32 '{}' no encontrada en sección '{}'", key, seccion))
    }

    fn parse_time(
        map: &HashMap<String, HashMap<String, String>>,
        seccion: &str,
        key: &str,
    ) -> Result<Duration, String> {
        let valor = map
            .get(seccion)
            .and_then(|sec| sec.get(key))
            .ok_or_else(|| {
                format!(
                    "Clave de tiempo '{}' no encontrada en sección '{}'",
                    key, seccion
                )
            })?;

        if let Some(ms_str) = valor.strip_suffix("ms") {
            let milisegundos: u64 = ms_str.trim().parse().map_err(|e| {
                format!("Error al parsear milisegundos para clave '{}': {}", key, e)
            })?;
            Ok(Duration::from_millis(milisegundos))
        } else if let Some(segundos_str) = valor.strip_suffix("s") {
            let segundos: u64 = segundos_str
                .trim()
                .parse()
                .map_err(|e| format!("Error al parsear segundos para clave '{}': {}", key, e))?;
            Ok(Duration::from_secs(segundos))
        } else {
            Err(format!(
                "Formato de tiempo inválido para clave '{}': {}",
                key, valor
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_config_from_file() {
        let config = super::Config::from_file("config.conf")
            .expect("config.conf debe cargarse correctamente");
        assert!(!config.sdp.session_name.contains('"'));
        assert!(!config.sdp.media_video_proto.contains('"'));
        assert!(!config.ice.stun_server.contains('"'));
    }
}
