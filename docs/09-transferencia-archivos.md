# 9. Transferencia de Archivos (SCTP sobre DTLS)

> Especificación base del subsistema. Para ver el fix del deadlock AB-BA y cierre seguro en EOF, consultar [development/architecture.md](./development/architecture.md).

## 9.1 Introducción

Sistema de transmisión de archivos sobre una llamada activa mediante **Data Channels** (WebRTC).

## 9.2 Investigación

Protocolo estándar: **SCTP (Stream Control Transmission Protocol)** sobre **DTLS** sobre UDP.

Opciones evaluadas:
1. **SCTP propio**: descartado por complejidad y tiempo disponible.
2. **`webrtc-sctp`**: buena documentación, pero acoplado a `tokio`/`async`, incompatible con la arquitectura síncrona basada en threads del proyecto.
3. **`sctp-proto` (elegida)**: síncrona, adaptada pese a su escasa documentación.
   - **Desafío arquitectónico clave**: tras el handshake DTLS, `ManualUdpChannel` deja de leer directo del socket UDP y lee de un **channel** alimentado por el demultiplexor `SessionReceiver`.

## 9.3 Diseño

- **Abstracción Cliente / Servidor**:
  - **Cliente**: usuario que **envía** el archivo.
  - **Servidor**: usuario que **recibe** el archivo.
- **Threading**: un thread adicional por transferencia (`File Client` o `File Server`) gestionado dentro de `SessionHandler`.

### Diagrama de secuencia SCTP

```mermaid
sequenceDiagram
    participant C as "Client (Sender)"
    participant S as "Server (Receiver)"
    Note over C,S: "Transferencia Aceptada"
    C->>S: "INIT"
    S->>C: "INIT_ACK"
    C->>S: "COOKIE ECHO"
    S->>C: "COOKIE ACK"
    Note over C,S: "Asociación SCTP establecida"
    C->>S: "Primer Chunk de datos"
    S->>C: "SACK Chunk"
    C->>S: "Data Chunks (máx. 1024 bytes)"
    Note over C,S: "Transferencia completada"
```

### Limitaciones documentadas en el diseño
1. **Un solo archivo en simultáneo** (un único stream para no saturar el demultiplexor compartido con video/audio).
2. **Reinicio por transferencia** (se levantan y cierran threads/asociaciones SCTP por archivo).
3. **Unidireccionalidad** durante la transferencia (los roles se reinician al terminar).
4. **Chunks de 1024 bytes**: transferencias lentas pero estables para cualquier tipo/tamaño de archivo.

## 9.4 Conclusión

SCTP fue el mayor desafío de integración arquitectónica, logrando transferencias funcionales sobre el mismo socket UDP demultiplexado con RTP/RTCP/DTLS.
