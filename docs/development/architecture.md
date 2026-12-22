# Architecture — ProjectR

Estado real de la arquitectura del proyecto tras las reparaciones de compilación en Windows, seguridad criptográfica, concurrencia y estabilidad de llamadas 1 vs 1 (720p@30fps), contrastado frente al diseño base inicial.

---

## 1. Vista General del Sistema

```mermaid
flowchart LR
    subgraph Cliente["Cliente (src/main.rs)"]
        UI["egui/eframe App (EventBus control)"]
        SM["ServerManager (mTLS client, sin ca.key)"]
        MP["MediaPipeline (router video/RTCP)"]
        VID["VideoManager (Capture/H264 Enc/Dec)"]
        AUD["AudioManager (CPAL/Opus WASAPI)"]
        PLY["AudioPlayer (directo, sin pasar por UI)"]
        CM["ConnectingManager (ICE/STUN + DTLS 1.2)"]
        SH["SessionHandler (SRTP dir + SRTCP + SCTP)"]
    end

    subgraph Servidor["Servidor (src/server/main.rs)"]
        TLS["TcpListener + rustls mTLS (read_timeout + SessionGuard)"]
        STATE["UserManager (PBKDF2-SHA256) + SessionManager (active_peer)"]
        DB["bdd/user_db.txt (local, gitignored)"]
    end

    PEER["Par Remoto (UDP mux: STUN/DTLS/SRTP/SRTCP/SCTP)"]

    UI <--> SM
    SM <-->|"TCP + mTLS (NDJSON, max 64 KiB)"| TLS
    TLS <--> STATE
    STATE <--> DB
    UI <-->|"Video/Control"| MP
    MP <--> VID
    MP <--> AUD
    MP -->|"PCM directo"| PLY
    UI <--> CM
    CM -->|"Socket conectado + (srtp_send, srtp_recv) + DtlsConn"| SH
    MP <--> SH
    SH <-->|"UDP"| PEER
```

---

## 2. Diferencias Clave frente al Diseño Base

| Subsistema | Diseño base inicial | Implementación actual reparada |
|---|---|---|
| **Plataforma / Build** | Solo Linux/macOS (`CAP_V4L2`/`CAP_ANY`, `cvt_color` por OS). | **Windows MSVC nativo** (`x86_64-pc-windows-msvc`): `CAP_DSHOW` con fallback `CAP_ANY` + `MJPG`, `imgproc::cvt_color_def` unificado, auto-resize a 1280×720, `opencv` con `default-features = false`, OpenCV 4.11 + LLVM 19 + `CMAKE_POLICY_VERSION_MINIMUM = "3.5"`. |
| **DTLS 1.2** | `udp-dtls`, sin validación efectiva de fingerprint ni solicitud de cert al cliente. | **`openssl::ssl` directo** (`SslMethod::dtls_{client,server}`), `SslVerifyMode::PEER \| FAIL_IF_NO_PEER_CERT` en servidor, certificados efímeros P2P (`generate_ephemeral_dtls_cert`), verificación **obligatoria** de fingerprint SHA-256 contra SDP, mapeo Winsock `TimedOut`/`ConnectionReset → WouldBlock`, descarte de STUN tardío y hasta 6 reintentos de `ClientHello` (2.5 s c/u). |
| **SRTP / SRTCP** | AES-128-CTR con IV `salt + seq` (colisión de contador), sin KDF, misma clave en ambos extremos y RTCP pasado como RTP. | **RFC 3711 completo**: KDF AES-128-CTR (`labels 0x00..=0x05`), IV sin colisión (`bytes [14..16] = 0x0000`), claves direccionales `(srtp_send, srtp_recv)`, ROC + ventana anti-replay de 64 paquetes por SSRC, longitud real de header RTP (`CC` + extensión), `openssl::memcmp::eq`, y **`protect_rtcp`/`unprotect_rtcp`** dedicados. |
| **ICE / STUN** | Sin fallback si falla STUN; `MESSAGE-INTEGRITY` opcional; clave HMAC invertida; `XOR-MAPPED-ADDRESS` devolvía IP local. | Chequeos de longitud `< 20` B, `MESSAGE-INTEGRITY` **obligatorio** (`memcmp::eq`), firma RFC 8445 (`remote_pwd` en Request, `local_pwd` en Response), `XOR-MAPPED-ADDRESS` = solicitante, fallback automático a candidatos `host` si falla STUN, timer de inactividad y retransmisiones corregidos, `socket.connect()` antes de DTLS. |
| **SDP** | `a=group:BUNDLE` tras `m=video`; `a=setup:active` contradecía a `IceAgent`; comillas literales desde `config.conf`. | `config.rs` hace `.trim_matches('"')`, `BUNDLE` a nivel sesión antes de `m=video`, `a=setup:passive` en Answer para alinear controlling=DTLS client / controlled=DTLS server, rechazo explícito de `sha-1` en `parse_fingerprint_from_sdp`. |
| **Servidor de Señalización** | Sin gate de auth por comando, `read_line` bloqueante, contraseñas en texto plano, sin `Drop` guard ni `active_peer`. | Gate **`401 Unauthorized`** en todo comando salvo `Login`/`Register`, validación de par en llamadas/SDP/archivos, **PBKDF2-SHA256** (100 000 iteraciones + salt aleatorio, compatible legacy), anti-inyección (`:`/`\n`/`\r`/control), `read_timeout` + `MAX_LINE_BYTES = 65536`, `SessionGuard` (`Drop`) con notificación `CallEndResponse(200)` al par, `MAX_JSON_DEPTH = 32`, y auto-aprovisionamiento de `certs/client.{crt,key}` (el cliente no requiere `ca.key`). |
| **Video (720p@30fps)** | `EncoderThread` salía ante primer timeout idle; Annex-B crudo en FU-A; `DecoderBuffer::pop` invertido. | `EncoderThread` persiste hasta `shutdown`; `split_annex_b_nalus` + `sort_fua_fragments` wrap-safe `u16`; un timestamp compartido por frame y `marker` solo en el último paquete; prefijo Annex-B para OpenH264; `DecoderBuffer::pop` corregido; `config.conf`: `bitrate = 1800000`, `intra_frame_period = 60`. |
| **Audio (Opus + WASAPI)** | Audio decodificado pasaba por `App::update`; cola sin límite; `frame_size` desalineado; fallaba en WASAPI. | Ruta directa `MediaPipeline → AudioPlayer` sin pasar por UI; fallback automático a config nativa WASAPI + adaptación mono↔estéreo; `Application::Voip`; 20 ms (`960` muestras/canal a 48 kHz); cola acotada a ~100 ms; `AudioDecoder::decode` trunca a longitud real. |
| **SCTP / Archivos** | Deadlock AB-BA (`dtls ↔ assoc ↔ endpoint`); `done=true` prematuro en EOF; busy-spin 100% CPU. | Orden de locks desacoplado en `dtls_process_packet`, `file_sender` y `file_receiver`; `sleep(2ms)` en idle; `stream.finish()` antes de cerrar envío; `create_dir_all` y manejo de errores sin `.unwrap()` en `FileManager`. |
| **UI / Logs / Entrypoints** | `server/main.rs` hacía panic sin args; `log_senders.rs` hacía `.unwrap()`; `error_message` nunca se poblaba; botón `Reintentar` vacío. | `return` limpio en `server/main.rs`; logs en modo `append` con `create_dir_all` y envíos no bloqueantes; `request_repaint_after(16ms)`; errores visibles en UI; `waiting.rs` (`Volver`), `llamada.rs` (`LeaveCall`), `llamada_entrante.rs` (`YaLoggeeado`). |

