# Architecture

One page. If you read one document about the code, read this one.
Contract: `SPEC.md` (§C constraints, §V invariants). Layout rules: `docs/CONVENTIONS.md`.

## The shape

```
crates/orbe-api/          # the only crate today (split planned — see PLAN P2)
├── src/core/             # entities + domain rules. Pure. No I/O, no frameworks.
├── src/flow/             # use cases. Orchestrate core + ports. No axum/surrealdb/dioxus.
├── src/gate/
│   ├── ports.rs          # traits: ProductRepo, MovementLog, CategoryRepo, SupplierRepo, Clock
│   └── surreal/          # the only place that imports `surrealdb::*`
├── src/wire/             # axum REST handlers (/api/v1/inventory/*)
└── src/ui/               # Dioxus app + #[server] fns (/api/*)
```

Dependencies point one way:

```
core ← flow ← gate/ports ← gate/surreal
                     ← wire
                     ← ui (through #[server] fns)
```

Reverse arrows are forbidden and checked by `scripts/layer-check.sh` (SPEC V1, V7). When the
crate split lands (PLAN P2), the compiler enforces this instead of a grep.

## Data path

```
browser → #[server] fn → flow use case → port (trait) → SurrealDB adapter → SurrealDB
curl    → axum handler → flow use case → port (trait) → SurrealDB adapter → SurrealDB
```

The REST API and the server functions are two doors into the same use cases — never duplicated
logic. Money is `i64` minor units end to end (SPEC V9). Writes go through parametric queries so
SurrealDB computes `time::now()` and record ids itself (SPEC V8).

## Modules (platform model)

Orbe is a platform; inventory is the first module. A module owns its data and exposes a
**contract**: typed operations (idempotent, with `dry-run`), events, and an audit trail.
Every module is operable through **UI, API, CLI and TUI** — same operation, four doors.
The assistant reaches a module only through its contract, never through its storage (SPEC C18, V16).
See `docs/modules.md` for the contract shape.

## Assistant harness (implemented — PLAN P1)

```
input (text/voice/API)
  → decision model (typed questions → calibrated probabilities; rules are the floor)
  → task (a `br` issue: idempotent, auditable, with dependencies)
  → harness: Working · Checking · Ready · Needs your decision   (state computed, never guessed)
  → execution: dry-run → receipt (frozen candidate) → atomic apply → rollback on failure
  → feedback: orb state + progress ring + audio (opt-in) + haptic + aria-live
```

Guarantees the harness must hold: one writer per resource (leases, SPEC V13), mutations are
atomic (V12), detected anomalies are proposed and never auto-corrected (V14), and no task
exceeds 30 minutes — over-budget work is split and the user warned (V15).

Code map (P1.2):

| Piece | Where |
|---|---|
| Domain rules: `TaskState`/`compute_task_state`, `TaskKind` budgets + 30 min hard cap, `Receipt`/`UndoHandle`/`Event`/`AuditEntry`, `Lease` | `crates/orbe-api/src/core/assistant.rs` |
| Use cases: `apply_stock_adjustment`, `undo_receipt`, `submit_task`, `update_task_facts`, reads | `crates/orbe-api/src/flow/assistant.rs` |
| Ports: `HarnessStore`, `TaskTracker` | `crates/orbe-api/src/gate/ports.rs` |
| Adapters: Surreal `receipt`/`audit`/`task`/`lease` tables, `MemoryHarnessStore`/`MemoryTaskTracker`, `BrTaskTracker` | `gate/surreal/harness.rs`, `gate/memory.rs`, `gate/tracker.rs` |
| REST `/api/v1/assistant/*` + server fns `/api/assistant/*` | `wire/assistant.rs`, `ui/server_fns.rs` |

Mutation order: validate → idempotency replay (`idempotency_key`) → lease `product:<id>`
(held by another writer → `409`) → `dry_run` returns the receipt and writes nothing →
apply stock + movement → verify by re-read (mismatch = compensated + `verification failed`) →
receipt + audit (save failure = compensating inverse movement) → release lease. Undo replays
the typed `UndoAction` (inverse movement), verifies stock equals the receipt's `before`, marks
`rolled_back`, and is idempotent on repeat.

Task queue: tasks live in `task`; `br` is a best-effort mirror enabled with
`ORBE_TASK_QUEUE=br` (default: local in-process ids, so dev/CI never mutate `.beads/`).

### App context (D14)

`core/context.rs` defines `AppContext` (route, visible entities, selection, open form,
recent events/tasks, optional DOM/a11y subset, optional visual request) and the pure rules:
`is_sensitive_field`/`redact_form` (credential + payment fields → `[redacted]`),
`validate_visual_consent` (visual capture requires `consent.visual_capture`; default off),
`trim_to_budget` (drops DOM → entities → oldest events → tasks until JSON fits the byte budget,
default 4096) and `privacy_line`. `ContextCache` keeps the last snapshot fresh for
`CONTEXT_TTL_SECS = 10` per scope (`route|search`) and is invalidated on any mutation
(`Runtime::invalidate_context`, called by every write handler/server fn).

