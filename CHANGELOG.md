# Changelog

All notable changes to Orbe are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

> Generated with `git-cliff` from conventional commits (`just changelog`).
> Hand edits are allowed only to the `Unreleased` section's prose.

## [Unreleased]

### Added
- Operational backup/restore (P4): portable `orbe-backup` v1 envelope (format, version,
  backend, base64 dump) via `flow::backup` + `BackupStore` port; REST
  `GET /api/v1/admin/backup` and `POST /api/v1/admin/restore` (validated envelope, probe
  import, exact replace); Surreal native `.surql` dump adapter; CLI `orbe backup [--json]`
  and `orbe restore <file>`; unit + Surreal round-trip tests and smoke checks.
- Landing page (P3): `site/` — static, no framework/build/trackers: scroll-guided orb hero,
  interactive reusable "needs your attention" demo (`site/demo.js`), the three questions,
  modules, pilot CTA, ES/EN toggle; self-hosted OFL fonts; `site/README.md` Cloudflare Pages
  setup (deploy pending credentials).
- Login screen: branded `Entrar a Orbe` (orb hero + one-field card), `?next=` return to the
  shared deep link, loading state and clear error message; unauthenticated HTML routes
  redirect (303) there.
- TUI (P2): `orbe tui` — ratatui yazi-style view over the same REST contract: product list
  with fuzzy filter (`/`), detail preview (price, stock bar, low-stock state), batch marks
  (`space`), batch stock adjust with dry-run preview and confirm (`a`: `in|out|adjust` → qty
  → `y`), command palette (`:`), output panel, keyboard-first navigation (`j/k`, `g/G`,
  `r`, `?`, `q`). Pure key reducer + TestBackend render covered by unit tests.
- Agent surface (P2): `orbe schema --json` — a stable, machine-readable contract (entities,
  commands + REST endpoints, MCP tool definitions) — and `orbe mcp`, an MCP JSON-RPC 2.0
  server over stdio (`initialize`, `ping`, `tools/list`, `tools/call`) exposing 10 tools
  (`list_products`, `alerts`, `dirty_data`, `list_tasks`, `adjust_stock`, `undo_receipt`,
  `submit_task`, `capture_context`, `ask`, `schema`) over the same REST/harness contract, so
  leases, idempotency, receipts and undo apply unchanged.

### Changed
- Mobile UX: virtual keyboard replaces existing input value on open (numeric clear, text
  select-all; keypad starts empty); automatic D14 context via `window.OrbeBus` event bus
  (route/search/focus/selection triggers, debounce+dedupe; "Leer contexto" button removed);
  product rows with name details popup, compact colored stock pill with hover/tap detail,
  reason chip truncated to 20 chars opening an enlarged input popup, and portrait layout
  that keeps names readable; New product with auto-formatted price (`3.500` → `350000`
  cents), inline ghost labels/symbols, stock+min row, and tap-list / hold-drag option pickers.
- Orb: 80 % opacity when idle, quickly fades to full opacity on hover/focus/click/drag
  (app) and when active/scrolling/resolved (landing).
- Plan (P2/P4): flexible, fully modular cloud backend (AWS or equivalent) behind the existing
  `gate/ports` adapters, with AWS simulators (LocalStack/Moto) in tests.
- Auth UX: unauthenticated HTML requests redirect to `/login` (303) instead of rendering
  `error running server function: HTTP 401` — shared links now open the login form; API
  endpoints still return JSON `401`. Only `/login` and static/PWA assets are public.
- Single-scroll rule: the product list no longer scrolls on its own anywhere; `.o-main` is
  the only scroll surface per view with its overflow pill.
- Brand `Orbe` now uses round **Poppins** (`--o-font-brand`); the orb is born from the brand
  `O`: the white `O` morphs into the orb — scaling from the letter's size to the orb's size in
  under 1 s — then glides to its resting spot, and the letter reappears subtly. Orb hides only
  when a strong flick carries it off screen (drop/drag only repositions); hold (> 450 ms) opens
  a listening popup with pulsing mic and live transcript, release transcribes locally via
  **Hex** (`POST /api/v1/assistant/transcribe`, `hex transcribe --json`).
- Product images: inline thumbnail with placeholder + click-to-open lightbox (click outside
  closes) with zoom 1×–5× and Original button; upload validates/optimizes via ImageMagick to
  webp thumb + ≤1 MB JPEG XL + preserved original (served on demand via
  `/image/thumb|zoom|original`, stored in `product_image`).
