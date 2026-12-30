# Orbe — Plan (v5 · 2026-12-29 · rev. 2)

> Contrato: `SPEC.md` · Diseño: `DESIGN.md` · UX: `docs/UX.md` (nuevo, P0.5) · Arquitectura: `ARCHITECTURE.md` ·
> Convenciones: `CONVENTIONS.md` · Negocio: `BUSINESS.md` ·
> Competencia: `COMPETITION.md` · Marketing: `MARKETING.md` ·
> Licencia: `docs/legal/COMMERCIAL.md` — rutas actuales; P0.5 las mueve a `docs/` (§11).
> **Nada de este plan se implementa hasta que el usuario lo revise.**

## 0. Qué es Orbe

**Orbe es el mission control del negocio** 🔮 — una bola de cristal que responde de un vistazo:

1. ¿Qué necesita mi atención ahora?
2. ¿Qué decisión está pendiente y con qué evidencia?
3. ¿Qué está pasando en todo lo demás?

Y además **opera**: el asistente recibe tu petición (escrita, por voz o por API), decide, delega,
encola y ejecuta tareas sobre los módulos, con feedback real y resultados atómicos.
(Detalle normativo: `SPEC.md` §G.)

## 1. Plataforma de módulos

Orbe es una plataforma; los **módulos** son lo que el usuario "usa".

| Módulo | Estado |
|---|---|
| **Inventario** | **MVP — único módulo ahora** |
| Facturación | futuro |
| Transportes (parqueaderos, rutas) | futuro |
| … | futuro |

