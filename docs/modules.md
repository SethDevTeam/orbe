# Modules — the contract

> SPEC C18, V16. Companion to `docs/ARCHITECTURE.md`. This is the shape every module
> must have before it ships. Inventory is the reference module.

Orbe is a platform. A **module** is a unit of work that owns its data and exposes
one contract. Modules do not import each other's internals; they talk through
contracts (or events).

## 1. What a module owns

| Asset | Where it lives | Owner |
|---|---|---|
| Entities + rules | `src/core/<module>` | the module |
| Use cases | `src/flow/<module>` | the module |
| Ports (traits) | `src/gate/ports` | the module |
| Storage adapter | `src/gate/<store>/<module>` | the module (only file that imports the DB) |
| REST handlers | `src/wire/<module>` | the module |
| Server fns + UI | `src/ui/<module>` | the module |
| Schema + seeds | `database/schema/<Module>.surql`, `database/seeds/` | the module |
| CLI commands | `orbe <module> <op>` | the module |
| TUI view | the module's view over the same contract | the module |

A module never reaches into another module's tables or structs. If it needs
something, it calls a contract operation or listens to an event.

## 2. The contract

Every module exposes **typed operations**. An operation is a single business
action with a stable shape:

```
Op = {
  name:        "<module>.<verb>"        # e.g. inventory.adjust_stock
  input:       typed, validated         # no untyped blobs
  idempotency: IdempotencyKey           # same key = same outcome, never double-applied
  dry_run:     bool                     # true → compute receipt, write nothing
  output:      Result<Receipt, Error>
}

Receipt = {
  op_id, applied_at, actor,
  changes:  [before → after],           # enough to verify AND to roll back
  events:   [<event>],
  undo:     UndoHandle                  # verifiable rollback (SPEC C19, V12)
}
```

### Rules

1. **Typed.** Inputs and outputs are structs in `core`. No `serde_json::Value` in a signature.
2. **Validated at the boundary.** A module validates its own input; callers do not.
   Errors are typed and carry the field + reason (`FlowError`), never "something failed".
3. **Idempotent.** Every mutating op takes an idempotency key. Replaying the same key
   returns the stored receipt and does not apply the change twice.
4. **Dry-run is mandatory.** `dry_run: true` returns the receipt with the exact changes
   (and the undo handle) without touching storage. This is what the assistant shows in a
   decision package.
5. **Atomic.** All-or-nothing (SPEC C19, V12). If any part fails, no part lands.
6. **Auditable.** Every applied op appends to the module's audit trail: who, when, what,
   why (reason string), the idempotency key and the undo handle.
7. **Reversible.** Every mutating receipt has a working undo handle; rollback is verified
   by re-reading the affected state.
8. **Events.** A module emits domain events on apply (and on undo): `<module>.<past-tense>`
   with the minimal payload (`id`, `changed_fields`). The assistant and other modules
   subscribe; nobody polls storage.

### Events (minimal envelope)

```
Event = { id, name, at, actor, subject: "<record id>", payload, receipt_id }
```

## 3. Surfaces — four doors, one contract

Every operation is reachable through UI, API, CLI and TUI (SPEC C18). They call the
**same** flow use case; none of them re-implements logic.

| Surface | Path | Notes |
|---|---|---|
| UI | Dioxus page / component | through a `#[server]` fn (V7) |
| API | REST `/api/v1/<module>/…` + server fns `/api/…` | JSON; real HTTP status (`404`, `409`, `422`) |
| CLI | `orbe <module> <op> --json` | agent-first: deterministic output, non-zero exit on error |
| TUI | `orbe tui` (ratatui, yazi-style) | same REST client/contract as CLI (`ORBE_URL`), no second client |

The assistant reaches a module **only** through the contract — never its storage
(SPEC C18, V16). A prompt-injected payload from a module is untrusted input: the
harness runs dry-run first, requires a receipt, and asks a human before mutations.

## 4. Concurrency and time

- **Leases.** One writer per resource (SPEC C25, V13). A mutating op takes a lease on
  the records it touches; a second writer gets `409 Conflict`, never a lost update.
- **Time budget.** Simple updates < 5 s, planned work ≤ 1 h, hard cap 30 min (SPEC C21,
  V15). Over budget = split the task and warn; never overrun.
- **Anomalies are proposed, never auto-corrected** (SPEC C23, V14): duplicates,
  near-duplicates, typos, mixed units, absurd prices come back as a proposal with
  evidence; a human confirms.