`flow::capture_context` builds the snapshot from native state only (inventory list/search,
harness audit trail + tasks) — no OS capture. Surfaces: `POST /api/v1/assistant/context`
and server fn `capture_app_context` (`POST /api/assistant/context`); the inventory page shows
a `ContextIndicator` with the visible affordance + privacy line.

## Decision model (D15, SPEC C24)

Typed questions (`null` · `choice` · `score` · `text` · `date` · `span` · `box`) and typed
answers carrying calibrated probability `0..=1` (`core/decision.rs`). `Thresholds`
(default `auto=0.85`, `confirm=0.60`) route each answer: `auto` applies, `confirm` is
proposed, `reject` never acts (missing/invalid/low-confidence answers are rejected).

| Piece | Where |
|---|---|
| Port `DecisionModel::decide(DecisionRequest) → DecisionResponse` | `gate/ports.rs` |
| Rules floor (deterministic keywords/quotes/dates; honest low confidence) | `gate/rules_model.rs` |
| HTTP adapters + env factory: **Liquid native d1** (`/decisions/v1/systemone`, questions/state → noul/choice/score/text/date/box, answers+confidence back) and generic contract adapter (Decider Flash, Ollama, custom API) | `gate/decision.rs` |
| Use case `decide`: validate → primary → fallback rules on error/invalid → route | `flow/decision.rs` |
| REST `POST /api/v1/assistant/decisions`, server fn `request_decision` | `wire/assistant.rs`, `ui/server_fns.rs` |

Liquid hosted d1 (`ORBE_DECISION_PROVIDER=d1` or `liquid`): native calls to
`https://api.liquid.ai/decisions/v1/systemone` with enum model `d1.3-ultra`/`d1.3`, bearer key
from `ORBE_DECISION_API_KEY` or `LIQUID_API_KEY`, `state` = the redacted D14 `AppContext` JSON,
`questions` = typed object (`noul`/`choice`/`score`/`text`/`date`/`box`); Liquid answers are
mapped back to calibrated `AnswerValue`s (`confidence` → probability, score index → numeric
range). `ORBE_DECISION_ENDPOINT` overrides the URL. Verified live: captured inventory context
(A005 low stock) → `propose_restock` auto 0.854, `needs_attention` auto 0.893.

Generic HTTP contract (Decider Flash, Ollama, custom API): POST `DecisionRequest` JSON
(`questions`, optional `context`, `max_latency_ms`) → `DecisionResponse` JSON (`model`,
`answers`, `latency_ms`), endpoint required. Environment: `ORBE_DECISION_PROVIDER` = `rules`
(default) | `d1` | `decider` | `ollama` | `custom`; `ORBE_DECISION_API_KEY`; `ORBE_DECISION_MODEL`.
Missing key/endpoint or adapter error falls back to the rules floor, never fails startup.

## Feedback: orb + TLDR (D17/D18, SPEC C22)

`core/feedback.rs` holds the orb vocabulary (11 feelings, 5 activities) and the
deterministic mapping `TaskState → OrbState` (`Working`: calm/working + progress;
`Checking`: curious/thinking + progress; `Ready`: delighted/idle; `NeedsDecision`:
unsure/listening), plus the fixed-order `Tldr` response: one-line headline + action,
expandable steps/evidence, then confidence band, latency (`Receipt.latency_ms`) and cost
label. `tldr_from_receipt` derives the stock delta headline and the undo action (applied vs
dry-run vs rolled back); `tldr_from_task` derives task state + split warning.

UI: `ui/feedback.rs` renders `Orb` (CSS core + progress ring + always-on `aria-live`;
sound + haptic opt-in, default off) and `TldrView`. The inventory page derives the orb from
the latest harness task; product stock adjustments call the harness
(`apply_stock_adjustment` with a server-generated idempotency key) and render the receipt
TLDR with an inline **Deshacer** button (`undo_receipt`).

## Dirty data (D16 / SPEC C23, V14)

`core/dirty.rs` deterministic detectors over normalized product names/units/prices:
duplicate SKU (case-insensitive), near-duplicate (similarity ≥ 0.96), typo (≥ 0.80 and < 0.96,
Levenshtein), mixed units (same base name, same physical amount written in different units, e.g.
`1L` vs `1000ml`), absurd price (`price_cents <= 0` or > 100 000 000 cents). Every finding is a
`Proposal` (`kind`, `subject_ids`, `summary`, `evidence`, `suggested_action`, `confidence`,
`provenance` = `product:<id>` + field, `auto_applied` always `false`). Flow `detect_dirty_data`
is read-only — confirmation happens through normal module ops. Surfaces:
`GET /api/v1/assistant/dirty-data`, server fn `dirty_data`.

Benchmark (T43): `database/seeds/dirty-benchmark.toon` holds labelled product rows plus
labelled decision prompts; `flow::dirty::benchmarks` asserts detector recall/precision and the
rules decision floor accuracy (prints metrics).

## Home: attention, decision packages, decision memory (T45)

