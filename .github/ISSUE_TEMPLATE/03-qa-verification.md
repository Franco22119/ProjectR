---
name: "Verificación QA (Tester)"
about: "Validación de PR, regresiones, seguridad o benchmark"
title: "[QA] "
labels: ["role:test", "status:ready-for-test"]
assignees: []
---

## PR / Rama a verificar
PR: #<id>

## Plan de pruebas
- [ ] Tests unitarios (`cargo test --lib -- --test-threads=1`)
- [ ] Tests de integración relevantes (`cargo test --test <nombre>`)
- [ ] Checks de seguridad / edge cases
- [ ] Benchmark (si aplica media/720p30)

## Evidencia requerida
Pegar comando exacto y salida resumida en el comentario del PR.

## Resultado
- [ ] Aprobado (`status:verified`)
- [ ] Requiere cambios (`status:changes-requested`)
