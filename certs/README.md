# Certificados Locales (mTLS)

Por seguridad, `*.key`, `*.crt` y `*.pem` están excluidos en `.gitignore`. **Nunca subas `ca.key` ni claves privadas al repositorio.**

## Generación de CA para desarrollo local

```bash
openssl req -x509 -newkey rsa:2048 -nodes \
  -keyout certs/ca.key \
  -out certs/ca.crt \
  -days 3650 \
  -subj "/CN=ProjectR-Local-CA"
```

## Aprovisionamiento automático

Al iniciar `server config.conf`, el servidor genera automáticamente (si no existen):
- `certs/server.crt` y `certs/server.key`
- `certs/client.crt` y `certs/client.key`

Para clientes remotos en LAN, distribuir **únicamente** `ca.crt`, `client.crt` y `client.key` (nunca `ca.key`).

> Nota: Las llamadas P2P DTLS 1.2 **no** usan esta CA; generan certificados autofirmados efímeros en memoria verificados por fingerprint SHA-256 vía SDP.
