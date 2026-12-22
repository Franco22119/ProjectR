# Registro de Cambios y Endurecimiento

Detalle archivo por archivo de las reparaciones aplicadas sobre la base inicial para lograr compilación nativa en Windows, seguridad P2P/servidor y estabilidad de llamada 1 vs 1 a 720p@30fps.

## Build y Configuración
- `Cargo.toml`: `opencv` con `default-features = false` (evita módulo `gapi` incompatible con el generador de bindings y reduce peso).
- `.cargo/config.toml` *(local, ignorado en Git; plantilla en `.cargo/config.toml.example`)*: `LIBCLANG_PATH`, `OPENCV_*` y `CMAKE_POLICY_VERSION_MINIMUM = "3.5"`.
- `config.conf`: `dir_received_file = "received_files/"`, `bitrate = 1800000`, `intra_frame_period = 60`, `frame_size = 960`, eliminado `ca_key_path` de `[client]`.
- `src/config.rs`: `.trim_matches('"')` en `get()`, removido `ca_key_path` de `ClientConfig`, assertions reales en `test_config_from_file`.
- `src/main.rs`, `src/server/main.rs`, `src/server/servidor/runner.rs`: eliminado `.expect()` / agregado `return;` faltante sin args en `server`.
- `src/log/logger.rs`, `src/log/log_senders.rs`: `create_dir_all`, modo `append`, envíos sin `.unwrap()`.

## Servidor de Señalización y Protocolo JSON
- `src/components/protocol/parser_json.rs`: `MAX_JSON_DEPTH = 32` + test.
- `src/components/protocol/serializer.rs`: escape de caracteres `< 0x20` y manejo de `f64` no finitos.
- `src/server/state/session.rs`: `active_peer` simétrico, `is_user_busy` incluye `pending_call_from`, `are_in_call_together`, `clear_call_pair`, notificación `CallEndResponse(200)` al par en `disconnect_user`.
- `src/server/state/user_manager.rs`, `src/server/features/auth.rs`: PBKDF2-SHA256 (100 000 iteraciones + salt aleatorio), compatibilidad legacy, anti-inyección (`:`/`\n`/`\r`/control), propagación de `Result` sin `.expect()`, tests aislados en temp dir.
- `src/server/features/{calls,signaling}.rs`: tests aislados en temp dir.
- `src/server/servidor/connection_handler.rs`: timeouts de handshake y lectura, buffer `line` persistente con tope `65536` B, `SessionGuard` (`Drop`), gate `401` obligatorio, login/register atómicos + test.
- `src/server/servidor/tls.rs`: auto-aprovisionamiento de `certs/client.{crt,key}` desde el servidor y test en `tempfile::tempdir()`.
- `src/server/messages/{callrequest,callresponse,callend,sdpoffer,sdpanswer,data_file,data_file_response}.rs`: validaciones de existencia/pertenencia al par, `status: Some(200)` en `CallEndResponse`, eliminación de `println!` y `.unwrap()` en `sdpanswer.rs`.

## Seguridad WebRTC (Certificados, DTLS, SRTP, STUN/ICE, SDP)
- `src/components/security/certificate.rs`: número de serie aleatorio, `create_dir_all`, `generate_ephemeral_dtls_cert()`.
- `src/components/security/fingerprint.rs`: rechazo estricto de algoritmos distintos a `sha-256` + test.
- `src/components/security/udp_manual_channel.rs`: `try_recv → WouldBlock` en modo aplicación; mapeo Winsock `TimedOut`/`ConnectionReset → WouldBlock` y descarte de STUN tardío en modo handshake.
- `src/components/security/dtls.rs`: `openssl::ssl` directo DTLS 1.2 con `PEER | FAIL_IF_NO_PEER_CERT` en servidor, `PEER` en cliente, verificación obligatoria de fingerprint SHA-256, timeout 15 s sin busy-spin, 6 reintentos de `ClientHello` (2.5 s c/u) + tests de mismatch y arranque tardío del servidor.
- `src/components/srtp/context.rs`: RFC 3711 completo (KDF labels `0x00..=0x05`, IV sin colisión, ROC + anti-replay por SSRC, longitud real de header RTP, `memcmp::eq`, SRTCP `protect_rtcp`/`unprotect_rtcp`) + 5 tests.
- `src/components/connecting/stun_message.rs`: chequeo `< 20` B y `PRIORITY >= 4`, `MESSAGE-INTEGRITY` obligatorio, `memcmp::eq`.
- `src/components/connecting/connectivity_checks.rs`: clave HMAC RFC 8445 (`remote_pwd`/`local_pwd`) y `XOR-MAPPED-ADDRESS` = solicitante.
- `src/components/connecting/listener.rs`: timer de inactividad real, envíos sin `.unwrap()`, paso de `remote_pwd`.
- `src/components/connecting/candidates.rs`: `strip_prefix` seguro, fallback `host` si falla STUN, sin `.unwrap()`.
- `src/components/connecting/agent.rs`: sin `.unwrap()`, `agente_completado()` inmediato, tolerancia a retransmisiones/paquetes sueltos, `socket.connect()` antes de DTLS, fingerprint obligatorio, claves SRTP direccionales `(srtp_send, srtp_recv)`.
- `src/components/sdp/{oferta,respuesta}.rs`: `a=group:BUNDLE 0` antes de `m=video` y `a=setup:passive` en respuesta a `actpass`.