---

## 3. Decisiones y Restricciones Vigentes

- **Objetivo actual**: llamada segura **1 vs 1 a 720p@30fps** con audio bidireccional en Windows (y Linux/macOS).
- **Sin `ca.key` en el cliente**: `ClientConfig` ya no contiene `ca_key_path`; el servidor genera `certs/client.{crt,key}` si faltan.
- **Un solo socket UDP** multiplexando STUN (descartado post-ICE), DTLS (`20..=63`), SRTP y SRTCP.
- **Reproducibilidad**: se versiona `Cargo.lock`; no se versionan `.cargo/config.toml`, `certs/*.{crt,key,pem}`, `bdd/user_db.txt`, `logs/` ni `target/`.

---

## 4. A desarrollar

Los siguientes ítems arquitectónicos están identificados pero **no implementados** en esta iteración:

- [ ] Eliminación del hilo router intermedio `MediaPipeline` (conectar productor → consumidor con canales tipados).
- [ ] Consolidación de I/O de red (`SenderWorker`, `ReceiverWorker`, `SCTP`) en un único event loop no bloqueante (bajar de ~10 hilos a ~4–5 hilos por llamada).
- [ ] Pool/triple-buffer para frames RGBA hacia `egui` (evitar clones de 3.7 MB/frame a 1080p@60fps).
- [ ] Servidor de señalización asíncrono o multiplexado (`mio`/`tokio`) en lugar de 1 hilo por conexión TCP.
- [ ] Control de congestión RTCP real (ajuste dinámico de bitrate OpenH264, `PLI`/`FIR` y `NACK`).
- [ ] Negociación explícita de audio Opus y data-channel SCTP dentro de SDP (`oferta.rs`, `respuesta.rs`, `parse.rs`).
- [ ] Soporte **TURN** y **Trickle ICE** / **ICE restart** para redes WAN/NAT simétrico.
- [ ] Reemplazo de los 3 warnings de deprecación `rustls::*::builder()` por `builder_with_provider()`.
- [ ] Evaluación de reemplazo de OpenCV por captura nativa Rust (`nokhwa`/MediaFoundation).
