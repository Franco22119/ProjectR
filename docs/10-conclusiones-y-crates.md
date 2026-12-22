# 10. Conclusiones y Crates Externas

> Resumen de arquitectura y dependencias verificado contra `Cargo.toml`.

## 10. Conclusiones

ProjectR recorre e implementa los componentes esenciales de una comunicación WebRTC real:
- Negociación **SDP** (RFC 4566)
- Conectividad **ICE/STUN** (RFC 8445 / RFC 5389)
- Transporte **RTP/RTCP** (RFC 3550 / RFC 6184)
- Video **H.264** (`opencv` + `openh264`) y Audio **Opus** (`cpal` + `opus`)
- Seguridad **DTLS-SRTP** (RFC 5764 / RFC 3711)
- Transferencia de archivos **SCTP sobre DTLS** (`sctp-proto`)
- Servidor de señalización **mTLS + JSON** (`rustls`)
- Interfaz gráfica reactiva en **`egui` / `eframe`**

Se reconoce margen de mejora en UI, modularización, recuperación de errores y optimización de concurrencia/media.

## 11. Crates Externas (`Cargo.toml`)

| Crate | Versión | Uso |
|---|---|---|
| `hmac` | `0.12.1` | HMAC-SHA1 para STUN `MESSAGE-INTEGRITY` y SRTP/SRTCP. |
| `sha1` | `0.10.6` | Digest SHA-1 usado con `hmac`. |
| `rand` | `0.9.2` | Credenciales ICE, transaction IDs, SSRCs y salts PBKDF2. |
| `local-ip-address` | `0.6.5` | Obtención de IP local para candidatos `host`. |
| `chrono` | `0.4.42` | Timestamps en logs. |
| `opencv` | `0.96.0` | Captura de cámara y conversión de color (`default-features = false`, `clang-runtime`, `highgui`, `imgproc`, `videoio`). |
| `openh264` | `0.7` | Codificación y decodificación H.264. |
| `eframe` / `egui` | `0.31` | GUI de escritorio en modo inmediato (`glow`). |
| `openssl` | `0.10` | Certificados X.509, DTLS 1.2 directo, AES-128-CTR, PBKDF2-SHA256, `memcmp::eq` (`vendored`). |
| `udp-dtls` | `0.1.0` | Dependencia heredada (`dtls_identity.rs`). |
| `rustls` | `0.23.35` | mTLS en servidor y cliente de señalización. |
| `tempfile` | `3.8` | Directorios/archivos temporales en tests. |
| `cpal` | `0.15` | Captura y reproducción de audio multiplataforma (WASAPI/ALSA/CoreAudio). |
| `opus` | `0.3` | Codificación y decodificación Opus (compila `audiopus_sys` vía CMake). |
| `rfd` | `0.14` | Selector nativo de archivos. |
| `bytes` | `1` | Buffers eficientes requeridos por `sctp-proto`. |
| `sctp-proto` | `0.6.0` | Máquina de estados SCTP síncrona para transferencia de archivos. |