Contrato completo en `docs/modules.md`: datos y operaciones tipadas, comandos idempotentes con
`dry-run`, eventos, superficies UI/API/CLI/TUI/**MCP** (tools con schema) sobre el mismo contrato,
aislamiento del asistente.

## 2. El asistente 🔮 y su harness

Un **harness de IA sutil, definido, eficiente y elegante**: no un chatbot genérico, sino un
orquestador pequeño con reglas explícitas. (Norma: `SPEC.md` §G; mecanismo: `docs/ARCHITECTURE.md`.)

**Entrada** → texto, voz, API.

**Cerebro (modelo de decisión)** → modelo de decisión pequeño, no generativo, **enchufable** (D15):
[Liquid AI d1](https://docs.liquid.ai/lfm/models/decision-models) — `d1.3-ultra` hosted (texto + imagen + audio)
u open weights `d1-2B`/`d1-omni-2B`; **Perplexity Decider Flash v1.3** (Apache-2.0, 4B, texto + imagen +
`locate`, local/API); custom API o modelo local (Ollama) opcional; o **entrenar el nuestro** (son pequeños).
Se le da el estado (texto/JSON/imagen/pantalla) + un conjunto de **preguntas tipadas**, y devuelve
**probabilidades calibradas** por respuesta → enrutar, clasificar, extraer, pedir confirmación o rechazar.
Alternativa de arranque: reglas + un clasificador mínimo, con el modelo como reemplazo posterior.

**Contexto** → el orbe lee el contexto nativo de la app (estado, ruta, selección, eventos, DOM/a11y)
de forma instantánea y privada; la captura visual es bajo demanda (D14). Su respuesta es **TLDR
primero** (1 línea + acción) con detalle expandible por niveles (texto/evidencia/visual) y
confirmación + undo antes de mutar (D18).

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
y un registro auditable de cada paso. Canales y reglas: `docs/DESIGN.md` §8; comportamiento: `docs/UX.md`.

**SLO de tiempo**
| Tipo de tarea | Objetivo |
|---|---|
| Trámite simple (actualizar un dato) | **< 5 s** |
| Tarea planeada (cotización, encargo) | 1 min – 1 h |
| **Tope duro** para la tarea más dura | **≤ 30 min** (si no cabe, se parte y se avisa) |

**Detección de error humano** — parte esencial del MVP: inventario sucio y conflictivo
(duplicados, typos, unidades mezcladas, SKU repetidos, mayúsculas/espacios) se detecta con
sutileza, propone una corrección y **pide confirmación**, nunca corrige en silencio.

**Benchmarks obligatorios** — corpus de datos reales y sucios con casos etiquetados
(duplicado exacto, duplicado difuso, typo, unidad equivocada, precio desorbitado, stock negativo
legacy). Métricas: precisión/recall de detección, falsos positivos, y tiempo por tarea.

## 3. MVP — alcance

| Dentro | Fuera (por ahora) |
|---|---|
| Módulo de inventario completo (productos, categorías, proveedores, movimientos, alertas) | Facturación, transportes y demás módulos |
| Asistente con harness: contexto de app → decisión tipada → tarea → ejecución atómica → feedback | Voz y API como canales de entrada (se diseña el contrato, se implementa texto primero) |
| Orbe expresivo (estilo visi/Clatri) + respuesta TLDR con niveles (texto/visual) y resaltado in-app | Captura/pilotaje del SO de escritorio (DeskDive/Skydive) — conector opcional P2 |
| Detección de duplicados/typos/datos sucios + confirmación; ontología con procedencia | Extracción LLM-only sin verificación ni confirmación |
| Estados de tarea + cola + audit trail | Multi-usuario / roles |
| UI, API, CLI (y TUI mínimo) sobre el mismo contrato | App móvil nativa (la PWA basta) |
| Auth + aislamiento por tenant | Facturación, pagos, DIAN |
| Benchmarks con datos sucios + eval de decisores (reglas / d1.3-ultra / Decider Flash v1.3 / local) | Entrenar nuestro propio modelo (se evalúa d1 primero) |

> **Riesgo declarado:** esto duplica el alcance del MVP. Si hay que recortar, el orden de recorte es:
> (1) voz/API → (2) TUI → (3) modelo de decisión (reglas primero) → **nunca** contexto de app, atomicidad, feedback, confirmación ni detección de datos sucios.

## 4. Estado hoy (verificado · 2026-12-29)

- **P0 cerrado** (commit `d36ddd8b`, pusheado a upd/codeberg/github en `develop`), salvo los
  números de `BUSINESS.md` que esperan al PO.
- `/inventory` verificado en navegador real (Playwright): lista, alta `UI-001` persistida en API;
  SSR + hidratación funcionando.
- 7 rutas REST + 7 server fns · 18 checks de smoke · **21 tests** · V1/V7 verificados ·
  `just ci` verde · 3 remotes con `main` + `develop` · AGPL-3.0-only · APK Android compila.
- **No existen todavía**: asistente, home de atención, paquetes de decisión, detección de datos
  sucios, auth/tenant, CLI/TUI, `site/`.
- **Herramientas verificadas**: `vhs 2.0.1` (`vhs-bin`, con `ffmpeg`) renderizó un `.tape` → GIF;
  `jj 0.48.0`; `jjq` aún no instalado; `git-mq` descartado para flujo `jj` (§12).

## 5. Decisiones

| # | Decisión | Estado |
|---|---|---|
| **D1** | Repo canónico `SethDevTeam/orbe` (público) + Codeberg mirror + upd.dev privado; archivar los 6 `Orbe-*` | ✅ **hecho** |
| **D2** | Tracker | 🟡 **ambos por ahora**: `br` para la cola del asistente y markplane para la vista de PO/diseño. Se decide cuando aparezca el primer obstáculo real |
| **D6** | Revisión de diseño | 🟡 **capturas detalladas y guiadas por chat** (David está ocupado); Figma disponible si hace falta |
| **D7** | Modelo de decisión | 🟡 vía interfaz propia: **Liquid d1.3-ultra** (API hosted multimodal) o **Perplexity Decider Flash v1.3** (Apache-2.0, 4B local/OpenRouter/API), custom API o local (Ollama / d1-2B); reglas como piso (D15) |
| **D8** | CI | ✅ gate local `just ci` (sin runners hospedados, C6/C13). **No** se usa GitHub Actions |
| **D9** | Docs + UX | 🟡 **una fuente por tema** (§11); raíz solo estándar OSS, el resto en `docs/`; **`UX.md` nuevo** (flujos/estados/interacción); `DESIGN.md` dueño de lo visual y sincronizado con `main.css` (el CSS es canónico) |
| **D10** | README presentable | 🟡 proceso evidence-based (`github-readme-generator`), pasada `humanizer`, patrones de `awesome-readme`; capturas web con Playwright + GIF de terminal con VHS; cero claims sin fuente |
| **D11** | Merge queue | 🟡 spike de **`jjq`** (jj-native) con `trunk=develop`, `check="just ci"` **verificado** (v0.2.0 + jj 0.48, merge + Success en scratch; requiere `patchelf` del binario por el interpreter Nix); recetas `just queue` y fallback `just land` (fetch → rebase → ci → push). Descartados `git-mq` (git-only) y `jj-stack`/GitHub queue mientras GitHub no sea el forge principal |
| **D12** | Rust vs Blood | 🟡 **Rust en producción**. Experimento post-MVP timeboxed (P5) para benchmark honesto; Blood es pre-alpha sin compat backward ni driver SurrealDB (§12) |
| **D13** | UI/UX QA con agentes | 🟡 **`impeccable`** (Apache-2.0, Rust, 63 reglas deterministas, CLI/SARIF/URL) + **`unslop-anything`** (MIT, skill OpenCode, review/treat) como herramientas de desarrollo; `unslop` (CC-BY-4.0) solo referencia. No entran al runtime; Node/npx opcional |
| **D14** | Contexto del orbe ("ojos" tipo Skydive) | 🟡 **app-native primero**: snapshot estructurado del estado + DOM/a11y + eventos, instantáneo y privado; captura/visión solo bajo demanda; sin captura del SO en MVP. Conector de escritorio opcional tipo **DeskDive** en P2 (Confirm local, pausa por input, HUD fuera de captura) |
| **D15** | Decisor enchufable | 🟡 port `DecisionModel` propio con preguntas tipadas (noul/choice/score/text/date/span/box) y probabilidades calibradas; adaptadores: reglas (piso), **Liquid d1.3-ultra** (hosted, texto+imagen+audio, boxes/spans), **Perplexity Decider Flash v1.3** (Apache-2.0 4B, texto+imagen+locate, local/OpenRouter/API), custom API y Ollama opcional; benchmark con corpus sucio |
| **D16** | Ontología de inventario | 🟡 schema canónico + **procedencia** por hecho (documento/línea/celda); dedupe/unidades/alias sobre ese schema; evaluar **`ontology-anything`** (Apache-2.0, Rust, CLI/HTTP/gRPC) como conector de importación (PDF/Excel/facturas), lectores deterministas primero, confirmación siempre |
| **D17** | Orbe expresivo | 🟡 **`visi`** (MIT, React/WebGL) solo como inspiración: 11 feelings, 5 activities, gaze al control sugerido, `hold/over/settleMotion`; se implementa nativo en Dioxus (SVG/canvas/CSS), sin React. Personaje/confianza estilo Clatri |
| **D18** | Respuesta y confianza | 🟡 **TLDR primero** (resultado en 1 línea + acción), detalle expandible por niveles (pasos/evidencia/visual); confirmación antes de escribir, undo, audit; costo/latencia visibles; sin créditos/costos sorpresa (lección reviews Clatri) |
| **D19** | Patrones SaaS | 🟡 **Clatri** (capas de seguridad, entidades/tenant, MCP+API con scopes) como referencia P4; **LoopForge** (MIT, Go/Docker) solo como referencia/evaluación para workflows con roles/gates/sandboxes en P4, no runtime del asistente de negocio |

> D3–D5 retiradas (absorbidas por `SPEC.md`/`DESIGN.md`). Los ADR viven en `docs/decisions/`.

## 6. Fases

### P0 — Consolidar (✅ cerrado salvo PO)
- [x] SPEC §G reescrito: plataforma de módulos + asistente orquestador + mission control (C18–C25, V11–V16, T38–T48).
- [x] D1: transferir/renombrar a `SethDevTeam/orbe`, archivar `Orbe-*`.
- [x] Commitear el trabajo en vuelo; verificar `/inventory` en navegador real (Playwright: lista, alta `UI-001` persistida en API).
- [x] `CHANGELOG.md` Unreleased actualizado.
- [x] Contrato de módulo documentado (`docs/modules.md`).
- [ ] `BUSINESS.md`: números con el PO (precios, costos, metas) — bloqueado esperando a Andrés.

### P0.5 — Docs consistentes, UX y README presentable (antes de P1)
- [x] **Mapa de docs aprobado** (§11): movidos a `docs/` `ARCHITECTURE`, `DESIGN`, `CONVENTIONS`,
  `GUIDE`, `WEB`, `ANDROID` y `business/{BUSINESS,COMPETITION,MARKETING}`; la raíz conserva solo
  estándar OSS (`README`, `SPEC`, `SECURITY`, `CHANGELOG`, `LICENSE`, `NOTICE`, `AGENTS`); enlaces
  actualizados (SPEC, docs, `main.css`, decks, `AGENTS.md`).
- [x] **Corregir drift verificado**:
  - `SPEC.md`: C1 SurrealDB **4.x**; §I `POST /products → 201`; entrada en change-log.
  - `docs/DESIGN.md`: tokens re-sincronizados con `main.css` (**CSS canónico**: bg `#0A0A0A`, purple `#6B21A8`); componentes *shipped* vs *planned* (`o-orb`, `o-attention`, `o-decision`, `o-badge`, `o-progress`, `o-toast`, `o-module` aún no existen); tokens *planned* separados (`--o-stardust`, `--o-glass`, `--o-purple-deep`).
  - `docs/GUIDE.md`: 21 tests (no 17); Route enum con `InventoryNew` + `#[layout(Shell)]`; code map real (`gate/runtime.rs`, `gate/surreal/*`, `core/{category,supplier}`).
  - `docs/CONVENTIONS.md`: ports reales `ProductRepo, MovementLog, Clock`; error mapping en `wire/inventory.rs` (no `wire/error.rs`); árbol real; ejemplo TOON con `stock`/`min_stock`/`category_slug`; tests de seed documentados.
  - `docs/ARCHITECTURE.md`: "crate split" cita P2 (no D8); sin implicar GitHub Actions.
  - `docs/decisions/SurrealDB.md`: nota *superseded* (4.x + `i64` cents); `LayerNaming.md`: mapa real + nota; historia intacta.
  - `opencode.jsonc`: codegraph path real `/home/jjpb/Q/1.Dev/1d.Orgs/1d12.Seth/Orbe`.
  - `AGENTS.md`: brief de repo (contrato, comandos, mapa de docs); sin duplicar codegraph global.
  - `README.md`: sin `site/`; sin "terminal" hasta P2; "Sin JS" corregido (WASM + `sw.js`); docs faltantes añadidos (`GUIDE`, `modules`, `WEB/ANDROID`, `decks`).
- [x] **Crear `docs/UX.md`** (semilla delgada, 14 secciones; se llena en P1): flujos, matriz de estados, IA, copy/idioma, a11y/teclado, PWA/offline, contrato TLDR, orbe expresivo/Guide mode, paquetes de decisión, estados de tarea, datos sucios + undo, onboarding/TUI, lecciones Clatri. `DESIGN.md` sigue dueño de tokens/material/motion/feedback.
- [x] **README presentable**: header + tagline + badges verificados (`rust-toolchain.toml`, `Cargo.toml`, `LICENSE`), captura real de `/inventory` (`docs/assets/inventory.png`, Playwright), quickstart con resultado esperado (`21 tests`, `18 checks`, `just ci` verde), mini-diagrama de arquitectura, índice de docs, licencia/seguridad; pasada humanizer + evidence policy (sin comandos/claims sin fuente). GIF de terminal queda para P2 (`vhs`).
- [x] **UI/UX QA pass** (2026-12-29): `impeccable 4.13.22` y `unslop-anything 4.1.0` (npx, dev-only, fuera del runtime). Corregidos: gradient text en `o-topbar__title` → color sólido; botón primario con gradiente → `--o-purple-light` sólido; `o-error` con borde lateral → borde completo; reglas `:hover` envueltas en `@media (hover: hover)`. Permanente aceptado: acento violeta = marca (DESIGN). Sin duplicar `PRODUCT.md` (mapeado a SPEC/UX/DESIGN).
- [x] **Spike merge queue** (2026-12-29): `jjq v0.2.0` + `jj 0.48.0` en repo scratch (trunk `develop`, `check_command`): `jjq doctor` OK, `jjq push` + `jjq run` → merge + `Status: Success`. **Hallazgo:** el binario release x86_64-linux trae interpreter Nix inexistente → `patchelf --set-interpreter /lib64/ld-linux-x86-64.so.2` (o compilar); `jjq init` exige `--trunk`/`--check` no interactivo. Recetas: `just queue` (jjq) y `just land` (fallback nativo fetch → rebase → ci → push). Documentado en `CONVENTIONS.md` §8 y §12.
- [x] **Regla de higiene**: `CONVENTIONS.md` §8 + `AGENTS.md` + `CHANGELOG.md` Unreleased.
- [x] **Tipografía de uso largo** (pedido del usuario, 2026-12-29): **Atkinson Hyperlegible** (OFL, Braille Institute) self-hosted en `public/fonts/` (400/700, latin + latin-ext); token `--o-font-body` para body/inputs; `--o-font-display` (DM Sans) queda para headings/botones; `DESIGN.md` §5/§12 actualizado.
- [x] **Stepper de cantidad + scroll claro** (pedido del usuario, 2026-12-30): campo partido en mitades (izquierda resta, derecha suma), rango `1..=999_999` sin `0` ni negativos crudos, cruce de cero cambia `In`↔`Out` (Adjust no) con shake del control de tipo, **hold > 500 ms** abre teclado numérico propio (`0-9`, `000`, `⌫`), UI de kind radios; lista con pista de scroll + scrollbar visible; lógica pura en `ui/qty.rs` (12 tests) + `gloo-timers` wasm-only; `docs/UX.md` §4/§6, screenshot `docs/assets/inventory.png`, keypad `docs/assets/inventory-keypad.png`.
- [x] `just ci` verde (fmt · clippy · layer · 21 tests · build · parity; typos skipped: tool missing), `just smoke` 18/18, wasm release 420 KB gz (budget 500 KB), verificación visual Playwright (lista sembrada, alta `QA-001` persistida en UI, `/inventory/new`, 0 errores de consola).

**Descubrimientos P0.5 (2026-12-29)** — revisión del plan al cerrar la fase:
- `dx bundle` reutilizando `target/dx/orbe-api/release/web` con assets de un bundle dev previo → crash de hidratación wasm (`reading 'listening'`); `just pwa` ahora limpia `target/dx/orbe-api/release/web` + `crates/orbe-api/dist` antes de bundlar. Primera pista falsa: `cargo run` sirve el bundle dev con overlay de hot-reload (`/_dioxus` WS 404) — usar `dx serve` o el bundle release para capturas.
- Service worker cache-first con `CACHE` fijo servía `main.css` viejo tras un deploy → `sw.js` pasa a **network-first** (caché como fallback offline) + pre-caché de fuentes + `CACHE=orbe-shell-v2`; documentado en `WEB.md`.
- Filas de producto se pegaban visualmente (`A001Coca-Cola…`): `.o-card--row .o-card__body` ahora es flex con gap; `placeholder` del input sin contraste AA → `var(--o-muted)`.
- `jjq` v0.2.0 release trae interpreter Nix ausente; verificado con `patchelf` (ver §12).
- `typos` no instalado en esta máquina (el check se saltea en `just ci`); sigue pendiente instalarlo.
- Números verificados hoy: 21 tests, 18 checks de smoke, wasm 420 KB gz / 500 KB.

### P1 — MVP: inventario + asistente (el producto)
- [ ] Módulo de inventario completo y limpio (el contrato de módulo es la base; cada superficie sigue `UX.md`).
- [x] Harness del asistente: estados, cola de tareas (br), dry-run, receipts, atomicidad, rollback.
- [x] **Contexto de app (D14)**: snapshot instantáneo del estado (ruta, entidades visibles, selección, formulario, eventos/tareas recientes) + DOM/a11y; captura visual solo bajo demanda; presupuesto de contexto, caché/eventos y consentimiento; **sin captura del SO en MVP**.
- [x] **Decisor enchufable (D15)**: port `DecisionModel` con preguntas tipadas (noul/choice/score/text/date/span/box) y probabilidades calibradas; adaptadores reglas (piso), **d1.3-ultra**, **Decider Flash v1.3**, custom API y Ollama opcional; umbrales, fallback y **benchmark en corpus sucio**. (port + reglas + adaptador HTTP + umbrales/fallback; benchmark de exactitud de reglas sobre `dirty-benchmark.toon`; **d1.3-ultra verificado en vivo** con contexto capturado: `propose_restock` auto 0.854 / `needs_attention` auto 0.893)
- [x] **Orbe expresivo (D17)**: feelings/activities/gaze nativos en Dioxus (SVG/canvas/CSS), resting mood, hold/over/settleMotion; mira/ressalta el control sugerido (Guide mode) sin bloquear. (vocabulario + mapa determinista `OrbState` + componente CSS/aria-live; Guide mode `suggested_control` en `OrbState`)
- [x] **Respuesta TLDR + confianza (D18)**: resultado en 1 línea + acción; detalle expandible (pasos/evidencia/visual); confirmación antes de escribir, undo/audit, costo/latencia visibles por tarea. (TLDR de receipt/task + `TldrView`; confirmación vía dry-run/recibo; undo inline en UI; latencia/costo en el recibo)
- [ ] Ejecución con modelos pequeños + verificación proporcional + anti-colisión (leases).
- [x] Feedback: orbe (visual), sonido, háptico; progreso real. (sonido+háptico opt-in default off, `aria-live` siempre, anillo de progreso)
- [x] **Ontología + datos sucios (D16)**: schema canónico (producto/SKU/unidad/proveedor/categoría/alias) con procedencia; detección de duplicados/typos/unidades/precios; evaluar `ontology-anything` como conector de importación con lectores deterministas y confirmación; **benchmarks con corpus sucio**. (detectores + propuestas con procedencia + corpus `dirty-benchmark.toon` + benchmark de reglas; conector `ontology-anything` y alias formales quedan para P2)
- [ ] **Paridad y rendimiento**: mismas operaciones en UI/API/CLI; probar PWA en Android real con presupuesto de rendimiento.
- [x] Home de atención + paquetes de decisión + memoria de decisiones. (attention determinista + paquetes con opciones/evidencia/riesgo + resolución con memoria; Home UI + REST + server fns)
- [ ] Auth + aislamiento por tenant. (P1: auth de prueba con contraseña compartida `ORBE_PASSWORD` default 123, cookie/header, `/login`; **sin tenants ni usuarios reales**)
- [x] UI + API + CLI sobre el mismo contrato; TUI mínimo. (`orbe` binario: products/alerts/adjust/undo/tasks/dirty/context/ask con `--json`; `orbe tui` ratatui — ver P2)
- [ ] Usar la cola de merge validada (jjq o `just land`) cuando haya 2+ revisiones concurrentes.

### P2 — TUI, conectores y ergonomía de agentes
- [x] `orbe tui` (ratatui, estilo yazi): arranque instantáneo, teclado primero, filtro difuso,
      vista previa, acciones en lote, paleta de comandos. (`crates/orbe-api/src/bin/tui/`:
      lista + preview, `/` filtro difuso, `space` lote, `a` ajuste en lote dry-run → confirm,
      `:` paleta, panel de salida REST; mismo contrato `/api/v1/*`, `ORBE_URL`/`ORBE_PASSWORD`)
- [ ] `--json` estable + `orbe schema --json` para agentes; idempotencia y `--yes`.
  ✅ `orbe schema --json` (entities · commands+rest · tools); ⏳ `--yes`.
- [ ] Superficie **MCP** (tools + schema) sobre el mismo contrato, tokens con scopes por entidad/tenant (inspiración Clatri MCP/API).
  ✅ `orbe mcp` stdio (JSON-RPC 2.0: `initialize`/`ping`/`tools/list`/`tools/call`, 10 tools + `schema`, mismos leases/recibos/undo); ⏳ tokens con scopes por entidad/tenant (P4).
- [ ] **Conector de escritorio opcional** (estilo DeskDive MCP): ojos/manos para apps nativas con Confirm local, pausa por input, HUD fuera de captura y audit; apagado por defecto; nunca reemplaza el contexto nativo de la app.
- [ ] Importador con `ontology-anything` (si pasa el eval P1) para statements/catálogos → candidatos con procedencia y confirmación.
- [ ] Split de crates (`core/flow/surreal/server/cli/tui`) → V1/V7 por compilador; preparar la frontera de adaptadores para backend flexible/cloud (AWS y equivalentes) — ver P4.
- [ ] Demos de terminal con VHS (`.tape` versionados en `docs/assets/` + receta `just demo-gif`); README incrusta el GIF.

### P3 — Landing + órbita pública
- [ ] `site/` → Cloudflare Pages, sin framework, con el **orbe como hero** (§7).
  ✅ `site/` estático (HTML/CSS/JS mínimo, sin build, sin trackers) con orbe hero que sigue el scroll, las tres preguntas, módulos, CTA/piloto y ES/EN; `site/demo.js` reutilizable; `site/README.md` con deploy Pages; ⏳ publicar en Cloudflare Pages (requiere credenciales).
- [x] Demo interactivo de "necesita tu atención" reutilizable en el deck semanal. (`site/demo.js` expone `initAttentionDemo(root)` + evento `orbe:resolved`; 3 paquetes con evidencia/riesgo/recomendación y memoria incremental)
- [ ] Pasar landing por `impeccable`/`unslop-anything` antes de publicar; comunicar confianza estilo Clatri (confirmación, procedencia, privacidad).
- [ ] Evaluar `README.en.md` (ES principal; EN para audiencia OSS) con la misma evidence policy.

### P4 — Negocio alojado
- [ ] **Backend flexible y modular para cloud** (AWS y equivalentes): los puertos ya separan `core/flow` de la persistencia (`gate/ports`); el runtime debe poder cambiar de adaptador por entorno sin tocar `flow` ni el contrato de módulo — SurrealDB local/kv-mem en dev, y adaptadores cloud enchufables (p. ej. AWS RDS/Aurora, DynamoDB, S3 para imágenes, SQS/EventBridge para tareas/eventos, Secrets Manager) para despliegue gestionado; configuración explícita por variables/entorno, sin lock-in de un solo proveedor y misma superficie UI/API/CLI/TUI/MCP. En tests, usar simuladores AWS locales (LocalStack o Moto) para los adaptadores cloud, más los fakes existentes para lógica pura; documentar matriz adaptador/entorno y costos operativos en `docs/ARCHITECTURE.md`/`docs/PLAN.md`.
- [ ] Hosting por tenant, backups, migraciones, restore probado.
  ✅ **Backup/restore v1**: puerto `BackupStore` + adaptador Surreal (dump `.surql` validado en probe + limpieza atómica de tablas antes de importar), envelope portable `orbe-backup` v1 (format/version/backend/base64) en `flow::backup`, REST `GET /api/v1/admin/backup` y `POST /api/v1/admin/restore` (auth), CLI `orbe backup [--json]` / `orbe restore <file>`, tests unitarios + round-trip Surreal + smoke. ⏳ hosting por tenant y migraciones versionadas.
- [ ] Seguridad por capas inspirada en Clatri: auth + 2FA, JWT/RLS por tenant/entidad, separación backend/DB/storage, cifrado, app lock; tokens MCP/API con scopes y revocación.
- [ ] Precios y uso transparentes (lección reviews Clatri): sin créditos sorpresa, consumo/costo visible por tarea, avisos antes de agotar límites, soporte rápido.
- [ ] Pagos (Wompi/PSE/Stripe), ToS + privacidad + **Habeas Data (Ley 1581)**.
- [ ] Observabilidad, SLA, soporte por chat/WhatsApp.
- [ ] Enlace "código fuente" en la UI alojada (AGPL §13) — bloqueante de lanzamiento.
- [ ] Evaluar **LoopForge** (MIT, Go/Docker/MySQL) como motor self-hosted de workflows/gates/sandboxes para operaciones internas de Orbe Cloud; no es runtime del asistente de negocio. Patrones a reutilizar: roles, human gates, checkpoints/historial, LOOPs reutilizables, trazabilidad y reportes de costo.

### P5 — Experimento Blood (post-MVP, timeboxed)
> Se decide al cerrar P1. No reemplaza Rust en producción.
- [ ] **Precondición**: P1 cerrado + corpus sucio etiquetado + `just ci` estable.
- [ ] Rama/worktree aparte; port mínimo con el mismo contrato y tests: subconjunto de productos/stock + detector de datos sucios (CLI opcional) sobre `pkg/http` y `pkg/sql`/SQLite o SurrealDB por HTTP; **no hay driver SurrealDB oficial**.
- [ ] Benchmark reproducible (misma máquina y corpus): tiempo de `check` incremental, arranque, RSS, p50/p99 HTTP, throughput, tamaño binario/WASM, LOC, velocidad de iteración del agente.
- [ ] Informe honesto (ganancias y pérdidas); decidir archivar o seguir. Cualquier reemplazo futuro exige revisar seguridad (TLS/cripto sin auditar), estabilidad y ecosistema.

## 7. Landing — el orbe como hero

El orbe **guía la página**: se mueve, se expande, ilumina, se pliega y cambia de forma física
mientras el visitante hace scroll. Es la primera cosa que se ve y la que explica el producto.

| Aspecto | Decisión |
|---|---|
| Hosting | Cloudflare Pages (gratis), deploy en cada push a `main` |
| Fuente | `site/` en el monorepo — HTML + CSS + JS mínimo, sin framework ni build step, sin trackers |
| Hero | El orbe: movimiento, expansión, iluminación, transformaciones físicas (ver `docs/DESIGN.md` §13) |
| Contenido | 1) orbe + una frase · 2) demo interactivo de "necesita tu atención" · 3) las tres preguntas · 4) módulos (inventario hoy, lo demás en camino) · 5) precio/CTA · 6) EN/ES |
| Reutilización | el mismo demo sirve para el deck semanal del PO y para el pitch |

## 8. Principios

1. **MVP primero**, pero *completo*: atomicidad, feedback y detección de datos sucios no se recortan.
2. **Una fuente de verdad** por artefacto: un dueño por tema (§11), un changelog, un repo canónico.
3. **Carga cognitiva como presupuesto**: si una herramienta pide cuenta, canal y panel, sobra.
4. **Los agentes son usuarios de primera**: todo lo que hace la UI lo hace el CLI, con `--json`.
5. **Determinista donde importa**: el estado de una tarea lo calcula el harness, no un modelo.
6. **Nada de números inventados**: `[PENDIENTE]` hasta medir; mismo criterio para README/docs (evidence policy).

## 9. Riesgos

| Riesgo | Mitigación |
|---|---|
| Alcance del MVP duplicado | Orden de recorte explícito (§3) |
| Modelo de decisión inmaduro, caro o no disponible en el dispositivo | Interfaz propia + reglas como piso; Decider Flash v1.3 local Apache-2.0 / d1-2B; presupuestos y fallback |
| Decisor sobreconfiado o mal calibrado | Preguntas tipadas + umbrales + evals y benchmark; confirmación en mutaciones |
| Contexto excesivo / privacidad ("siempre mirando") | App-state primero; captura visual opt-in; redacción de campos sensibles; indicador visible; audit; conector SO apagado por defecto |
| Falsos positivos en detección de datos sucios / merges de ontología | Confirmación siempre; procedencia por hecho; medir precisión/recall en el corpus |
| Tope de 30 min imposible para tareas compuestas | Partir la tarea, avisar y pedir confirmación; medir con benchmarks |
| Colisiones entre tareas concurrentes | Leases por recurso + cola de merge (jjq/`just land`) + verificación independiente |
| Docs desactualizados / contradicciones | Un dueño por tema (§11); cambio de ruta/comando/versión = doc en el mismo commit; `main.css` canónico para DESIGN |
| Claims inventados en README/docs | Evidence policy (`github-readme-generator`) + revisión humana |
| Blood pre-alpha (sin compat, TLS/cripto sin auditar, sin driver SurrealDB) | Experimento aislado timeboxed (P5); Rust sigue en producción |
| Herramientas jóvenes (`jjq` v0.2.0, VHS, `br`, `ontology-anything`, DeskDive) | Spike antes de adoptar; fallback simple (`just land`, GIF manual, markdown, importador propio) documentado |
| Design skills con Node/licencia (CC-BY de `unslop`) | Solo dev/opcional, fuera del runtime; atribución si se copia contenido CC-BY; preferir `impeccable` (Apache-2.0) y `unslop-anything` (MIT) |
| Reviews Clatri: créditos agotados a mitad de mes, paridad Android incompleta, performance Android | Precio/uso claros sin créditos sorpresa; probar Android real en P1; monitorear quejas en demo semanal |
| Un solo dev | CLI + docs + deck semanal + cola de tareas auditable |
| Dependencias beta (SurrealDB) | Pin + monitoreo + puerto como salida |

## 10. Próxima acción

1. Revisar este plan v5 rev. 2 (incluye §12–13; nada se implementa antes).
2. Con el visto bueno: ejecutar **P0.5** (consolidar docs + `UX.md` + README presentable + UI/UX QA + spike de merge queue), luego **P1**.
3. En paralelo, pedir a Andrés los números de `BUSINESS.md` y bocetar el orbe (personaje/expresiones) con David.

## 11. Mapa de documentación (propuesto)

Una fuente por tema. Raíz = estándar OSS; el resto en `docs/`.

| Doc | Dueño único de | Acción P0.5 |
|---|---|---|
| `README.md` (raíz) | Entrada, pitch, demo, quickstart, índice de docs | Reescribir (D10) |
| `SPEC.md` (raíz) | Contrato normativo: C/V/T/B (§G mission control) | Reparar C1/§I |
| `docs/PLAN.md` | Fases, decisiones, riesgos (este archivo) | v5 |
| `docs/ARCHITECTURE.md` | Capas, flujo de datos, mecanismo del harness | Mover + trim |
| `docs/DESIGN.md` | Tokens, material, orbe, motion, feedback, a11y visual | Mover + re-sync `main.css` |
| `docs/UX.md` **(nuevo)** | Flujos, estados, IA/navegación, copy/idioma, teclado/focus, respuesta TLDR, orbe expresivo/Guide mode, interacción del asistente/decisiones, onboarding, TUI | Crear delgado |
| `docs/CONVENTIONS.md` | Layout, ports/capas (V1/V7), VCS/commits, reglas de higiene | Mover + reparar |
| `docs/GUIDE.md` | Tutorial Rust + Dioxus para nuevos devs | Mover + reparar |
| `docs/modules.md` | Contrato de módulo (incluye superficie MCP/tools con schema) | Queda + añadir MCP (P0.5) |
| `docs/WEB.md` · `docs/ANDROID.md` | Notas de plataforma | Mover (a11y → link a DESIGN) |
| `docs/business/BUSINESS.md` · `COMPETITION.md` · `MARKETING.md` | Negocio, competencia, marketing | Mover |
| `docs/legal/COMMERCIAL.md` | Licencia y modelo comercial | Queda |
| `docs/decisions/*.md` | ADR históricos (con notas *superseded*) | Reparar 001/002 |
| `SECURITY.md` · `CHANGELOG.md` · `LICENSE` · `NOTICE` · `AGENTS.md` (raíz) | Seguridad, cambios, licencia, brief de agentes | AGENTS → breve |

**Regla:** un tema no se repite en dos docs; los demás enlazan al dueño. README solo resume y enlaza.

## 12. Herramientas evaluadas (2026-12-29)

| Área | Herramienta | Veredicto |
|---|---|---|
| README | `matiassingers/awesome-readme` | Lista de ejemplos (logo, GIF, badges, TOC, quickstart). **Inspiración**, no herramienta |
| README | `blader/humanizer` (skill) | Quita muletillas IA de la prosa; conserva hechos/citas. **Adoptar como pasada**, no cambia estructura |
| README | `pekral/github-readme-generator` (skill) | README evidence-based: cero comandos/badges/claims inventados. **Adoptar como checklist/proceso** |
| Charm | `vhs` (`vhs-bin` 2.0.1, `ffmpeg`) | **Verificado** (`.tape` → GIF en local). GIFs de CLI/TUI y golden ASCII; `vhs publish` opcional |
| Charm | `freeze` | PNGs de código/terminal; opcional para docs/blog (no instalado) |
| Charm | Bubble Tea, Lip Gloss, Huh, Wish, Glamour, Gum, Glow | Librerías Go; solo **referencia de diseño/UX**; Glow opcional para leer markdown. No entran al producto Rust |
| Merge queue | `stefanpenner/git-mq` | 160★, MIT, activo, **git-native** (worktrees, `refs/mq/*`, hooks, GitHub bridge WIP). No habla `jj`; choca con bookmarks/push multi-remoto → **no** |
| Merge queue | `paulsmith/jjq` | jj-native: bookmarks `jjq/queue/*`, `check_command`, `trunk_bookmark`, `wait/status --json/doctor`; Rust BSD-2, 27★, release v0.2.0 (feb-2026) → **verificado en spike 2026-12-29** con jj 0.48 (merge strategy, land + status Success en repo scratch). Ojo: el binario x86_64-linux trae interpreter Nix ausente; `patchelf --set-interpreter /lib64/ld-linux-x86-64.so.2` o compilar. Recetas `just queue` (jjq) + `just land` (fallback nativo) |
| Merge queue | `jj-stack` / GitHub stacked PRs + merge queue | Útiles solo si GitHub fuese el forge principal (PRs + CI remoto); hoy upd es primario → **no ahora** |
| Merge queue | `just land` propio | Fallback mínimo: fetch → rebase → `just ci` → ff-push; conflicto como dato de `jj` |
| Blood | `anomalyco/blood` + `awesome-blood` (useblood.dev/bloodpkg) | Pre-alpha (repo 12-dic-2026, 23k★, 3.8k issues, sin compat backward, TLS/cripto sin auditar, MIT). Tiene `pkg/http`, `sql/pg`, `bsqlite`, `tui`, `ui/web`, ~1.8k paquetes comunitarios; **sin driver SurrealDB** ni equivalente Dioxus fullstack → **experimento P5**, no producción |

## 13. Referencias analizadas (2026-12-29)

| Referencia | Qué aporta | Decisión / fase |
|---|---|---|
| [`heydamir/unslop`](https://github.com/heydamir/unslop) (CC-BY-4.0, 35k★) | Skill anti-slop: detecta gradientes morados, glows, emoji labels, copy gritona y arregla pantalla por pantalla; soporta sitios live vía Playwright | **Referencia**, no instalar como dependencia; preferir las otras dos (licencia MIT/Apache) |
| [`erkamyaman/unslop-anything`](https://github.com/erkamyaman/unslop-anything) (MIT, 5.4k★) | Skill OpenCode (`npx unslop-anything`): `review`/`treat`, score /24, detector, reglas ilustradas; prioriza quejas reales (listas lentas, botones que se mueven, estados "Oops") | **Adoptar** como pasada de QA de UI (P0.5 y antes de landing P3) |
| [`pbakaus/impeccable`](https://github.com/pbakaus/impeccable) (Apache-2.0, Rust, 133k★) | Detector determinista de 63 reglas sin LLM (`npx impeccable detect`, JSON/SARIF/URL), `critique`/`audit` P0–P3, `critique`/`document` de DESIGN, 24 comandos, hook de edición | **Adoptar** como QA principal (dev-only, Node opcional); no duplicar `PRODUCT.md` |
| [`lymvista/DeskDive`](https://github.com/lymvista/DeskDive) (Apache-2.0/MIT, Rust, 7.1k★) + OpenAI **Skydive** | Alternativa open-source nativa a Skydive: binario <25 MiB, captura <6 ms, MCP stdio (6 tools), `workflow_v1`, Guide mode (resalta sin clickear), Confirm local que el MCP no puede saltar, pausa por input físico, HUD excluido de captura, Ollama local, Linux/macOS/Windows | **Referencia + conector opcional P2**. En MVP: "ojos" = contexto nativo de la app, no captura de pantalla del SO; seguridad por capas (D14) |
| [`gogoymh/ontology-anything`](https://github.com/gogoymh/ontology-anything) (Apache-2.0, Rust, 2k★) | Ontología verificada con procedencia (documento/línea/celda): 17 algoritmos, lectores deterministas sin modelo para tablas/JSON/CSV/SQL/código, HTTP+gRPC+CLI, `--offline`; verifica que cada hecho citado exista en la fuente | **Evaluar** como conector de importación/ontología (D16, P1/P2); el MVP puede usar schema+procedencia propios; no hard dependency |
| [`joshkim456/visi`](https://github.com/joshkim456/visi) (MIT, 418★) | Cara para agentes: 11 feelings (`calm/warm/curious/unsure/delighted/startled/angry/deflated/docile/disdainful/neutral`), 5 activities (`idle/listening/thinking/speaking/working`), gaze a un elemento, `hold/over/settleMotion`, resting mood, 7 personajes, WebGL/React | **Inspiración** (D17): portar vocabulario y comportamiento al orbe Dioxus nativo; no añadir React. Evitar feelings hostiles hacia el usuario |
| **Clatri** (`com.clatri`, Gurwi LLC; Play 4.0★/26 reviews, 1k+ installs; sitio/docs) | Chat-first que "entiende contexto, recuerda y actúa"; 254 tools/root agent; entidades aisladas (personal/negocios); lectura de extractos con duplicados/monedas y "solo registra lo que confirmas"; capas de seguridad (2FA, RLS, storage separado, cifrado, app lock); MCP+API con tokens/scopes y OpenAPI; **reviews**: positivo "una instrucción dejó 80% de finanzas organizadas", soporte rápido, intuitiva; negativo créditos agotados en 8–10 días, suscripción mensual no vale la pena, falta Google Pay en Android, rendimiento Android, "no funciona bien" | **Referencia de confianza/eficiencia** (P1 UX/confianza, P4 seguridad/SaaS): respuesta TLDR, confirmar antes de registrar, procedencia, costos claros sin créditos sorpresa, paridad y performance Android, soporte visible, personaje/mascota (D18/D19) |
| [`Tencent/LoopForge`](https://github.com/Tencent/LoopForge) (MIT con excepciones de terceros, Go, 7.3k★) | Workspace self-hosted (Docker/MySQL) para delivery con agentes de código: Main Bot, roles, LOOPs reutilizables, human gates, sandboxes, checkpoints/historial, steering, reportes de costo, 10 CLIs de agentes | **Referencia/evaluación P4** (D19): patrones de gates/checkpoints/roles; es para coding agents, no para acciones de negocio; no meter en MVP |
| **Liquid d1.3-ultra** (hosted) / **Perplexity Decider Flash v1.3** (Apache-2.0, 4B) | d1.3-ultra: API Liquid, texto+imagen+audio, respuestas tipadas (choice/noul/score/text/date/spans/boxes), probabilidades calibradas; d1-2B/d1-omni-2B open weights (LFM Open License). Decider Flash v1.3: Qwen3.5-4B, texto+imagen, `locate`, 262K ctx, HF/OpenRouter/API, ~8.5 GiB BF16 (GPU CUDA) | **Adoptar vía port `DecisionModel`** (D15): reglas piso + adaptadores; medir latencia/costo/calibración en corpus sucio; local opcional (Ollama/GPU) |
