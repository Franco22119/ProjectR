# 7. Servidor de Señalización (mTLS + Protocolo JSON)

> Especificación base del subsistema. Para ver mejoras de seguridad (auth 401, PBKDF2-SHA256, timeouts, `SessionGuard`, `MAX_JSON_DEPTH`), consultar [development/architecture.md](./development/architecture.md).

## 7.1 Introducción

Componente central de **señalización y gestión de usuarios**: autenticación, estados de disponibilidad, sesiones activas y envío de mensajes de control entre pares.

## 7.2 Investigación

- **HTTP/REST** (descartado): overhead innecesario y requería polling para eventos push.
- **WebSockets** (descartado): estándar común, pero se optó por un protocolo propio minimalista sobre TCP+mTLS con control directo sobre parseo, serialización y framing.
- **Elegida**: **TCP + TLS mutuo (mTLS)** con protocolo propio en **JSON** delimitado por saltos de línea, inspirado en *request/response* tipo HTTP.

## 7.3 Diseño

- Loop de aceptación TCP+TLS que delega cada cliente a un **thread dedicado**.
- Estado compartido mediante **`Arc<Mutex<...>>`** y **canales** (`mpsc`).

### 7.3.1 Protocolo de comunicación

```json
{
  "header": { "type": "...", "status": 200 },
  "body": {}
}
```

- `header.type`: tipo de mensaje/operación.
- `header.status`: presente en respuestas del servidor (`200` OK, `400` error cliente, `500` error servidor).
- `body`: payload dinámico según el mensaje.

**Mensajes Cliente → Servidor:**
`LOGIN`, `LOGOUT`, `REGISTER`, `LIST_USERS`, `CALL_REQUEST`, `CALL_RESPONSE`, `CALL_END`, `SDP_OFFER`, `SDP_ANSWER` *(más `DATA_FILE` y `DATA_FILE_RESPONSE` presentes en código)*.

**Mensajes Servidor → Cliente:**
`LOGIN_RESPONSE`, `LOGOUT_RESPONSE`, `REGISTER_RESPONSE`, `LIST_USERS_RESPONSE`, `USER_STATE_CHANGED`, `CALL_REQUEST_RESPONSE`, `CALL_INCOMING`, `CALL_RESPONSE_RESULT`, `CALL_END_RESPONSE`, `SDP_OFFER`, `SDP_ANSWER`.

### Diagrama de secuencia de llamada completa

```mermaid
sequenceDiagram
    participant A as "ClientA"
    participant S as "Server (mTLS)"
    participant B as "ClientB"
    A->>S: "TLS Connect + LOGIN"
    B->>S: "TLS Connect + LOGIN"
    A->>S: "CALL_REQUEST (to=ClientB)"
    S->>B: "CALL_INCOMING (from=ClientA)"
    B->>S: "CALL_RESPONSE (accepted=true)"
    S->>A: "CallAccepted"
    A->>S: "SDP_OFFER (+ ICE candidates)"
    S->>B: "Forward SDP_OFFER"
    B->>S: "SDP_ANSWER (+ ICE candidates)"
    S->>A: "Forward SDP_ANSWER"
    Note over A,B: "P2P directo: ICE -> DTLS 1.2 -> SRTP"
    A->>B: "SRTP Video/Audio + RTCP"
    A->>B: "RTCP BYE"
    A->>S: "CALL_END"
    B->>S: "CALL_END"
    S->>A: "Mark available + UserListUpdate"
    S->>B: "Mark available + UserListUpdate"
```

### 7.3.2 Manejo de estados
- **`UserManager`**: registro, validación de credenciales y persistencia en archivo plano (`bdd/user_db.txt`).
- **`SessionManager`**: usuarios conectados (`username → channel_tx`), `connect_user`, `disconnect_user`, `user_list_update`.

## 7.4 Seguridad
Comunicación cliente-servidor sobre **TCP + mutual TLS (mTLS)** usando **`rustls`**.

## 7.5 Conclusión
Arquitectura modular con un thread por cliente, mTLS, protocolo JSON propio y tipado fuerte en Rust.
