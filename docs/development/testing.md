# Testing — ProjectR

Guía verificada de pruebas unitarias, de integración, seguridad y rendimiento en Windows.

---

## 1. Inventario Actual

| Suite | Cantidad | Estado verificado (Windows MSVC) |
|---|---|---|
| Tests unitarios (`cargo test --lib -- --test-threads=1`) | **145** (138 previas + 7 tests de regresión A-02 en `connection_handler.rs` y `tcp_listener.rs`) | ✅ Verificados por área en PR #13 (`connection_handler`: 6/6, `tcp_listener`: 2/2, `server`: 41/41, `protocol`: 13/13, `security`: 10/10, `srtp`: 5/5; `0 failed`) |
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
  - Regresión A-02 en `connection_handler.rs` y `tcp_listener.rs` (Issue #12 / PR #13): `test_idle_timeouts_unauth_shorter_than_auth`, `test_read_bounded_line_valid_and_fragmented`, `test_read_bounded_line_rejects_oversized_without_newline`, `test_read_bounded_line_invalid_utf8_no_panic`, `test_tls_handshake_global_timeout_slowloris`, `test_connection_permit_enforces_limit_and_releases_on_drop` y `test_connection_permit_releases_on_panic`.
  - `test_rejects_injection_chars` y verificación PBKDF2 (`user_manager.rs`).
  - Regresión A-01 en `user_manager.rs` (Issue #9 / PR #10): `test_legacy_login_different_length_does_not_panic`, `test_legacy_login_ok`, `test_hex_to_bytes_handles_utf8_and_invalid_inputs`, `test_verify_password_malformed_pbkdf2_returns_false` y `test_load_from_file_ignores_comments_and_blank_lines`.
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