## 5. Reference module: inventory

| Op | Input | Receipt changes | Events |
|---|---|---|---|
| `inventory.create_product` | `NewProduct` | new record | `inventory.product_created` |
| `inventory.update_product` | `id`, `NewProduct` | changed fields | `inventory.product_updated` |
| `inventory.delete_product` | `id` | removed record | `inventory.product_deleted` |
| `inventory.adjust_stock` | `id`, `kind(In/Out/Adjust)`, `qty`, `reason` | stock delta + movement | `inventory.stock_adjusted` |
| `inventory.list_products` | filter | – (read) | – |
| `inventory.list_movements` | filter | – (read) | – |

Through the harness (`POST /api/v1/assistant/stock-adjustments`) `inventory.adjust_stock`
additionally takes `idempotency_key`, `actor`, `task_id?`, `dry_run` and returns a `Receipt`;
undo is `POST /api/v1/assistant/receipts/{id}/undo`.

Money is `i64` minor units end to end (V9). Writes go through parametric queries so the
store computes `time::now()` and record ids itself (V8). Oversell is rejected (B3 → moved
to proposal-based detection in P1), missing records return `404` (B4).

## 6. Checklist — a new module is done when

- [ ] `core/<module>` has entities + rules with unit tests (no I/O).
- [ ] `flow/<module>` exposes every op as an idempotent, dry-runnable, atomic use case.
- [ ] `gate` has a port trait + one adapter; no other file imports the DB driver.
- [ ] REST + server fn routes exist with real status codes; invalid input → `422`.
- [ ] Audit trail records every applied op with its receipt + undo handle.
- [ ] Events are emitted with the envelope above.
- [ ] CLI verb exists and prints `--json`.
- [ ] MCP tool (via `orbe mcp`) exposes the op with a JSON schema; `orbe schema --json` lists it.
- [ ] A UI page exists (at least list + one action) using the server fn.
- [ ] `scripts/layer-check.sh` passes; tests + smoke are green.
- [ ] `database/schema/<Module>.surql` + a seed `.toon` exist.
- [ ] The module appears in `docs/PLAN.md` with its differentiator and phase.

## 7. Planned module order

1. **inventory** — MVP (products, categories, suppliers, stock, movements, dirty-data).
2. **billing** — invoices, DIAN compliance, payments (Phase 5).
3. **transport / parking** — logistics and yard management (later).

Deliberately not modules: auth/tenancy (shared platform service), the assistant
(harness, not a module), the landing page (`site/`).

## 8. Agent surfaces — CLI, `orbe schema`, MCP

Agents are first-class users. Every module op is reachable through:

- **CLI**: `orbe <verb> --json` (same REST contract; see `orbe help`).
- **Schema**: `orbe schema --json` returns a stable machine-readable contract — `entities`
  (ids + fields), `commands` (CLI verb + REST endpoint), and `tools` (MCP tool defs).
- **MCP** (`orbe mcp`): a JSON-RPC 2.0 server over stdio implementing `initialize`, `ping`,
  `tools/list` and `tools/call` (newline-delimited messages). Tools: `list_products`,
  `alerts`, `dirty_data`, `list_tasks`, `adjust_stock`, `undo_receipt`, `submit_task`,
  `capture_context`, `ask`, `schema`. Each tool calls the same REST/harness path as the CLI,
  so leases, idempotency, receipts and undo apply unchanged. Tool failures return
  `{isError: true}` in the result; protocol errors use JSON-RPC codes (`-32601` unknown method,
  `-32602` bad params/tool, `-32700` parse).
- **TUI** (`orbe tui`): ratatui view over `/api/v1/inventory/products` and the assistant
  endpoints — fuzzy filter (`/`), preview pane, batch marks (`space`), batch stock adjust
  (`a`: kind → qty → dry-run preview → confirm `y`), command palette (`:`), output panel.
  Same auth env as the CLI (`ORBE_URL`, `ORBE_PASSWORD`).
- **Admin/backup** (P4): `GET /api/v1/admin/backup` returns an `orbe-backup` v1 envelope
  (format, version, created_at, backend, base64 dump); `POST /api/v1/admin/restore` validates
  the envelope, probes the dump and replaces the store. CLI: `orbe backup [--json]`,
  `orbe restore <file>`. Same auth as the rest of `/api/*`.
- Auth: `ORBE_URL` + `ORBE_PASSWORD` (test-grade P1). Scoped MCP/API tokens per entity/tenant
  arrive with hosting (P4).