- Proactive help: pattern bank (low stock, dirty data, pending decision, empty, many
  products) + decision model chooses one question; ≤3 answers ordered negative-left …
  positive/idempotent-right; 90 s cooldown; answers stored in decision memory. Answering now
  also **guides** you to the thing it refers to: the app scrolls to that row/control (if hidden)
  and blinks a soft glow that fades away within 3 s.
- Product list is **paginated** in batches of 5 with clear prev/next controls and immediate
  page switching; rows are compacted to a single tight line so a full page fits without
  scrolling (no inner or outer scroll for a page of products).
- **Keyboard navigation** for lists/tables: a maintained row selection you can move with
  arrows or vim `j`/`k` (and `Home`/`End`), page with `h`/`l`, and open with `Enter`. It skips
  inputs, overlays (orb/keypad/lightbox) and modifier combos, so it never collides with typing.
- **Fix:** UI server fns and the REST/CLI API now share one process-wide runtime instead of
  booting two separate in-memory stores; products/images created via the API/CLI appear in the
  UI and vice versa.
- Keypad is now a transformation of the qty field: the field itself becomes the edited value
  (`is-editing` highlight, live digits, no duplicate popup display); the compact popup is an
  anchored popover that renders below the field or flips above it near the bottom edge and
  adapts on resize/scroll; Cancelar restores the previous magnitude.
- Orb is now a floating character over the app (Clippy-style) in its own font **Chakra Petch**
  with its own glassy popup and a WebGL flow shader; click opens the TLDR popup, drag uses
  BubbleStatus-style inertia/bounce, strong flick or bottom-center dock hides it; hide streak
  6 s → 36 s → locked until `Llamar al orbe` or focus/app reopen after 60 s (`core/orb.rs`);
  sounds + haptics now on by default with no toggle.
- Liquid hosted d1 adapter (`ORBE_DECISION_PROVIDER=d1`): native
  `/decisions/v1/systemone` translation of typed questions + redacted app context to
  Liquid `state`/`questions`, mapping calibrated answers back; verified live with d1.3-ultra
  on captured inventory context (`propose_restock` 0.854, `needs_attention` 0.893).
- Typography system: added self-hosted subset woff2 **Iosvmata** (`--o-font-data`, figures/
  codes/keypad) and **Pragmasevka** (`--o-font-condensed`, lists/tables/descriptions/meta),
  OFL licenses in `public/fonts/`; Atkinson Hyperlegible stays for short relevant data and
  user input (DESIGN §5, UX §2).
- Stepper has three explicit zones (`−` | value | `+`): clicking the value opens the keypad;
  removed the 500 ms hold gesture; compact keypad (244 px, 38 px keys).
- Responsive/adaptive shell: `height: 100dvh` flex shell with `.o-main` as the scroll
  region, fluid max width, ≤ 640 px single-scroll layout; scroll affordances
  (`↕ Hay más contenido — desliza` pill + bottom fade on scrollable lists) toggled reactively.
- Test-grade auth (P1): shared password `ORBE_PASSWORD` (default `123`), `orbe_session`
  cookie or `x-orbe-password` header, `/login` page, middleware on all `/api/*` except
  `/api/v1/auth/*`; CLI/smoke updated; tenancy/users still pending.
- Mission-control home / T45: `core/home.rs` (`AttentionKind`, `build_attention`,
  `DecisionPackage`/`DecisionOption`/`DecisionStatus`, `resolve_package`,
  `DecisionMemoryEntry`), `flow/home.rs` (`build_home`, `create_package`,
  `resolve_decision_package`), Surreal `package`/`decision` tables, REST
  `GET /api/v1/assistant/home`, `POST /api/v1/assistant/packages`,
  `POST /api/v1/assistant/packages/{id}/resolve` + matching server fns; Home page renders
  attention, decision cards (approve recommendation / defer) and decision memory.
- `orbe` CLI (T46): `products`, `alerts`, `adjust` (with `--dry-run`, `--reason`, `--actor`),
  `undo`, `tasks`, `task <title>` (with `--kind`, `--estimated`, `--approval`), `dirty`,
  `context`, `ask <prompt> <option>...` — same module contract as UI/REST, `--json` for
  agents, `ORBE_URL` target; `orbe tui` line REPL; smoke exercises the binary.
