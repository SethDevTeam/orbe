# Orbe — Plan (v4 · 2026-12)

> Contrato: `SPEC.md` · Convenciones: `CONVENTIONS.md` · Negocio: `BUSINESS.md` ·
> Competencia: `COMPETITION.md` · Marketing: `MARKETING.md` ·
> Licencia: `docs/legal/COMMERCIAL.md` · Diseño: `DESIGN.md`
> **Nada de este plan se implementa hasta que el usuario lo revise.**

## 0. Qué es Orbe

**Orbe es el mission control del negocio** 🔮 — una bola de cristal que responde de un vistazo:

1. ¿Qué necesita mi atención ahora?
2. ¿Qué decisión está pendiente y con qué evidencia?
3. ¿Qué está pasando en todo lo demás?

Y además **opera**: el asistente recibe tu petición (escrita, por voz o por API), decide, delega,
encola y ejecuta tareas sobre los módulos, con feedback real y resultados atómicos.

## 1. Plataforma de módulos

Orbe es una plataforma; los **módulos** son lo que el usuario "usa".

| Módulo | Estado |
|---|---|
| **Inventario** | **MVP — único módulo ahora** |
| Facturación | futuro |
| Transportes (parqueaderos, rutas) | futuro |
| … | futuro |

Reglas del contrato de módulo (lo que todo módulo debe exponer para que el asistente lo opere):

- **Datos y operaciones** con contratos tipados (entidades, comandos, consultas).
- **Comandos idempotentes** y con `dry-run` — el asistente nunca ejecuta a ciegas.
- **Eventos** de lo que pasó (para el audit trail y para la memoria del asistente).
- **Superficies**: cada módulo es editable por **UI, API, CLI y TUI** — la misma operación, cuatro puertas.
- **Aislamiento**: el asistente sólo toca un módulo a través de su contrato, nunca de su base de datos.

## 2. El asistente 🔮 y su harness

Un **harness de IA sutil, definido, eficiente y elegante**: no un chatbot genérico, sino un
orquestador pequeño con reglas explícitas.

**Entrada** → texto, voz, API.

