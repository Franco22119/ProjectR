## Resumen
Closes #<numero-de-issue>

## Rol / Tipo de cambio
- [ ] `feat` / `fix` / `refactor` (Agente Desarrollador)
- [ ] `test` (Agente Tester)
- [ ] `docs` / `chore` (Orquestador / Mantenimiento)

## Qué cambió y por qué

## Verificación realizada
```text
# Comandos ejecutados y resultado (pass/fail)
```

## Checklist obligatoria
- [ ] PR apunta a `develop` (solo el Orquestador abre PR `develop -> main`).
- [ ] No incluye `certs/*.{key,crt,pem}`, `bdd/user_db.txt`, `.cargo/config.toml`, `logs/` ni `target/`.
- [ ] Sin `.unwrap()`/`.expect()` nuevos en rutas de producción o red.
- [ ] `docs/development/architecture.md` y/o `docs/development/testing.md` actualizados si corresponde.
- [ ] Label `status:ready-for-test` asignado para revisión del Agente Tester.
