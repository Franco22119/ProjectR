# 8. Audio: Encoder / Decoder Opus

> Especificación base del subsistema. Para ver fixes de Windows WASAPI, `Application::Voip`, 20 ms y ruta directa al reproductor, consultar [development/architecture.md](./development/architecture.md).

## 8.1 Introducción

Transforma audio capturado en formato **PCM** (`f32`) a formato comprimido mediante el códec **Opus**.

## 8.2 Investigación

**Opus** (estándar **RFC 6716**) es el códec estándar de videoconferencia y WebRTC, eficiente para tiempo real y modular para separar compresión y reconstrucción.

## 8.3 Encoder (`src/components/audio_encoder/`)
- Convierte bloques PCM `&[f32]` a paquetes comprimidos Opus (`Vec<u8>`).
- Desacoplado del origen de captura (reutilizable).

## 8.4 Decoder (`src/components/audio_decoder/`)
- Inicializado con parámetros compatibles con el encoder (`sample_rate`, `channels`, `frame_size`).
- Decodifica paquetes Opus a bloques PCM `Vec<f32>` listos para reproducción.

## Flujo de Audio

```mermaid
sequenceDiagram
    participant CAP as "AudioCaptureThread (CPAL Input)"
    participant ENC as "AudioEncoder (Opus)"
    participant DEC as "AudioDecoder (Opus)"
    participant PLY as "AudioPlayer (CPAL Output)"
    CAP->>CAP: "CPAL input callback (data: &[f32])"
    CAP->>ENC: "AudioBuffer (Vec<f32>)"
    ENC->>ENC: "encode(pcm: &[f32])"
    ENC->>DEC: "Paquete Opus (Vec<u8>)"
    DEC->>DEC: "decode(packet: &[u8])"
    DEC->>PLY: "Audio PCM (Vec<f32>)"
    PLY->>PLY: "CPAL output callback (out: &mut [f32])"
```