**Cerebro (modelo de decisión)** → un modelo de decisión pequeño, no generativo:
[Liquid AI d1](https://docs.liquid.ai/lfm/models/decision-models) — `d1-omni-600M` (texto + imagen + audio)
o `d1-3B` (texto + imagen), pesos abiertos, o **entrenar el nuestro** (son pequeños). Se le da el
estado (texto/JSON/imagen) + un conjunto de **preguntas tipadas**, y devuelve **probabilidades
calibradas** por respuesta → enrutar, clasificar, extraer, pedir confirmación o rechazar.
Alternativa de arranque: reglas + un clasificador mínimo, con el modelo como reemplazo posterior.

**Ejecución** → modelos pequeños y eficientes por tipo de tarea, nunca uno grande para todo.

**Cola de tareas** → cada tarea del asistente es un **issue de `br`**: idempotente, auditable,
con dependencias y estado. El asistente no "hace cosas": **encola tareas** y las ejecuta bajo el
harness.

**Estados deterministas** (inspirado en gentle-ai / gentle-shell): cada tarea está en exactamente
uno de cuatro estados — **Trabajando · Verificando · Listo · Necesita tu decisión**. El estado
no lo adivina un modelo: lo calcula el harness.

**Seguridad y atomicidad**
- Cada cambio se congela como *candidato* antes de ejecutarse (receipt), y se ejecuta **atómico**
  (todo o nada) con **rollback** verificable.
- `dry-run` obligatorio para tareas que tocan datos; aprobación humana para lo que muta.
- Verificación independiente y proporcional al riesgo (datos, dinero, contratos compartidos).
- Un solo escritor por recurso (leases) → **sin colisiones** entre tareas concurrentes.

**Feedback real** (no decorativo): progreso visible en el orbe, sonido suave, vibración en móvil,
y un registro auditable de cada paso.

**SLO de tiempo**
| Tipo de tarea | Objetivo |
|---|---|
| Trámite simple (actualizar un dato) | **< 5 s** |
| Tarea planeada (cotización, encargo) | 1 min – 1 h |
| **Tope duro** para la tarea más dura | **≤ 30 min** (si no cabe, se parte y se avisa) |

**Detección de error humano** — parte esencial del MVP: inventario sucio y conflictivo
(duplicados, typos, unidades mezcladas, SKU repetidos, mayúsculas/espacios) debe detectarse con
sutileza, proposing una corrección y **pidiendo confirmación**, nunca corrigiendo en silencio.

**Benchmarks obligatorios** — corpus de datos reales y sucios con casos etiquetados
(duplicado exacto, duplicado difuso, typo, unidad equivocada, precio desorbitado, stock negativo
legacy). Métricas: precisión/recall de detección, falsos positivos, y tiempo por tarea.

## 3. MVP — alcance

| Dentro | Fuera (por ahora) |
|---|---|
| Módulo de inventario completo (productos, categorías, proveedores, movimientos, alertas) | Facturación, transportes y demás módulos |
| Asistente con harness: decisión → tarea → ejecución atómica → feedback | Voz y API como canales de entrada (se diseña el contrato, se implementa texto primero) |
| Detección de duplicados/typos/datos sucios + confirmación | Corrección automática sin confirmación |
| Estados de tarea + cola + audit trail | Multi-usuario / roles |
| UI, API, CLI (y TUI mínimo) sobre el mismo contrato | App móvil nativa (la PWA basta) |
| Auth + aislamiento por tenant | Facturación, pagos, DIAN |
| Benchmarks con datos sucios | Entrenar nuestro propio modelo (se evalúa d1 primero) |

> **Riesgo declarado:** esto duplica el alcance del MVP. Si hay que recortar, el orden de recorte es:
> (1) voz/API → (2) TUI → (3) modelo de decisión (reglas primero) → **nunca** atomicidad, feedback ni detección de datos sucios.

## 4. Estado hoy (verificado)

Web SSR + hidratación funcionando · 7 rutas REST + 7 server fns · 18 checks de smoke · 21 tests ·
V1/V7 verificados · gate local `just ci` verde · 3 remotes con `main` + `develop` · AGPL-3.0-only ·
APK android compila · landing y asistente **no existen todavía**.

Pendiente en el árbol: trabajo sin commitear (bootstrap de `index.html`, anchors) y verificar
`/inventory` en navegador real.

## 5. Decisiones

| # | Decisión | Estado |
|---|---|---|
| **D1** | Repo canónico `SethDevTeam/orbe` (público) + Codeberg mirror + upd.dev privado; archivar los 6 `Orbe-*` | ✅ **hecho** — transferido a la org, renombrado `orbe`; los 6 `Orbe-*` archivados con README apuntando al monorepo |
| **D2** | Tracker | 🟡 **ambos por ahora**: `br` para la cola del asistente y markplane para la vista de PO/diseño. Se decide cuando aparezca el primer obstáculo real |
| **D6** | Revisión de diseño | 🟡 **capturas detalladas y guiadas por chat** (David está ocupado); Figma disponible si hace falta |
| D7 | Modelo de decisión | 🟡 **d1 de Liquid AI** primero (600M omni / 3B), modelo propio después si hace falta |
| D8 | CI | ✅ gate local + GitHub Actions |

## 6. Fases

### P0 — Consolidar (≈1 semana)
- [x] SPEC §G reescrito: plataforma de módulos + asistente orquestador + mission control (C18–C25, V11–V16, T38–T48).
- [x] D1: transferir/renombrar a `SethDevTeam/orbe`, archivar `Orbe-*`.
- [x] Commitear el trabajo en vuelo; verificar `/inventory` en navegador real (Playwright: lista, alta `UI-001` persistida en API).
- [x] `CHANGELOG.md` Unreleased actualizado (`just changelog`).
- [ ] `BUSINESS.md`: números con el PO (precios, costos, metas) — bloqueado esperando a Andrés.
- [x] Contrato de módulo documentado (`docs/modules.md`): qué expone un módulo y cómo lo opera el asistente.

### P1 — MVP: inventario + asistente (el producto)
- [ ] Módulo de inventario completo y limpio (el contrato de módulo es la base).
- [ ] Harness del asistente: estados, cola de tareas (br), dry-run, receipts, atomicidad, rollback.
- [ ] Decisión: reglas → **d1** detrás de una interfaz propia (intercambiable).
- [ ] Ejecución con modelos pequeños + verificación proporcional + anti-colisión (leases).
- [ ] Feedback: orbe (visual), sonido, háptico; progreso real.
- [ ] Detección de datos sucios + confirmación; **benchmarks con corpus sucio**.
- [ ] Home de atención + paquetes de decisión + memoria de decisiones.
- [ ] Auth + aislamiento por tenant.
- [ ] UI + API + CLI sobre el mismo contrato; TUI mínimo.

### P2 — TUI y ergonomía de agentes
- [ ] `orbe tui` (ratatui, estilo yazi): arranque instantáneo, teclado primero, filtro difuso,
      vista previa, acciones en lote, paleta de comandos.
- [ ] `--json` estable + `orbe schema --json` para agentes; idempotencia y `--yes`.
- [ ] Split de crates (`core/flow/surreal/server/cli/tui`) → V1/V7 por compilador.

### P3 — Landing + órbita pública
- [ ] `site/` → Cloudflare Pages, sin framework, con el **orbe como hero** (§7).
- [ ] Demo interactivo de "necesita tu atención" reutilizable en el deck semanal.

### P4 — Negocio alojado
- [ ] Hosting por tenant, backups, migraciones, restore probado.
- [ ] Pagos (Wompi/PSE/Stripe), ToS + privacidad + **Habeas Data (Ley 1581)**.
- [ ] Observabilidad, SLA, soporte por chat/WhatsApp.
- [ ] Enlace "código fuente" en la UI alojada (AGPL §13) — bloqueante de lanzamiento.

## 7. Landing — el orbe como hero

El orbe **guía la página**: se mueve, se expande, ilumina, se pliega y cambia de forma física
mientras el visitante hace scroll. Es la primera cosa que se ve y la que explica el producto.

| Aspecto | Decisión |
|---|---|
| Hosting | Cloudflare Pages (gratis), deploy en cada push a `main` |
| Fuente | `site/` en el monorepo — HTML + CSS + JS mínimo, sin framework ni build step, sin trackers |
| Hero | El orbe: movimiento, expansión, iluminación, transformaciones físicas (ver `DESIGN.md` §Orbe) |
| Contenido | 1) orbe + una frase · 2) demo interactivo de "necesita tu atención" · 3) las tres preguntas · 4) módulos (inventario hoy, lo demás en camino) · 5) precio/CTA · 6) EN/ES |
| Reutilización | el mismo demo sirve para el deck semanal del PO y para el pitch |

