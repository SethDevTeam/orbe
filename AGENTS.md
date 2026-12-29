# Orbe — agent brief

Rust monorepo: Axum 0.8 + Dioxus 0.7 fullstack + SurrealDB 4.x (`kv-mem`), single crate
`crates/orbe-api/`. Phase 1 = inventory module; assistant/platform roadmap in `docs/PLAN.md`.

## Contract (read `SPEC.md` for the normative text)
- Layers: `core ← flow ← gate/ports ← gate/surreal`; `wire/` and `ui/` (`#[server]` fns) call
  `flow/` only. **V1/V7** are enforced by `just layer-check` (`scripts/layer-check.sh`).
- Money is `i64` minor units (`*_cents`), never float (C14/V9). `Cargo.lock` is authoritative
  (V10) — never delete or regenerate it casually.
- Schema: `database/schema/Inventory.surql` (applied at boot). Seeds: `database/seeds/*.toon`
  (C11). Writes use parametric queries with `type::record()` + server-side `time::now()` (V8).
- `.beads/` is local-only, never committed (C16).

## Commands
- `just ci` — the only gate (fmt, clippy, layer, tests, build, deck parity; `--full` adds smoke
  + wasm + size). Local, no hosted CI (C13).
- `just commit "msg"` — runs the gate, describes the change, advances `develop`.
  `main` only moves via `just release`. Push is a user decision (`just push`).
- `just dev` · `just test` · `just smoke` · `just layer-check` · `just seed` · `just help`.
- `jj` (jujutsu) is the VCS; `develop` is integration, `main` stable.

## Docs map — one owner per topic
| Topic | File |
|---|---|
| Normative contract (C/V/T/B) | `SPEC.md` |
| Phases, decisions, risks | `docs/PLAN.md` |
| Layers, data path, harness | `docs/ARCHITECTURE.md` |
| Visual system + orb | `docs/DESIGN.md` (`crates/orbe-api/public/main.css` is canonical for tokens) |
| Flows, states, interaction | `docs/UX.md` |
| Layout, ports, VCS, hygiene | `docs/CONVENTIONS.md` |
| Tutorial Rust + Dioxus | `docs/GUIDE.md` |
| Module contract | `docs/modules.md` |
| Platform notes | `docs/WEB.md`, `docs/ANDROID.md` |
| Business, competition, marketing | `docs/business/{BUSINESS,COMPETITION,MARKETING}.md` |
| License / commercial model | `docs/legal/COMMERCIAL.md`, `LICENSE`, `NOTICE` |
| ADRs | `docs/decisions/*.md` |

Hygiene: any change to a path, command or version updates its owner doc in the same commit and
adds a `CHANGELOG.md` Unreleased entry. Never implement `docs/PLAN.md` phases without user approval.