`core/home.rs` holds deterministic attention ordering (`LowStock` → `TaskDecision` →
`DirtyData`, severity then subject), `DecisionPackage` (question, options with impact/evidence/
risk, recommendation, risk, status `pending|approved|rejected|deferred`), `resolve_package`
(approved requires an option key; rejected/deferred carry none; re-resolve is a conflict) and
`DecisionMemoryEntry` (every resolution keeps question/choice/actor/time). `flow/home.rs`:
`build_home` (products + dirty proposals + tasks → attention; packages; memory),
`create_package`, `resolve_decision_package`. Persistence via `HarnessStore`
(`package`/`decision` tables); surfaces: `GET /api/v1/assistant/home`,
`POST /api/v1/assistant/packages`, `POST /api/v1/assistant/packages/{id}/resolve` and matching
server fns; the `/` Home page renders the attention list, decision cards with approve/defer,
and decision memory.

## Local dictation (Hex) + product images + proactive help

- **Hex** (`gate/hex.rs`): `POST /api/v1/assistant/transcribe` (raw audio body) writes a temp
  file and runs `hex transcribe <file> --json` (Hex decodes webm/opus, wav, ogg, mp3… on
  device with its local model). Env `ORBE_HEX_BIN` (default `hex`), `ORBE_HEX_LANGUAGE`
  (optional). Failure/empty audio → `503 {"error": …}`; nothing leaves the machine.
- **Images** (`gate/images.rs`, `gate/surreal/image.rs`): `POST /products/{id}/image` runs
  ImageMagick (validates image, ≤25 MB source): webp thumb ≤160 px, JPEG XL ≤1600 px looped
  down in quality/size until **≤ 1 MB**, original bytes preserved. Stored in `product_image`
  (base64); `GET …/image/thumb|zoom|original` serve them (`image/webp`, `image/jpeg`,
  original mime). Invalid upload → `422`, missing product → `404`.
- **Proactive help** (`core/help.rs`, `flow/help.rs`): deterministic patterns (low stock,
  dirty proposals, pending decision, empty, >12 products) → candidate templates → decision
  model chooses one question (or `ninguna_pregunta`); options capped at 3 and ordered
  `negative → neutral → positive`. `POST /api/v1/assistant/help` has a **90 s server cooldown**
  (`AssistantState.last_help`); `POST /help/answer` records the choice in decision memory.
  Server fns `suggest_help`/`answer_help` drive the orb popup (client loop: 9 s idle, then
  every 45 s).

## Storage

SurrealDB (kv-mem in dev, a real deployment in prod). Schema lives in
`database/schema/Inventory.surql` and is applied at boot by `gate::apply_schema`; seeds are
`.toon` files in `database/seeds/` loaded with `ORBE_SEED=1`. Harness tables: `receipt`
(payload JSON + unique `idem_key`), `audit`, `task`, `lease` (one row per resource, ms expiry).

## Test auth (P1)

`gate/auth.rs` holds the test-grade credential: one shared password from `ORBE_PASSWORD`
(default `123`, startup warning), in-memory session tokens (lost on restart), no users/roles.
`flow::backup` owns the portable `orbe-backup` envelope and validation over the
`BackupStore` port (P4); `gate/surreal/backup.rs` implements it with SurrealDB `.surql`
export/import (probe-validated, tables cleared before restore), exposed by
`wire/admin.rs` (`/api/v1/admin/{backup,restore}`) and the CLI. A cloud adapter can
implement the same port (managed snapshot/object storage) without touching flow.

`wire/auth.rs` exposes `POST /api/v1/auth/login` (sets HttpOnly `orbe_session` cookie),
`POST /api/v1/auth/logout` (revokes + clears) and `GET /api/v1/auth/status`; the
`require_auth` middleware protects every `/api/*` path except `/api/v1/auth/*`, accepting the
session cookie or the `x-orbe-password` header (CLI/smoke). `orbe` CLI sends `ORBE_PASSWORD`
(default 123) as that header. UI `/login` posts the password and redirects to `/`.
**Not production auth** — tenants/users remain pending.

## Surfaces

| Surface | Entry | Notes |
|---|---|---|
| Web | `dx serve` / `just dev` | SSR + hydration; PWA manifest + `sw.js`; `/login` test auth; fixed-viewport shell with scroll signals |
| REST | `/api/v1/inventory/*`, `/api/v1/assistant/*` | for non-Dioxus clients |
| Server fns | `/api/*`, `/api/assistant/*` | the only path the UI uses (SPEC V7) |
| CLI / TUI | `orbe` binary (`src/bin/orbe.rs`) | same contract as REST (`--json` for agents, `ORBE_URL`); `orbe tui` is a minimal line REPL over the CLI |
| Android | `just android` | APK; needs `ANDROID_HOME` + JDK 17 (see `docs/ANDROID.md`) |

## Toolchain

Rust toolchain pinned in `rust-toolchain.toml`; lints in `clippy.toml`; the local gate is
`just ci` (see `docs/CONVENTIONS.md` §8). Profiles live in the workspace root `Cargo.toml` so the
server and WASM builds share one `target/`.
