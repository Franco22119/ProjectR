---
name: "Tarea de Desarrollo (Dev)"
about: "Implementación o corrección acotada sobre una rama desde develop"
title: "[DEV] "
labels: ["role:dev", "status:ready-for-dev"]
assignees: []
---

## Descripción

## Rama esperada
`feature/<id>-<slug>` o `fix/<id>-<slug>` (desde `develop`)

## Archivos / Módulos afectados

## Criterios de aceptación
- [ ] Cambio mínimo que resuelve el Issue sin refactors fuera de alcance.
- [ ] `cargo check --bins --tests` pasa sin nuevos warnings/errores.
- [ ] Tests unitarios correspondientes agregados/actualizados.
- [ ] `docs/development/architecture.md` actualizado si cambia el diseño.

## Handoff
Al abrir el PR hacia `develop`, asignar label `status:ready-for-test`.
