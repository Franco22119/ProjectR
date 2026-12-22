# 4. Video: Encoder / Decoder H.264

> Especificación base del subsistema. Para ver soporte Windows (`CAP_DSHOW`/`cvt_color_def`/resize) y mejoras 720p@30fps, consultar [development/architecture.md](./development/architecture.md).

## 4.1 Introducción

- **Codificación y decodificación**: crate **`openh264`** (H.264).
  - *Nota histórica*: inicialmente se probó la crate `h264`, pero producía un formato incompatible con su propio decodificador, por lo que se migró a `openh264`.
- **Captura de cámara**: crate **`opencv`**, configurando resolución y FPS.

## 4.2 Investigación

Se compararon **H.264** vs **VP8**. Se eligió **H.264** por:
- Mayor adopción y soporte en navegadores y sistemas operativos.
- Mejor calidad de transmisión.
- Menor consumo de recursos.

## 4.3 Encoder (`src/components/encoded/`)

### 4.3.1 Descripción
- Los frames de cámara llegan en **BGR**.
- Se convierten a **YUV I420** (formato planar requerido por OpenH264).
- Codifica produciendo **NALUs** listos para RTP.
- El principal desafío fue el ajuste fino de parámetros de `openh264` por su impacto en FPS.
- **Prioridad de diseño**: rapidez sobre calidad, apuntando a **1280×720p a 30 FPS**.

### 4.3.2 Diseño
- Módulo de captura (`cam.rs`) con configuración de cámara que entrega frames bajo demanda.
- Pre-formateo BGR → YUV I420 y codificación con `openh264` (`encoder.rs`).

## 4.4 Decoder (`src/components/decoder/`)

### 4.4.1 Descripción
Proceso inverso: recibe NALUs, decodifica a **YUV I420**, y luego convierte a RGBA/BGR para mostrar en la interfaz.

### 4.4.2 Diseño
Dos estructuras principales:
- `NaluDecoder`: encapsula el decodificador `openh264`.
- `DecodedYuvFrame`: almacena dimensiones y planos Y, U, V intermedios.
