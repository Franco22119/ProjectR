# Testing — ProjectR

Guía verificada de pruebas unitarias, de integración, seguridad y rendimiento en Windows.

---

## 1. Inventario Actual

| Suite | Cantidad | Estado verificado (Windows MSVC) |
|---|---|---|
| Tests unitarios (`cargo test --lib -- --test-threads=1`) | **133** (132 en corrida completa + `test_dtls_client_retries_when_server_starts_late` agregado después) | ✅ Todos pasan (`0 failed`) |
| `tests/handler_rtp_rtcp.rs` | 1 | ✅ `ok` (1.02 s) |
| `tests/ice_integration.rs` | 1 | ✅ `ok` (1.63 s) |
| `tests/test_de_integracion_audio.rs` | 1 | ✅ `ok` (0.22–0.24 s) |
| `tests/test_oferta_sdp.rs` | 4 | ✅ `ok` (0.05 s) |
| `tests/test_parseo_sdp.rs` | 2 | ✅ `ok` (0.00 s) |
| `tests/coder_encoder.rs` | 1 | ✅ `ok` (3.06 s, cámara real → 15/15 frames) |

---

## 2. Cobertura de Seguridad y Regresión Agregada

- **SRTP / SRTCP RFC 3711** (`src/components/srtp/context.rs`):
  - `test_protect_unprotect` (cifrado + descifrado con emisores/receptores separados).
  - `test_rejects_tampered_and_replay` (rechazo de MAC alterado y paquetes repetidos).
  - `test_no_keystream_reuse_across_consecutive_packets` (bloques AES-CTR distintos entre paquetes consecutivos).
  - `test_srtcp_roundtrip_and_replay` (RTCP autenticado/cifrado + anti-replay).
  - `test_iv_layout_rfc3711` (bytes `[14..16] == [0, 0]`, separación por SSRC y seq).
- **DTLS 1.2** (`src/components/security/dtls.rs`):
  - `test_use_send_recv_dtls` (handshake mutuo con fingerprint SHA-256).
  - `test_dtls_rejects_mismatched_fingerprint` (rechazo obligatorio ante mismatch).
  - `test_dtls_client_retries_when_server_starts_late` (reintento automático ante retardo ICE→DTLS en Windows).
- **Fingerprint** (`src/components/security/fingerprint.rs`):
  - `test_parse_fingerprint_rejects_sha1` (solo acepta `sha-256`).
- **Servidor de señalización**:
  - `test_unauthenticated_commands_rejected_401` (`connection_handler.rs`).
  - `test_rejects_injection_chars` y verificación PBKDF2 (`user_manager.rs`).
  - `parse_rejects_excessive_nesting_depth` (`parser_json.rs`).
- **Configuración**:
  - `test_config_from_file` (`config.rs`, verifica ausencia de comillas literales en `[sdp]` e `[ice]`).

---

## 3. Comandos de Ejecución en Windows (PowerShell)

Pre-requisito: `.cargo/config.toml` configurado (ver `.cargo/config.toml.example`) y herramientas en `PATH`:

```powershell
$env:PATH = "C:\llvm19\bin;C:\Program Files\CMake\bin;%LOCALAPPDATA%\bin\NASM;C:\Strawberry\perl\bin;C:\opencv\build\x64\vc16\bin;$env:PATH"

# Unit tests (usar --test-threads=1 porque MSMF de Windows no admite 2 aperturas simultáneas de webcam)
cargo test --lib -- --test-threads=1

# Tests de integración
cargo test --test handler_rtp_rtcp
cargo test --test ice_integration
cargo test --test test_de_integracion_audio
cargo test --test test_oferta_sdp
cargo test --test test_parseo_sdp
cargo test --test coder_encoder

# Tests puntuales de DTLS / SRTP
cargo test --lib dtls -- --nocapture
cargo test --lib srtp -- --nocapture

# Benchmark release 720p H.264 (resultado medido: 1303.36 FPS promedio en 100 frames)
cargo test --release --lib test_encode_fps -- --nocapture
```

### Smoke test manual del servidor release

```powershell
$p = Start-Process -FilePath "target\release\server.exe" -ArgumentList "config.conf" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
$tc = New-Object System.Net.Sockets.TcpClient
$tc.Connect("127.0.0.1", 9000)
$tc.Connected  # Debe ser True
$tc.Close()
Stop-Process -Id $p.Id -Force
```

---

## 4. A desarrollar

No existe todavía información o automatización para:

- [ ] Tests unitarios para `src/app/ui/**`, `screens/**`, `server_manager.rs` y `src/server/messages/*`.
- [ ] Test automatizado end-to-end de **2 clientes reales en llamada 1 vs 1** (incluyendo captura/envío de audio, video y corte ordenado).
- [ ] Test automatizado de transferencia de archivos SCTP sobre DTLS (verificando hash SHA-256 del archivo recibido y ausencia de deadlocks).
- [ ] Pruebas de carga / latencia / jitter y perfilado de memoria/CPU en 720p@30fps y 1080p@60fps.
- [ ] Validación de fidelidad de audio real (actualmente `test_de_integracion_audio` solo imprime RMS).
- [ ] Pipeline de CI automatizado en GitHub Actions con runners Linux/Windows y cámara/audio virtuales.
- [ ] Actualización de doctests antiguos en `src/components/connecting/agent.rs` (aún muestran firmas viejas de 1 argumento).