## Media, Sesión, SCTP y UI
- `src/components/encoded/cam.rs`: backend Windows `CAP_DSHOW` / `CAP_ANY` + `MJPG`.
- `src/components/encoded/encoder.rs`: `config.num_threads`, validación de dimensiones pares/tamaño en `I420Source`, `cvt_color_def`.
- `src/components/decoder/decode.rs`: `cvt_color_def`.
- `src/app/ui_components/managers/media/video/capture.rs`: resize automático a `(cam.width, cam.height)` + `cvt_color_def`.
- `src/app/ui_components/managers/media/video/encoder.rs`: no termina en `Ok(None)` por timeout idle.
- `src/app/ui_components/managers/media/video/decoder.rs`: `DecoderBuffer::pop` corregido + prefijo Annex-B antes de OpenH264.
- `src/components/rtp/payload_h264.rs`: guarda de underflow, `split_annex_b_nalus`, `sort_fua_fragments` wrap-safe.
- `src/components/rtp/h264_encoder.rs`: separa Annex-B, timestamp compartido por frame y `marker` solo al final.
- `src/components/rtp/audio_encoder.rs`: incremento de 960 muestras (48 kHz) y `marker` solo en el primer paquete.
- `src/components/audio_encoder/encoder.rs`, `src/components/audio_decoder/decoder.rs`: `Application::Voip`, sin import de `eframe::Result`, truncado a muestras reales decodificadas.
- `src/app/ui_components/managers/media/audio/{capture,encoder,reproductor}.rs`: fallback nativo WASAPI + mono↔estéreo, `frame_size * channels`, cola acotada a ~100 ms.
- `src/app/ui_components/media_ui/media_event.rs`: ruta directa `AudioRemoteFrame → AudioPlayer`.
- `src/app/ui_components/managers/session_handler/{handler.rs,sender/sender_worker.rs,receiver/session_receiver.rs,receiver/rtp_receiver.rs}`: `(srtp_send, srtp_recv)`, SRTCP, fin de bucle infinito de reintentos, `started_at` sin underflow, `is_dtls_packet` (`20..=63`), descarte STUN (`0..=3`), guarda `payload.len() >= 2` en FU-A, `is_rtp_video` corregido, eliminación de deadlock AB-BA.
- `src/app/ui_components/managers/session_handler/{file_sender/sender.rs,file_receiver/receiver.rs}` y `managers/files/file_manager.rs`: locks sin inversión AB-BA, `sleep(2ms)`, `stream.finish()` antes de marcar `done`, `create_dir_all`, sin `.unwrap()`.
- `src/app/ui_components/managers/server/server_manager.rs`, `connecting/connecting_manager.rs`: sin `ca.key` en cliente, cert efímero P2P y fingerprint obligatorio.
- `src/app/ui/{app,event_handler,event_server,event_client}.rs`, `main_ui/{events,state}.rs`, `screens/{waiting,llamada,llamada_entrante}.rs`: `Event::Connected` con SRTP direccional, `request_repaint_after(16ms)`, limpieza de `AudioPlayer`, errores visibles en UI, corrección de `Volver`, `LeaveCall` y rechazo a `YaLoggeeado`, eliminación de `.unwrap()` en bus de eventos.
- `tests/{coder_encoder,handler_rtp_rtcp,ice_integration}.rs`: `cvt_color_def`, claves SRTP direccionales y fingerprint DTLS.
