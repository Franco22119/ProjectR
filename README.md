# ProjectR

Aplicación de videollamadas P2P estilo WebRTC escrita en Rust (720p@30fps, audio Opus, DTLS 1.2 + SRTP/SRTCP RFC 3711, ICE/STUN RFC 8445, transferencia de archivos SCTP sobre DTLS y servidor de señalización mTLS).

## Documentación

- [docs/README.md](./docs/README.md) — Documentación técnica por subsistema (SDP, ICE/STUN, RTP/RTCP, Video, UI, Seguridad, Señalización, Audio, SCTP y dependencias).
- [docs/development/architecture.md](./docs/development/architecture.md) — Arquitectura actual y cambios frente al diseño base.
- [docs/development/testing.md](./docs/development/testing.md) — Suites de pruebas, comandos en Windows y benchmark 720p.
- [docs/development/agents.md](./docs/development/agents.md) — Flujo multi-agente (**Orquestador**, **Desarrollador**, **Tester**), ramas y PRs.
- [docs/development/changes_vs_original.md](./docs/development/changes_vs_original.md) — Registro detallado de cambios aplicados.

## Requisitos y Compilación

### Windows (`x86_64-pc-windows-msvc`)
1. Instalar toolchain MSVC (VS Build Tools / VS 2022), **LLVM 19** (`C:\llvm19`), **CMake**, **NASM**, **Strawberry Perl** y **OpenCV 4.11** (`C:\opencv`).
2. Copiar `.cargo/config.toml.example` a `.cargo/config.toml` y ajustar las rutas si difieren.
3. Generar certificados locales mTLS (ver [certs/README.md](./certs/README.md)).
4. Compilar:
   ```powershell
   $env:PATH = "C:\llvm19\bin;C:\Program Files\CMake\bin;%LOCALAPPDATA%\bin\NASM;C:\Strawberry\perl\bin;C:\opencv\build\x64\vc16\bin;$env:PATH"
   cargo build --release --bins
   Copy-Item "C:\opencv\build\x64\vc16\bin\opencv_world4110.dll" "target\release\" -Force
   ```

### Linux (Ubuntu/Debian)
```bash
sudo apt install -y \
  build-essential pkg-config clang libclang-dev \
  libopencv-dev libopencv-video-dev libopencv-imgcodecs-dev \
  libssl-dev v4l-utils libasound2-dev libudev-dev cmake nasm libgtk-3-dev
cargo build --release --bins
```

## Cómo ejecutar (llamada 1 vs 1)

En 3 terminales desde la raíz del proyecto:
```powershell
# Terminal 1: Servidor de señalización
.\target\release\server.exe config.conf

# Terminal 2: Cliente 1
.\target\release\client.exe config.conf

# Terminal 3: Cliente 2
.\target\release\client.exe config.conf
```
Registrá/logueá dos usuarios distintos (ej. `a` y `b`), llamá desde uno al otro y aceptá la llamada entrante. *(En una sola PC, Windows solo permite que un proceso use `camera_id = 0` a la vez.)*

## Tests

Ver comandos detallados en [docs/development/testing.md](./docs/development/testing.md). En Windows usar `--test-threads=1` para la suite `--lib` por exclusividad del driver de cámara MSMF.

## Flujo Git / Multi-Agente

- `main`: releases estables (solo PR desde `develop`).
- `develop`: integración (solo PR desde `feature/*` / `fix/*` con validación QA).
- Roles y plantillas en [docs/development/agents.md](./docs/development/agents.md) y `.github/`.
