# 3. RTP, RTCP y Session

> Especificación base del subsistema. Para ver correcciones de RFC 6184 / Annex-B / SRTCP RFC 3711, consultar [development/architecture.md](./development/architecture.md).

## 3.1 Introducción

Conforman el núcleo del *mediapath* en tiempo real:

- **RTP**: empaqueta frames codificados en H.264 (y luego audio Opus) y los envía por la ruta elegida.
- **RTCP**: administra estadísticas mediante mensajes de control enviados junto con RTP.
- **Session**: coordina envío y recepción RTP/RTCP y actúa como **demultiplexor** dividido en **Sender** y **Receiver**.

## 3.2 Investigación

- **RFC 3550** — *RTP: A Transport Protocol for Real-Time Applications*.
- **RFC 6184** — *RTP Payload Format for H.264 Video*:
  - **Fragmentación**: dividir un frame que excede el MTU en múltiples sub-paquetes.
  - **Desfragmentación**: esperar y reensamblar los sub-paquetes para reconstruir el frame completo.

## 3.3 RTP (`src/components/rtp/`)

### 3.3.1 Descripción
Implementa el subconjunto necesario de RFC 3550 junto con el payload específico para H.264 (y posteriormente Opus).

### 3.3.2 Diseño
- **Header**:
  - `Version`: fijo `2`.
  - `Timestamp`: marca temporal del frame; **decisión de diseño**: se incrementa por **frame completo**, por lo que todos los fragmentos de un mismo frame comparten timestamp.
  - `Sequence Number`: incremental por paquete RTP.
  - `SSRC`: identificador aleatorio del emisor al iniciar la comunicación.
- **Payload**:
  - Datos divididos en **NAL Units**.
  - Si exceden ~**1500 bytes**, se fragmentan en formato **FU-A** (RFC 6184) y se reensamblan antes de decodificar.

## 3.4 RTCP (`src/components/rtcp/`)

### 3.4.1 Descripción
Complementa a RTP generando reportes de emisor, receptor y desconexión (**SR**, **RR**, **BYE**) para medir latencia, pérdida y sincronización.

### 3.4.2 Diseño
Tipos definidos en RFC 3550:
- `Sender Report (SR)` — activo.
- `Receiver Report (RR)` — activo.
- `Source Description (SDES)` — diseñado, disponible para expansión.
- `BYE` — activo (cierre ordenado).
- `APP` — diseñado, disponible para expansión.

**Estadísticas:**
- **Sender Stats** (actualizadas al enviar RTP): paquetes enviados, bytes enviados, último RTP timestamp, último NTP timestamp y `Feedback Stats`.
- **Receiver Stats** (actualizadas al recibir RTP): paquetes recibidos, bytes recibidos, paquetes perdidos, jitter y mediciones de tiempo/delay.
- **Caso especial `Feedback Stats`**: los *Report Blocks* que llegan en SR/RR se almacenan en una estructura separada dentro de `Sender Stats` para no contaminar las métricas propias de envío.

## 3.5 Session (`src/app/ui_components/managers/session_handler/`)

### 3.5.1 Descripción
Evolucionó de coordinador RTP/RTCP a **demultiplexor centralizado** (video, audio y DTLS/SCTP).

**Decisión de diseño**: RTP y RTCP (y luego DTLS) viajan **multiplexados en un único socket UDP** obtenido por ICE.

### 3.5.2 Diseño
Dividido en dos subcomponentes ejecutados en hilos separados durante la llamada:
- **Sender**: posee el socket de escritura, envía RTP/RTCP y mantiene estadísticas de envío.
- **Receiver**: posee el socket de lectura, recibe/demultiplexa paquetes y actualiza estadísticas de recepción.
