# 5. Interfaz Gráfica (`egui`/`eframe`) y Pipelines

> Especificación base del subsistema. Para ver el desacople de audio directo y correcciones de UI, consultar [development/architecture.md](./development/architecture.md).

## 5.1 Introducción

Capa visual reactiva para gestionar videollamadas WebRTC según los estados de la aplicación, construida con **`egui`** y **`eframe`**.

## 5.2 Investigación

- **GTK** (descartada): muy completa, pero orientada a aplicaciones complejas con manejo más pesado de señales/callbacks y mayor curva de aprendizaje.
- **`egui` / `eframe`** (elegida):
  - Integración directa con hilos y canales en Rust.
  - **Modo inmediato** (*immediate mode*): redibuja cada frame, ideal para video en tiempo real y texturas dinámicas.
  - Ligereza, simplicidad declarativa y buena compatibilidad gráfica.

## 5.3 Diseño

Articulado alrededor de `App`, que controla el flujo, posee los componentes y redirige eventos.

### 5.3.1 Estado (`state`)
Mantiene la situación actual de la aplicación y llamada, determinando qué pantalla renderizar.

### 5.3.2 Eventos y Pipelines

Cuatro tipos de eventos gestionados en **dos pipelines**:
1. `UI Events`, `Client Events`, `Server Events` → **Main Pipeline** (hilo principal).
2. `Video Events` y `Audio Events` → **Media Pipeline** (hilo separado que orquesta `Session`, `Video` y `Audio`).

```mermaid
flowchart LR
    UIE["UI Events"] --> MP["Main Pipeline (UI Thread)"]
    CE["Client Events"] --> MP
    SE["Server Events"] --> MP

    VE["Video Events"] --> MED["Media Pipeline (Thread)"]
    AE["Audio Events"] --> MED

    MED --> SM["Session & Audio/Video Managers"]
    SM -->|"RTP Packets"| ED["Encoder / Decoder"]
    ED -->|"Decoded Frames"| MP
    SM -->|"RTCP Packets"| MP
```

### 5.3.3–5.3.5 Managers, Connecting y Server
- **Managers**: puente entre UI y protocolos, invocados según eventos/estados.
- **Connecting**: encapsula negociación SDP, ICE y DTLS, entregando el socket seguro.
- **Server**: traduce mensajes JSON/mTLS del servidor a eventos de la aplicación.

### 5.3.6 Session (`SessionHandler`)

Los módulos `Sender` y `Receiver` actúan como APIs de procesamiento, mientras **`SenderWorker`** y **`ReceiverWorker`** operan en hilos separados con interfaz `Start` y cierre ordenado (`join`):

```mermaid
sequenceDiagram
    participant UA as "UI Cliente A"
    participant SA as "SessionSender A"
    participant RA as "SessionReceiver A"
    participant NET as "Socket (UDP)"
    participant RB as "SessionReceiver B"
    participant SB as "SessionSender B"
    participant UB as "UI Cliente B"

    UA->>SA: "Botón 'Salir' presionado"
    SA->>NET: "RTCP BYE (leave call)"
    NET->>RB: "RTCP BYE entrante"
    RB->>SB: "RTCP BYE (received bye from remote)"
    RB->>UB: "Notificar BYE remoto"
    SB->>NET: "RTCP BYE (confirmación)"
    UB->>UB: "Apagar todos los componentes"
    NET->>RA: "RTCP BYE entrante"
    RA->>UA: "Notificar confirmación BYE"
    UA->>UA: "Apagar todos los componentes"
```

### 5.3.7 Video (`VideoManager` — 3 threads)
Todos con mecanismo de apagado y `join`:
1. **Capture**: lee cámara, envía preview local (RGBA/BGR) al hilo principal e I420 al encoder.
2. **Encoder**: buffer protegido por `Mutex` (solo descarta si está lleno); codifica y devuelve al pipeline para RTP.
3. **Decoder**: buffer con descarte por límite/delay protegido por `Mutex`; decodifica y envía frames a la UI.

### 5.3.8 Audio (`AudioManager` — 3 threads)
1. **Capture**: usa `CPAL` para micrófono, con botón mute/unmute.
2. **Encoder**: buffer PCM → Opus → `Session`.
3. **Decoder**: buffer simple (descarta el más viejo solo si se llena al insertar; **no descarta por timestamp al extraer** para evitar cortes audibles).

### 5.3.9 Screens
Abstracción de pantallas que emiten eventos al `UI Pipeline` y reaccionan a cambios de estado para transicionar entre etapas de la llamada.

## 5.4 Conclusión
`egui`/`eframe` junto al modelo de eventos y pipelines permitió manejar la concurrencia creciente manteniendo una UI reactiva, modular y extensible.