- Dirty-data detection / D16 (C23, V14): `core/dirty.rs` deterministic detectors (duplicate
  SKU, near-duplicate, typo via Levenshtein, mixed units via quantity parsing, absurd price)
  producing `Proposal`s with evidence, confidence, provenance (`product:<id>` + field) and
  `auto_applied = false`; flow `detect_dirty_data` is read-only; `GET /api/v1/assistant/dirty-data`
  + server fn `dirty_data`. Benchmark corpus `database/seeds/dirty-benchmark.toon` (labelled
  dirty products + decision prompts); `flow::dirty::benchmarks` asserts detector recall/
  precision and rules-decision accuracy.
- Orb + TLDR feedback / D17-D18 (C22): `core/feedback.rs` (11 feelings × 5 activities,
  `orb_state_for_task`, `confidence_label`, `Tldr`, `tldr_from_receipt`, `tldr_from_task`),
  `Receipt.latency_ms`, `ui/feedback.rs` (`Orb` with CSS core, progress ring, always-on
  `aria-live`, opt-in sound + haptic default off; `TldrView` with expandable steps and
  confidence/latency/cost badges), `.o-orb*`/`.o-tldr*` styles. Inventory page shows the orb
  from the latest harness task; product stock adjustments now go through the harness
  (`apply_stock_adjustment` + server-generated idempotency key) and render the receipt TLDR
  with an inline **Deshacer** button (`undo_receipt`).
- Pluggable decision model / D15 (C24): typed questions (`null`/`choice`/`score`/`text`/
  `date`/`span`/`box`) with calibrated probabilities and threshold routing
  (`auto=0.85`, `confirm=0.60`, else `reject`; missing/invalid answers rejected) in
  `core/decision.rs`; `DecisionModel` port; deterministic `RulesDecisionModel` floor
  (`gate/rules_model.rs`) with keyword/quote/date/span extraction and explicit overrides;
  HTTP adapter for d1.3-ultra / Decider Flash / Ollama / custom API (`gate/decision.rs`,
  env `ORBE_DECISION_PROVIDER`/`ENDPOINT`/`API_KEY`/`MODEL`, auto-fallback to rules);
  `flow::decide`; REST `POST /api/v1/assistant/decisions` + server fn `request_decision`.
- App context / D14 (`core/context.rs`, `flow/context.rs`): `AppContext` snapshot (route,
  visible entities from inventory list/search, selection, open form, recent events + tasks,
  optional DOM/a11y subset), sensitive-field redaction (`password`/`token`/`cvv`/… →
  `[redacted]`), visual capture gated on `consent.visual_capture` (default off), byte budget
  trimming (DOM → entities → events → tasks, default 4096 B), privacy line, `ContextCache`
  (TTL 10 s per `route|search` scope, invalidated by every write). Surfaces:
  `POST /api/v1/assistant/context`, server fn `capture_app_context`, and an inventory page
  `ContextIndicator` with visible affordance + privacy line.
- Assistant harness (P1.2): `core/assistant.rs` (deterministic `TaskState`, `TaskKind` budgets
  with 30 min hard cap, `Receipt`/`UndoHandle`/`Event`/`AuditEntry`/`Lease`), `flow/assistant.rs`
  (`apply_stock_adjustment` with `idempotency_key` replay, mandatory `dry_run`, lease `409`,
  verify-by-re-read + compensation; `undo_receipt` verifiable idempotent rollback; `submit_task`
  with budget split warning + `update_task_facts`), `HarnessStore`/`TaskTracker` ports, Surreal
  `receipt`/`audit`/`task`/`lease` tables, `MemoryHarnessStore`/`MemoryTaskTracker`, opt-in
  `BrTaskTracker` (`ORBE_TASK_QUEUE=br`), REST `/api/v1/assistant/*` and server fns
  `/api/assistant/*`; smoke covers dry-run/apply/replay/undo/audit/422/tasks.
- Inventory catalog completeness (T50): optional `category`/`supplier` refs on products,
  `CategoryRepo`/`SupplierRepo` ports + Surreal adapters, flow ops, REST
  `/categories` + `/suppliers` and matching server fns; seed gains suppliers and a low-stock item.
- Inventory alerts + detail + search (T51/T52): `GET /alerts` (`stock <= min_stock`),
  attention card + low-stock badge, `/inventory/{id}` detail with movement log, live search
  over SKU/name/category (`GET /products?q=`, server fn query param).
- Qty stepper on the inventory rows: the field is split in half (left subtracts, right adds),
  bounded `1..=999_999` with no zero/negative entry; crossing zero flips `In`↔`Out`
  (`Adjust` keeps its sign) and shakes the kind control; holding > 500 ms opens a custom
  numeric keypad (`0-9`, `000`, `⌫`). Pure logic in `crates/orbe-api/src/ui/qty.rs` (12 tests).
