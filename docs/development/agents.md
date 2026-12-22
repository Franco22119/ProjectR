# Agents — Gobernanza Multi-Agente (ProjectR)

Estándar operativo para trabajar en el repositorio mediante **tres roles de agentes separados y controlados**, usando Issues, Pull Requests y ramas protegidas (`main` y `develop`).

---

## 1. Roles y Responsabilidades

| Rol | Puede hacer | **No** puede hacer |
|---|---|---|
| **Agente Orquestador** | Crear/priorizar Issues y Epics; descomponer tareas con criterios de aceptación; asignar etiquetas (`role:dev`, `role:test`, `area:*`, `priority:*`); revisar cumplimiento arquitectónico; coordinar handoffs; promover `develop → main` vía PR. | No modifica código de producción directamente (`src/**`, `tests/**`), salvo documentación de gobierno o plantillas `.github/`. |
| **Agente Desarrollador** | Tomar Issues asignados (`role:dev`); crear rama desde `develop` (`feature/<id>-<slug>`, `fix/<id>-<slug>`, `refactor/<id>-<slug>`); implementar el cambio mínimo necesario; ejecutar `cargo check` / `fmt` / `clippy` / tests del área; actualizar `docs/development/architecture.md` si cambia diseño o contratos; abrir PR hacia `develop`. | No hace push directo a `main` ni a `develop`; no se auto-aprueba; no marca Issues como cerrados sin validación del Tester. |
| **Agente Tester** | Tomar PRs listos (`status:ready-for-test`) o Issues (`role:test`); ejecutar suite unitaria/integración, checks de seguridad y pruebas manuales cuando aplique; documentar evidencia exacta (comandos + SO/toolchain + salida); reportar regresiones o abrir Issues de bug; aprobar o pedir cambios en el PR; actualizar `docs/development/testing.md`. | No modifica lógica de negocio en `src/**` (solo tests si el Issue lo solicita explícitamente); no mergea PRs sin aprobación del Orquestador si hay cambios de arquitectura. |

---

## 2. Flujo de Ramas y Restricciones

```mermaid
flowchart LR
    M["main (estable / release)"]
    D["develop (integración)"]
    F["feature/* | fix/* | refactor/* | test/* | docs/* | chore/*"]

    D -->|"PR + QA OK + Orquestador"| M
    D --> F
    F -->|"PR + Test OK + Review"| D
```

- **`main`**: solo recibe merges desde `develop` (releases estables). Protegida: sin pushes directos, sin force-push, requiere PR + checks en verde.
- **`develop`**: rama de integración diaria. Protegida: sin pushes directos, sin force-push, requiere PR + aprobación/evidencia de QA (`Agente Tester`) + checks en verde.
- **Ramas de trabajo**: siempre creadas desde `develop`, con alcance acotado a un solo Issue (`Closes #<N>`).

---

## 3. Protocolo de Handoff entre Agentes

1. **Orquestador → Desarrollador**: Issue con plantilla `.github/ISSUE_TEMPLATE/02-dev-task.md`, criterios de aceptación verificables, archivos afectados, invariantes a respetar y label `status:ready-for-dev`.
2. **Desarrollador → Tester**: PR abierto contra `develop` usando `.github/PULL_REQUEST_TEMPLATE.md`, enlace al Issue (`Closes #<N>`), resumen de cambios, comandos ejecutados y label `status:ready-for-test`.
3. **Tester → Orquestador**: comentario con evidencia de pruebas en el PR (`status:verified` si pasa todo, o `status:changes-requested` + pasos concretos para reproducir).
4. **Límite de iteraciones**: si un mismo PR falla QA **más de 2 veces consecutivas**, el Tester detiene el ciclo y escala el Issue al Orquestador para revisar el alcance o el diseño.
5. **Cierre**: merge por squash o merge commit hacia `develop`, borrado de rama de trabajo y cierre del Issue.

---

## 4. Convenciones de Commits

Usar *Conventional Commits* en inglés o español consistente:
- `feat(<scope>): ...` — nueva funcionalidad aprobada.
- `fix(<scope>): ...` — corrección de bug o vulnerabilidad.
- `refactor(<scope>): ...` — mejora interna sin cambio de comportamiento.
- `test(<scope>): ...` — pruebas unitarias/integración.
- `docs(<scope>): ...` — documentación.
- `chore(<scope>): ...` — build, CI, repo, dependencias.

