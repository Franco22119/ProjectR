# Agents — Gobernanza Multi-Agente (ProjectR)

Estándar operativo para trabajar en el repositorio mediante **tres roles de agentes separados y controlados**, usando Issues, Pull Requests y ramas protegidas (`main` y `develop`).

---

## 1. Roles y Responsabilidades

| Rol | Puede hacer | **No** puede hacer |
|---|---|---|
| **Agente Orquestador** | Crear/priorizar Issues y Epics; descomponer tareas con criterios de aceptación; asignar etiquetas (`role:dev`, `role:test`, `area:*`, `priority:*`); revisar cumplimiento arquitectónico; coordinar handoffs; promover `develop → main` vía PR. | No modifica código de producción directamente (`src/**`, `tests/**`), salvo documentación de gobierno o plantillas `.github/`. |
| **Agente Desarrollador** | Tomar Issues asignados (`role:dev`); crear rama desde `develop` (`feature/<id>-<slug>`, `fix/<id>-<slug>`, `refactor/<id>-<slug>`); implementar el cambio mínimo necesario; ejecutar `cargo check` / tests unitarios locales; actualizar `docs/development/architecture.md` si cambia diseño; abrir PR hacia `develop`. | No hace push directo a `main` ni a `develop`; no se auto-aprueba; no marca Issues como cerrados sin validación del Tester. |
| **Agente Tester** | Tomar PRs listos (`status:ready-for-test`) o Issues (`role:test`); ejecutar suite unitaria/integración, checks de seguridad y benchmarks; documentar evidencia exacta (comandos + salida); reportar regresiones o abrir Issues de bug; aprobar o pedir cambios en el PR; actualizar `docs/development/testing.md`. | No modifica lógica de negocio en `src/**` (solo tests si el Issue lo solicita explícitamente); no mergea PRs sin aprobación del Orquestador si hay cambios de arquitectura. |

---

## 2. Flujo de Ramas y Restricciones

```mermaid
flowchart LR
    M["main (estable / release)"]
    D["develop (integración)"]
    F["feature/* | fix/* | refactor/*"]

    D -->|"PR + QA OK + Orquestador"| M
    D --> F
    F -->|"PR + Test OK + Review"| D
```

- **`main`**: solo recibe merges desde `develop` (releases estables). Protegida: sin pushes directos, sin force-push, requiere PR + checks en verde.
- **`develop`**: rama de integración diaria. Protegida: sin pushes directos, sin force-push, requiere PR + aprobación/evidencia de QA (`Agente Tester`) + checks en verde.
- **Ramas de trabajo**: siempre creadas desde `develop`, con alcance acotado a un solo Issue (`Closes #<N>`).

---

## 3. Protocolo de Handoff entre Agentes

1. **Orquestador → Desarrollador**: Issue con plantilla `.github/ISSUE_TEMPLATE/02-dev-task.md`, criterios de aceptación verificables, archivos afectados y label `status:ready-for-dev`.
2. **Desarrollador → Tester**: PR abierto contra `develop` usando `.github/PULL_REQUEST_TEMPLATE.md`, enlace al Issue (`Closes #<N>`), resumen de cambios, comandos ejecutados y label `status:ready-for-test`.
3. **Tester → Orquestador**: comentario con evidencia de pruebas en el PR (`status:verified` si pasa todo, o `status:changes-requested` + Issue/lista de fallos).
4. **Cierre**: merge por squash o merge commit hacia `develop`, borrado de rama de trabajo y cierre del Issue.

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

## 5. Reglas de Seguridad y Contexto para Todos los Agentes

- **Nunca** commitear `certs/*.key`, `certs/*.crt`, `certs/*.pem`, `bdd/user_db.txt`, `.cargo/config.toml`, `logs/` ni `target/`.
- Leer primero `docs/development/architecture.md` y `docs/development/testing.md` antes de proponer cambios.
- Mantener cambios mínimos y enfocados al Issue; no mezclar refactors no pedidos.

---

## 6. A desarrollar

Se deja pendiente de configuración una vez conectado el plugin/MCP de GitHub y definido el repositorio remoto:

- [ ] Configuración concreta de permisos/tokens y cuentas de bot separadas por rol (si se automatiza con GitHub Apps).
- [ ] Triggers/webhooks automáticos entre Orquestador, Desarrollador y Tester.
- [ ] Integración de `CODEOWNERS` una vez definidos los usuarios/teams reales de GitHub.
- [ ] Métricas de desempeño/SLA de revisión entre agentes.
