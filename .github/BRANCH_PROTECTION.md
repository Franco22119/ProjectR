# Protección de Ramas, Etiquetas y Backlog Inicial (GitHub)

> Aplicar estas reglas en GitHub apenas se conecte el plugin/MCP de GitHub y se cree el repositorio remoto.

## 1. Reglas de protección de ramas

### `main` (producción / releases estables)
- Require a pull request before merging (solo desde `develop`).
- Require approvals: **1** (revisión del Orquestador).
- Require status checks to pass before merging (`CI`).
- Require conversation resolution before merging.
- Block force pushes & branch deletions.
- Do not allow bypassing the above settings (salvo admin en emergencias).

### `develop` (integración diaria)
- Require a pull request before merging (desde `feature/*`, `fix/*`, `refactor/*`).
- Require approvals: **1** (validación del Agente Tester con evidencia en el PR).
- Require status checks to pass before merging (`CI`).
- Require conversation resolution before merging.
- Block force pushes & branch deletions.

## 2. Etiquetas recomendadas (Labels)

- **Roles**: `role:orchestrator`, `role:dev`, `role:test`
- **Estado**: `status:ready-for-dev`, `status:in-progress`, `status:ready-for-test`, `status:verified`, `status:changes-requested`
- **Áreas**: `area:security`, `area:server`, `area:ice-stun`, `area:sdp`, `area:media-video`, `area:media-audio`, `area:sctp`, `area:ui`, `area:docs`, `area:ci`
- **Prioridad**: `priority:high`, `priority:medium`, `priority:low`

## 3. Backlog inicial sugerido (Issues a crear)

1. `[DEV] Eliminar hilo router MediaPipeline y usar canales tipados` (`area:media-video`, `priority:medium`)
2. `[DEV] Agregar RTCP PLI y bitrate adaptativo en OpenH264` (`area:media-video`, `priority:high`)
3. `[DEV] Negociar audio Opus y data-channel SCTP en SDP` (`area:sdp`, `priority:medium`)
4. `[DEV] Agregar TURN / Trickle ICE / ICE restart` (`area:ice-stun`, `priority:medium`)
5. `[DEV] Migrar rustls::*::builder() a builder_with_provider()` (`area:server`, `priority:low`)
6. `[DEV] Actualizar doctests antiguos en src/components/connecting/agent.rs` (`area:docs`, `priority:low`)
7. `[QA] Crear test automatizado E2E de llamada 1 vs 1 y transferencia SCTP` (`role:test`, `area:sctp`, `priority:high`)
8. `[QA] Cobertura de tests para server/messages/* y UI state machine` (`role:test`, `area:ui`, `priority:medium`)