---

## 5. Invariantes Técnicas y de Seguridad (No Romper)

Todos los agentes deben preservar estas invariantes salvo que el Issue explícitamente indique modificarlas:

- **Seguridad criptográfica y de red**: no relajar validación de fingerprint SHA-256 en DTLS, `MESSAGE-INTEGRITY` (HMAC-SHA1) en STUN, auth `401` en el servidor, ni `MAX_JSON_DEPTH` en el parser JSON.
- **Manejo de errores**: no introducir nuevos `.unwrap()` ni `.expect()` en rutas críticas de servidor, red, criptografía, SCTP o manejo de archivos (usar `Result`/errores tipados).
- **Concurrencia y audio**: mantener el orden de locks actual en SCTP y mantener el audio decodificado en ruta directa hacia el reproductor (`AudioPlayer`), **sin** pasar por `App::update`.
- **Windows / MSMF (cámara y video)**: al ejecutar pruebas de video o cámara en Windows, usar siempre `--test-threads=1` para evitar colisiones de acceso al dispositivo por MSMF.

---

## 6. Matriz de Verificación Mínima por Área

| Área modificada | Checks mínimos requeridos |
|---|---|
| Cualquier PR | `cargo fmt --check`, `cargo clippy` (si está disponible), `cargo check --all-targets` |
| `src/server/**`, `src/components/protocol/**` | Tests unitarios de servidor/protocolo (`cargo test`) + casos negativos/borde si aplica |
| `src/components/security/**`, `srtp/**`, `connecting/**` | Tests de criptografía/STUN/ICE + verificación de que no se relajó ninguna invariante §5 |
| `src/app/.../session_handler/**`, `files/**` | Tests de SCTP/FU-A/FileManager verificando tamaño e integridad |
| `src/app/.../media/video/**`, `encoded/**`, `decoder/**` | `cargo test -- --test-threads=1` en Windows (indicar si se usó cámara real o modo headless) |
| `src/app/.../media/audio/**` | Tests de audio / verificación manual si involucra dispositivos WASAPI/CPAL |
| `docs/**` | Revisión de enlaces rotos y consistencia con el código real |

### Formato mínimo de evidencia del Tester

Todo comentario de QA en un PR debe incluir:
- **Veredicto**: `status:verified` o `status:changes-requested`.
- **Entorno**: sistema operativo, versión de toolchain (`rustc`/`cargo`) y si hubo hardware real (cámara/micrófono).
- **Comandos exactos ejecutados** y resumen de resultado (`passed` / `failed` / `ignored`).
- Si hubo fallos: **pasos concretos para reproducir** y log/fragmento relevante.

---

## 7. Archivos Versionados, Ignorados y Documentación Viva

- **Nunca** commitear: `certs/*.key`, `certs/*.crt`, `certs/*.pem`, `bdd/user_db.txt`, `.cargo/config.toml`, `logs/`, `target/` ni `graphify-out/`.
- **Sí versionar**: `Cargo.lock` y `.cargo/config.toml.example` (plantilla sin rutas/secretos locales).
- **Lectura previa**: leer `docs/development/architecture.md` y `docs/development/testing.md` antes de proponer cambios. Si existe `graphify-out/graph.json`, consultarlo primero para mapear dependencias antes de lanzar búsquedas extensas.
- **`docs/development/changes_vs_original.md`**: se mantiene como registro histórico frente al código original (congelado salvo actualización explícita solicitada por el Orquestador).
- Mantener cambios mínimos y enfocados al Issue; no mezclar refactors no pedidos.

---

## 8. A desarrollar

Pendiente de configuración una vez automatizado el repositorio remoto:

- [ ] Configuración concreta de permisos/tokens y cuentas de bot separadas por rol (si se automatiza con GitHub Apps).
- [ ] Triggers/webhooks automáticos entre Orquestador, Desarrollador y Tester.
- [ ] Integración de `CODEOWNERS` una vez definidos los usuarios/teams reales de GitHub.
- [ ] Métricas de desempeño/SLA de revisión entre agentes.