- Clear scrolling affordance on the product list (hint + styled scrollbar).
- P0.5 docs consolidation: single owner per topic (`docs/ARCHITECTURE.md`, `DESIGN.md`,
  `CONVENTIONS.md`, `GUIDE.md`, `WEB.md`, `ANDROID.md`, `business/{BUSINESS,COMPETITION,MARKETING}.md`;
  root keeps only standard OSS files).
- `docs/UX.md` — thin seed (flows, state matrix, TLDR contract, orb personality, decision packages).
- Self-hosted **Atkinson Hyperlegible** (OFL) for body/long-form text (`public/fonts/`),
  `--o-font-body` token; headings keep DM Sans.
- `just land` (native fallback merge queue) and `just queue` (jjq) with the spike result documented.
- Mission-control SPEC §G: platform of modules + orchestrator assistant (C18–C25, V11–V16, T38–T48).
- `docs/modules.md`: module contract (owns / contract / events / surfaces / leases / time / anomalies).
- Docs set: `ARCHITECTURE.md`, `WEB.md`, `ANDROID.md`, `SECURITY.md`, `COMPETITION.md`, `docs/business/MARKETING.md`.
- `rust-toolchain.toml` (1.97.1), `clippy.toml`, `changelog/unreleased/README.md`.
- Web MVP shell: topbar navigation, design-system CSS, seed data, PWA manifest + service worker.
- Local CI gate (`just ci`, `just ci-full`, `just commit`) with a hashed JSON report.
- `.toon` seed loader (`just seed` / `ORBE_SEED=1`).
- Client PDF pipeline on typst (`just deck-client`).
- `br` → remote issue mirror (`scripts/br-sync.sh`).
- Android APK build (`just android`).

### Changed
- Stack: SurrealDB 4.0 (4.1.2 lock), Axum 0.8.9, tokio/serde/chrono/tracing bumped; Dioxus 0.7.10 kept.
- Canonical repo moved to `SethDevTeam/orbe`; 6 old `Orbe-*` repos archived with redirect README.
- README rewritten (house header + opencode minimalism); roadmap lives in `docs/PLAN.md`, growth in `docs/business/MARKETING.md` §8.
- Repository layout: standard paths (`crates/`, `database/`, `config/`, `scripts/`, `docs/`); JuanJo.Decimal Q/W/Z retired.
- Branching: `develop` is integration, `main` is stable (`just release` promotes).
- Remotes: `upd` (private) · `codeberg` · `github` mirrors.

### Fixed
- P0.5 doc drift: SPEC C1 SurrealDB 4.x, `POST /products → 201`; DESIGN tokens re-synced with
  `main.css` (canonical) + shipped/planned component split; GUIDE 21 tests, real code map,
  `InventoryNew` route; CONVENTIONS real ports/error mapping/tree; ADR superseded notes.
- UI/UX QA (impeccable + unslop-anything): removed gradient text and gradient primary button,
  replaced the side-stripe error border with a full border, wrapped hover rules in
  `@media (hover: hover)`; product-row body uses flex+gap (no more glued SKU/name/stock);
  input placeholder contrast raised to AA (`--o-muted`).
- Service worker is now network-first for the shell (cache is the offline fallback, `CACHE`
  v2, fonts pre-cached) — a deploy is no longer masked by a stale cached `main.css`.
- `just pwa` clears stale `target/dx/orbe-api/release/web` + `dist` before bundling (mixed
  dev/release assets caused a wasm hydration crash).
- SSR leaked absolute filesystem paths for CSS and the PWA manifest (both 404 in the browser).
- Oversell returned 500 instead of 422 (V5 was only enforced by the database assertion).
- `DELETE` on a missing product returned 204 instead of 404.
- Deleting `Cargo.lock` re-resolved `surrealdb`'s beta dependencies and broke the build (lock is now authoritative).

### Security
- License changed from MIT to AGPL-3.0-only; hosted offering documented in `docs/legal/COMMERCIAL.md`.

## [0.2.0] — 2026-11-09

### Added
- Inventory CRUD: 7 REST routes + 7 Dioxus server functions.
- Stock movements with an append-only ledger.
- SurrealDB 3.2 adapter behind ports; schema applied at boot.

[Unreleased]: https://github.com/SethDevTeam/orbe/compare/main...develop
[0.2.0]: https://github.com/SethDevTeam/orbe/releases/tag/v0.2.0