## 8. Principios

1. **MVP primero**, pero *completo*: atomicidad, feedback y detección de datos sucios no se recortan.
2. **Una fuente de verdad** por artefacto: un tracker por función, un changelog, un repo canónico.
3. **Carga cognitiva como presupuesto**: si una herramienta pide cuenta, canal y panel, sobra.
4. **Los agentes son usuarios de primera**: todo lo que hace la UI lo hace el CLI, con `--json`.
5. **Determinista donde importa**: el estado de una tarea lo calcula el harness, no un modelo.
6. **Nada de números inventados**: `[PENDIENTE]` hasta medir.

## 9. Riesgos

| Riesgo | Mitigación |
|---|---|
| Alcance del MVP duplicado | Orden de recorte explícito (§3) |
| Modelo de decisión inmaduro o no disponible en el dispositivo | Interfaz propia + reglas como piso; d1 como reemplazo |
| Tope de 30 min imposible para tareas compuestas | Partir la tarea, avisar y pedir confirmación; medir con benchmarks |
| Colisiones entre tareas concurrentes | Leases por recurso + un escritor por superficie + verificación independiente |
| Falsos positivos en detección de datos sucios | Confirmación siempre; medir precisión/recall en el corpus |
| Un solo dev | CLI + docs + deck semanal + cola de tareas auditable |
| Dependencias beta (SurrealDB) | Pin + monitoreo + puerto como salida |

## 10. Próxima acción

1. Revisar este plan (nada se implementa antes).
2. Con el visto bueno: arrancar P0 (SPEC §G, D1, commit del trabajo en vuelo, contrato de módulo).
3. En paralelo, bocetar con David el orbe y la home de atención — él define el look, nosotros el comportamiento.
