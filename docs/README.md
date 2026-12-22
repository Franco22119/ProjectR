# Documentación de ProjectR

Documentación técnica de los subsistemas junto con la documentación actualizada de desarrollo, arquitectura vigente, testing y operación multi-agente.

## Especificación por Subsistema

1. [01 — SDP (Session Description Protocol)](./01-sdp.md)
2. [02 — ICE (Interactive Connectivity Establishment) y STUN](./02-ice-stun.md)
3. [03 — RTP, RTCP y Session](./03-rtp-rtcp-session.md)
4. [04 — Video: Encoder/Decoder H.264 (`opencv` + `openh264`)](./04-video-h264.md)
5. [05 — Interfaz Gráfica (`egui`/`eframe`) y Pipelines](./05-interfaz-ui.md)
6. [06 — Seguridad (DTLS, Certificados, Fingerprint y SRTP)](./06-seguridad.md)
7. [07 — Servidor de Señalización (mTLS + Protocolo JSON)](./07-servidor-senalizacion.md)
8. [08 — Audio: Encoder/Decoder Opus (`cpal` + `opus`)](./08-audio-opus.md)
9. [09 — Transferencia de Archivos (SCTP sobre DTLS)](./09-transferencia-archivos.md)
10. [10 — Conclusiones y Crates Externas](./10-conclusiones-y-crates.md)

## Documentación de Desarrollo Actual (`/docs/development`)

> Estos archivos reflejan el **estado real actual del código**, incluyendo las reparaciones de portabilidad Windows, seguridad criptográfica, concurrencia y estabilidad aplicadas sobre el diseño base.

- [architecture.md](./development/architecture.md) — Arquitectura vigente, diferencias frente al diseño base y puntos pendientes.
- [testing.md](./development/testing.md) — Inventario de tests, comandos exactos en Windows, benchmarks y brechas.
- [agents.md](./development/agents.md) — Gobernanza multi-agente (Orquestador / Desarrollador / Tester), ramas, Issues y PRs.
- [changes_vs_original.md](./development/changes_vs_original.md) — Registro detallado archivo por archivo de cambios frente al código original.
