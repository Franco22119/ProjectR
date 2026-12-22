# 6. Seguridad (DTLS, Certificados, Fingerprint y SRTP)

> Especificación base del subsistema. **IMPORTANTE**: la implementación actual fue endurecida significativamente (DTLS directo con `openssl::ssl`, validación obligatoria de fingerprint, certificados efímeros P2P y SRTP/SRTCP RFC 3711 completo con claves direccionales). Ver [development/architecture.md](./development/architecture.md).

## 6.1 Introducción

La seguridad WebRTC se apoya en dos protocolos:
- **DTLS (Datagram Transport Layer Security)**: canal seguro sobre UDP y derivación de claves.
- **SRTP (Secure Real-Time Transport Protocol)**: cifrado y autenticación del tráfico multimedia RTP.

ProjectR implementa **DTLS-SRTP** (y reutiliza DTLS como transporte para SCTP).

## 6.2 Investigación

- **DTLS**: handshake seguro sobre UDP con autenticación mutua mediante certificados **X.509**; no cifra la media directamente, solo deriva claves.
- **SRTP**: cifra únicamente el **payload RTP** (deja el header visible) y protege integridad con **HMAC-SHA1-80**.
- **TLS**: handshake para proteger la señalización cliente-servidor.

## 6.3 Diseño

### 6.3.1 Arquitectura General
1. ICE selecciona el socket UDP.
2. El socket se entrega a `DtlsConn`.
3. DTLS ejecuta el handshake sobre ese socket.
4. DTLS exporta 60 bytes de *keying material*.
5. Se derivan 4 valores: `client_key`, `server_key`, `client_salt`, `server_salt`.
6. Se construye `SrtpContext` para cifrar/autenticar RTP.

### 6.3.2 Identidad y Certificados
Cada peer genera certificados **X.509** autofirmados (*self-signed*) usando **OpenSSL**.

### 6.3.3 Handshake DTLS
- **Rol Cliente**: crea `UdpChannel`, construye `DtlsConnector` (identidad local, perfil SRTP `Aes128CmSha180`, versión fija DTLS 1.2), llama `connect` y resuelve en loop no bloqueante.
- **Rol Servidor**: crea `UdpChannel`, construye `DtlsAcceptor`, llama `accept` y resuelve en loop no bloqueante.

Mensajes intercambiados: `ClientHello` → `HelloVerifyRequest(cookie)` → `ClientHello + cookie` → `ServerHello` → `Certificate(Server)` → `ServerHelloDone` → `Certificate(Client)` → `ClientKeyExchange (+ ChangeCipherSpec)` → `Finished` mutuo.

### 6.3.4 Fingerprint (Validación de identidad)
Hash **SHA-256** del certificado remoto enviado previamente en el SDP (`a=fingerprint:sha-256 ...`). Tras el handshake, se obtiene el certificado real del par, se recalcula su SHA-256 y se compara contra el SDP.

## 6.4 Diseño base de SRTP
- Perfil estándar **AES-128-CM + HMAC-SHA1-80**.
- **Cifrado**: AES-CTR sin padding sobre el payload RTP (header visible).
- **Integridad**: tag HMAC-SHA1 truncado a **80 bits (10 bytes)**.
- **Unicidad (diseño base)**: IV construido como `Salt + Sequence`. *(Corregido en la versión actual conforme a RFC 3711 — ver [development/architecture.md](./development/architecture.md)).*

## 6.5 Proceso completo
1. ICE termina → socket UDP estable.
2. Handshake DTLS.
3. Exportación del *keying material*.
4. Construcción de `SrtpContext`.
5. RTP saliente: cifrado AES-CTR + firmado HMAC-SHA1-80.
6. RTP entrante: verificación HMAC + descifrado AES-CTR.

## 6.6 Crates de Seguridad (base)
- `udp-dtls`: canal DTLS sobre `UdpSocket` (reemplazado internamente por `openssl::ssl` directo en la reparación actual).
- `openssl`: certificados, claves y cifrado simétrico AES-128-CTR (`Cipher::aes_128_ctr`).
- `hmac` + `sha1`: autenticación de paquetes.

## 6.7 Diagrama de secuencia

```mermaid
sequenceDiagram
    participant A as "Peer A (DTLS Cliente)"
    participant B as "Peer B (DTLS Servidor)"
    A->>B: "ClientHello"
    B->>A: "HelloVerifyRequest (cookie)"
    A->>B: "ClientHello + cookie"
    B->>A: "ServerHello"
    B->>A: "Certificate (Server)"
    B->>A: "ServerHelloDone"
    Note over A,B: "Validación de identidad vía fingerprint SHA-256 SDP"
    A->>B: "Certificate (Client)"
    A->>B: "ClientKeyExchange (+ ChangeCipherSpec)"
    A->>B: "Finished"
    B->>A: "Finished"
    Note over A,B: "export_keying_material (60 bytes)"
    A->>B: "RTP + AES-CTR(payload) + HMAC-SHA1-80"
    B->>A: "RTP + AES-CTR(payload) + HMAC-SHA1-80"
```
