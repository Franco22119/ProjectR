# 2. ICE (Interactive Connectivity Establishment) y STUN

> Especificación base del subsistema. Para ver correcciones RFC 8445 / fallback host aplicadas posteriormente, consultar [development/architecture.md](./development/architecture.md).

## 2.1 Introducción

**ICE** es el mecanismo de WebRTC que permite a dos peers encontrar la ruta más óptima y estable para conectarse:

- Recolecta rutas posibles denominadas **candidatos** (*Gathering Candidates*).
- Comprueba dichas rutas mediante pings llamados **connectivity checks**.
- Fija la conexión directa seleccionada (`selected pair`) para los protocolos posteriores de WebRTC.

## 2.2 Investigación

Fuentes consultadas:
- **RFC 8445** — Interactive Connectivity Establishment (ICE).
- **RFC 5389** — Session Traversal Utilities for NAT (STUN).
- *WebRTC for the Curious*.

Flujo general:
1. **Gathering**: cada peer reúne sus candidatos locales (`host` y `srflx`).
2. **Intercambio vía SDP**: cada peer conoce los candidatos remotos.
3. **Connectivity Checks (RFC 5389)**: pruebas con mensajes STUN Binding Request/Response.
4. **Selección de mejor ruta y creación de sesión**: entrega del socket UDP directo a las capas siguientes.

## 2.3 Diseño

Se implementó una versión simplificada/reducida de ICE enfocada en los pasos y validaciones esenciales para llamadas P2P 1 vs 1.

### 2.3.1 Agente ICE (`agent.rs`)

Coordinador central que gestiona fases, estados, checklist, candidatos y mediación por canales con el `Listener`.

| Estado | Descripción |
|---|---|
| `Inicio` | Estado inicial tras crear el agente. |
| `Running` | Ejecutando connectivity checks. |
| `Completed` | Finalizó ICE con una ruta válida seleccionada. |
| `Connected` | Conexión establecida y operativa. |
| `Failed` | Fallo irrecuperable; bloquea el avance del agente. |

### 2.3.2 Candidatos y Pares de Candidatos (`candidates.rs`, `candidate_pairs.rs`)

- **Tipos implementados**:
  - `host`: IP local obtenida mediante la crate `local-ip-address`.
  - `srflx`: obtenido enviando un `Binding Request` simple al servidor STUN público de Google. *Limitación original*: por el diseño reducido no completaba connectivity checks como ruta principal.
- **Pares de candidatos**: combinación `(local, remoto)` con prioridad calculada según **RFC 8445 §5.1.2.1**.

| Estado del par | Descripción |
|---|---|
| `Frozen` | Estado inicial al crearse los pares. |
| `Waiting` | En espera de entrar en los connectivity checks. |
| `InProgress` | Primer mensaje (`request`/`response`) enviado. |
| `Valid` | Primer mensaje recibido. |
| `Nominated` | Nominado al recibir la primera respuesta (solo lado **controlador**). |
| `Succeeded` | Controlador: recibe `Response` a un `Request` con `Use-Candidate`. Controlado: recibe `Request` con `Use-Candidate`. |
| `Failed` | Error reportado por el `Listener` u otra validación. |

El primer par `Succeeded` marca el agente como `Completed`, cierra el `Listener` y habilita la creación del *data socket*.

### 2.3.3 Checklist (`checklist.rs`)

Almacena todos los pares de candidatos y sus estados. Su dueño exclusivo es el `Agent`.

### 2.3.4 Mensajes STUN (`stun_message.rs`)

Subconjunto de **RFC 5389** con dos tipos de mensajes: **Binding Request** y **Binding Response**.

**Header común:**
- `MsgType`: `Request` o `Response`.
- `Length`: longitud del cuerpo excluyendo el header.
- `MagicCookie`: valor fijo definido en RFC 5389.
- `Transaction_ID`: identificador aleatorio.

### 2.3.5 STUN Binding Request
- `Header`
- `USERNAME` (`ufrag_remoto:ufrag_local` / concatenación de credenciales)
- `PRIORITY` (prioridad del candidato)
- `USE-CANDIDATE` (flag para marcar el par como `Succeeded`)

### 2.3.6 STUN Binding Response
- `Header`
- `XOR-MAPPED-ADDRESS` (IPv4 enmascarada con `MagicCookie`)

**Atributo de seguridad compartido (`MESSAGE-INTEGRITY`):**
- Hash **HMAC-SHA1** sobre el mensaje utilizando la contraseña intercambiada en SDP.
- El receptor recalcula y compara; si no coincide, descarta el mensaje como inválido.

### 2.3.7 Connectivity Checks (`connectivity_checks.rs`)

Roles estrictos:
- **Controller (Controlador)**: inicia los checks y decide el par `Succeeded`.
- **Controlled (Controlado)**: solo responde mensajes entrantes.

**Protocolo simplificado — Cuádruple Handshake:**

```mermaid
sequenceDiagram
    participant C as "Controlador"
    participant D as "Controlado"
    C->>D: "1. STUN Binding Request"
    D->>C: "2. STUN Binding Response"
    C->>D: "3. STUN Binding Request (USE-CANDIDATE)"
    D->>C: "4. STUN Binding Response"
    Note over C,D: "Ambos ICE terminan y comienzan DTLS"
```

### 2.3.8 Listener (`listener.rs`)

Opera en un **thread separado** propietario del socket UDP para enviar/recibir STUN. Desacopla E/S de red del `Agent` mediante **canales bidireccionales** (enfoque *lock-free*), manteniendo al agente reactivo.

### 2.3.9 Conclusión (Ventajas y Limitaciones)

- **Ventajas**: menores tiempos de conexión, validaciones simples y clara separación por canales.
- **Limitaciones**:
  - `srflx` no completa checks como ruta principal y no existe **TURN**.
  - Menos comprobaciones exhaustivas que el RFC 8445 completo.
  - **Sin ICE restart** (ante un fallo debe reiniciarse todo desde cero).

### 2.3.10 Extras (Decisiones de desarrollo)

- Concurrencia priorizando canales (*lock-free*).
- Apego práctico al estándar descartando complejidad accesoria.
- Escalabilidad y modularidad alrededor del `Agent`.
- `Host` tiene la mayor prioridad; si está disponible siempre se elige como *best pair*.
