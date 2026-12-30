# Orbe — UX

> Flows, states, interaction and copy. **Thin seed** created in P0.5; filled in P1.
> Visual tokens/material/motion/feedback live in `docs/DESIGN.md` (CSS canonical:
> `crates/orbe-api/public/main.css`). Normative product contract: `SPEC.md`.

## 1. Principles

- **TLDR first.** Every answer starts with one line (result + next action); detail expands.
- **Attention is the scarce resource.** Show what needs the user; everything else is one step away.
- **Confirm before mutating; undo after.** No silent writes; no auto-corrections.
- **Deterministic states.** The harness computes task state — never a model (SPEC C20).
- **Fast, tactile, calm.** Nequi/Nu/WhatsApp speed; no spinners without real progress.

## 2. Language and tone

- UI copy: **Spanish** (Colombian, informal "tú", no anglicisms where a natural word exists).
  Code, identifiers, API and CLI flags stay English.
- Short verbs, sentence case, no exclamation marks. Errors say what happened and what to do
  next (`No se pudo guardar. Reintenta.`).
- Numbers/quantities/prices/SKUs render in `--o-font-data` (Iosvmata) with `tabular-nums`;
  lists, tables, descriptions and meta use `--o-font-condensed` (Pragmasevka); short relevant
  data and user input keep hyperlegible `--o-font-body` (Atkinson) (DESIGN §5).
- English UI is a later locale; the structural parity rule applies when it lands.

## 3. Information architecture

| Route | Screen | State |
|---|---|---|
| `/` | Home (mission control): attention, decision packages, decision memory, orb + TLDR | **shipped** |
| `/inventory` | Product list + search + low-stock alerts + orb/TLDR + inline stock adjust (harness receipt + Deshacer) | **shipped** |
| `/inventory/new` | New product form (with category/supplier selects) | **shipped** |
| `/inventory/{id}` | Product detail / movements | **shipped** |
| `/login` | Minimal test auth (`ORBE_PASSWORD`, default `123`) | **shipped** |

Nav: `Inicio · Inventario · Nuevo · Entrar` (topbar links). Mobile-first, fluid shell up to
960 px (1040 px ≥ 1100 px); the topbar stays fixed and `.o-main` is the scroll region.

### Auth (test-grade, P1)
- Every `/api/*` call except `/api/v1/auth/*` needs a session cookie (`orbe_session`, HttpOnly,
  SameSite=Lax, in-memory) or the `x-orbe-password` header (CLI/smoke).
- Unauthenticated HTML page requests (`GET /`, `/inventory`, `/inventory/{id}`, `/inventory/new`)
  redirect `303 → /login`; only `/login` and static/PWA assets are public, so a shared link
  lands on the login form instead of surfacing server-function 401 errors. API calls keep
  returning JSON `401`.
- `/login` posts the password to `/api/v1/auth/login` and redirects to `/`; wrong password shows
  `Contraseña incorrecta`. `POST /api/v1/auth/logout` revokes the session. `ORBE_PASSWORD`
  overrides the default `123`; sessions die on restart. Not a production auth system.

### Responsive / scroll signals
- Shell fills `100dvh`: topbar fixed, **`.o-main` is the only scroll surface in every view**
  — the product list never scrolls on its own (no nested/double scroll at any width). The
  fixed pill `↕ Hay más contenido — desliza` appears whenever `.o-main` has hidden content
  below. ≤ 640 px uses full-width stock forms.
- No component may be clipped silently: if it can hide, it signals it.

### Product images
- Each product row has a small inline thumbnail (**placeholder initial** when no image);
  clicking it opens the lightbox immediately, click outside (or `Cerrar ×`) closes it, with
  `−`/`+` zoom (1×–5×), a zoom readout and an **Original** button.
- The list loads the tiny webp thumbnail (`/image/thumb`); the lightbox loads the optimized
  JPEG (`/image/zoom`, guaranteed **≤ 1 MB**); the preserved original
  (`/image/original`) is only requested when the user presses **Original**.
- Detail page: **Subir imagen** validates the file, optimizes server-side (ImageMagick) and
  reports the resulting sizes (thumb / XL / original).

### Proactive help (orb)
- The orb occasionally reviews the app state via the decision model and asks **one** help
  question when a known pattern holds (low stock, dirty proposals, pending decision, empty or
  large inventory). Options are at most three and ordered **left→right**: negative / most
  substantial change on the left, neutral wildcard in the middle, positive / idempotent on
  the right. A 90 s cooldown (server) plus the client loop (45 s) prevents saturating the
  user's decision capacity; answering records the choice in decision memory.

### Pagination and keyboard navigation
- The product list loads in **batches of 5** with clear prev/next controls; switching a page is
  immediate. Rows are compacted to one tight line so a full page fits without scrolling.
- Lists/tables are fully **keyboard-navigable**: a row selection is maintained and moved with
  arrows or vim `j`/`k` (`Home`/`End` jump to first/last), `h`/`l` change the page, and `Enter`
  opens the selected row. Answering a help question also **guides** you to the thing it refers
  to — the app scrolls to that row/control (if hidden) and blinks a soft glow that fades within
  3 s. Navigation is disabled while typing or while an overlay (orb/keypad/lightbox) is open,
  and ignores modifier combos, so keys never collide.

## 4. Flows (inventory)

### Create product — `/inventory/new`
1. User fills `sku, name, price_cents, stock, min_stock` (+ optional `category` / `supplier`
   selects fed by `/api/categories` and `/api/suppliers`) and submits.
2. Pending state stays on the form; the button is disabled while in flight.
3. Success → product appears on `/inventory`. Failure → inline `.o-error` with the reason
   (422 validation, 409 duplicate SKU).

### Low-stock alerts and detail
- `/inventory` shows an attention card (`Atención · stock bajo`) when any product has
  `stock <= min_stock`; each alert links to `/inventory/{id}`. The card is stardust
  (attention only) and the same condition adds a `Stock bajo` badge on the row.
- `/inventory/{id}` shows product fields (category, supplier, price, stock, min) plus the
  movement log (`GET /api/products/{id}/movements`).

### Adjust stock — inline in each product row
1. `kind (in/out/adjust) · qty · reason` → `Aplicar`.
2. **Qty stepper** has **three distinct zones** (`−` | value | `+`):
   - Tap/click **`−`** → subtract 1; **`+`** → add 1.
   - Tap/click the **value itself** → the field becomes the edited value (`is-editing`
     highlight) and the compact keypad popover (`0-9`, `000`, `⌫`, Cancelar/Aplicar, ~244 px,
     38 px keys) opens **anchored to that field** — below it when there is room, flipped
     **above** it when the field is near the bottom edge; it adapts on resize/scroll. The
     popup is a transformation of the field: digits update the field value live and no
     duplicate display exists inside the popup. Cancelar restores the previous magnitude;
     Aplicar closes keeping the typed value + current kind/sign. **No hold gesture**.
   - The field is bounded: magnitude `1..=999_999`, never `0`, never a raw negative input.
   - Crossing zero flips `In` ↔ `Out` (and vice-versa) and **shakes the kind control**
     (`o-kind.is-shaking`, 350 ms) so the flip is felt, not just seen; `Adjust` keeps its
     signed value and never flips.
   - Kind radios (`In/Out/Adjust`) stay available for direct selection.
3. Guard: negative result is rejected before touching the DB (V5) → inline error, no movement.
4. Success → stock value refreshes and a movement is recorded (V4).

### Delete product
- Planned in UI; REST `DELETE` exists (404 when missing, B4). Destructive actions need
  explicit confirmation (SPEC C19) + undo in the assistant flow.

### Search
- Search box above the list filters SKU, name and category slug (case-insensitive), live on
  input, server-side via `GET /api/products?q=...`; empty query returns everything.

## 5. State matrix (every screen)

| State | Presentation |
|---|---|
| Empty | one sentence + primary action (`Sin productos.` + `+ Nuevo`) |
| Loading | short label (`Cargando…`); never an endless spinner — progress must be real |
| Error | `.o-error` inline, contextual, with retry; REST status mirrored (404/409/422) |
| Success | content updates in place; transient confirmation via toast (planned) |
| Offline | PWA shell renders; API calls fail with an offline message + retry; `/api/*` is never cached |

## 6. Accessibility and input

- WCAG 2.1 AA; contrast ≥ 4.5:1; touch targets ≥ 44 px (DESIGN §11).
- Visible focus rings (`:focus-visible`, 2 px `--o-purple-light`, offset 2).
- Full keyboard operation: every action reachable by Tab/Enter; focus order follows reading order.
- Stepper halves are real `<button>`s (`aria-label` Restar/Sumar), value is `aria-live="polite"`;
  the keypad is a `role="dialog" aria-modal="true"` with a labelled display.
- State never conveyed by colour alone: text label + colour (+ haptic/aria-live in P1).
- `prefers-reduced-motion` disables transitions/animations.
- `aria-live="polite"` announces task state changes (P1).

## 7. PWA / offline

- Service worker caches the shell; `/api/*` bypasses cache — a CRM never shows stale stock.
- Manifest + icons shipped (`public/manifest.json`, `icon-{192,512}.svg`).
- Install prompt is not forced; the app works in the browser.

## 8. TLDR response contract (P1)

Order is fixed:
1. **TLDR** — 1 line: result + next action.
2. **Steps / evidence** — what was done or checked, expandable.
3. **Visual level** — orb state / highlight of the suggested control (Guide mode).

Confirmation before writes; undo + audit after. Cost and latency per task are visible.

## 9. Orb personality (P1)

- The orb is the character (DESIGN §4): resting mood calm, never hostile.
- Vocabulary (from `visi`, D17): feelings `calm · warm · curious · unsure · delighted ·
  startled · angry · deflated · docile · disdainful · neutral`; activities `idle · listening ·
  thinking · speaking · working`; gaze toward the suggested control; motion `hold/over/settle`.
- **Born from the "O":** the brand `Orbe` uses the round Poppins face (the `O` is a perfect
  circle); on launch (or explicit call) the orb emerges from the brand `O`, which fades away
  for ≤ 5 s and returns subtly. `Llamar al orbe` re-summons it the same way.
- **Floating character:** the orb sits over the whole app (fixed, Clippy-style) with its own
  font (Chakra Petch), WebGL flow shader and glassy popup; clicking opens its dialog with the
  current TLDR/help. Dragging moves/repositions it with inertia and bounce and **never hides
  it**; it only disappears when a strong flick (> 1600 px/s) carries it **off screen**.
  Sounds and haptics are **on by default** (no toggle).
- **Hold to listen:** holding the orb (> 450 ms) opens a listening popup with a pulsing
  microphone icon; the popup fills with the local transcript (Hex, on-device) and fills the
  focused input if there was one. Releasing the orb ends the recording and transcribes.
- **Hide streak:** hidden once → returns slowly in 6 s; hidden again → 36 s (streak persists
  across auto-returns); hidden a third time → stays hidden until the `Llamar al orbe` handle
  is clicked or the window regains focus/app reopen after 60 s. Explicit call resets the
  streak; the streak is stored in `localStorage` (`orbe.orb`).
- **Guide mode** highlights the suggested control; it never blocks or clicks.
- **Context indicator:** when the orb reads app state (route, visible entities, selection,
  form, recent events, DOM/a11y), a visible indicator + privacy line says what it read;
  visual capture is opt-in (SPEC D14).

## 10. Decision packages (P1)

A decision package answers: question, impact, evidence for each option, recommendation,
risk, actions. Approve / reject / defer; the choice is stored in decision memory.

## 11. Task states (P1)

`Trabajando · Verificando · Listo · Necesita tu decisión` — computed by the harness from
task events, announced via `aria-live`, shown by orb state + step list.

## 12. Dirty-data confirmation + undo (P1)

Detected anomalies (duplicate, near-duplicate, typo, mixed unit, absurd price) are
**proposals**: side-by-side current vs proposed, provenance per fact, confirm/ignore; never
auto-corrected (SPEC C23, V14). Every applied change has an undo handle.

## 12b. Mobile QoL (P4 polish)

- **Inputs on open:** opening the virtual keyboard replaces the current value — numeric fields
  clear (first digit wins: `1` → type `5` = `5`), text fields select-all; the quantity keypad
  opens empty (the first digit replaces the previous qty; Cancel restores it).
- **Event bus + automatic context:** a tiny `window.OrbeBus` (`on/off/emit`) spans the app.
  D14 context capture is triggered by route changes (history wrappers + popstate), search input,
  field focus and product row selection, debounced 280 ms and deduplicated; there is **no**
  "Leer contexto" button and no polling/game-loop. The shell only shows the privacy line.
- **Product rows:** name button opens a details popup (category/supplier/stock/price + link to
  detail) — category/supplier pills are no longer shown in the row. Stock is one compact colored
  pill (`▣ n`: amber = low, teal = ok) whose hover/tap shows "Stock bajo/ok · n / mín m".
  Reason/detail is a chip truncated to 20 chars that opens an enlarged input popup; portrait
  rows wrap identity above controls so the product name stays readable.
- **New product:** price auto-formats Spanish/Colombian style (`3.500`, stored as `350000`
  cents) while typing; ghost labels with a clear section symbol sit left of each input
  (`# SKU`, `Aa Nombre`, `$ Precio`, `▣ Stock`, `⚠ Mín.`, `◈ Categoría`, `⌂ Proveedor`);
  stock and minimum share one row; category/supplier use a picker: tap opens the option list,
  press-hold-drag cycles options and release selects.

## 13. Onboarding and TUI

- Onboarding: terminal deck (`docs/decks/onboarding/onboarding.{en,es}.md`) for devs; in-app
  first-run explains the three questions and the orb in ≤ 3 lines.
- TUI (P2): `orbe tui` — keyboard-first, fuzzy filter, preview, batch actions, command
  palette; same contract as UI/API/CLI. Keys: `j/k`/arrows move, `g/G` top/bottom, `/`
  fuzzy filter (Enter apply, Esc clear), `space` mark for batch, `a` adjust selection
  (kind `in|out|adjust` → qty → dry-run preview → `y` confirm / `n` cancel), `:` command
  palette (`products`, `alerts`, `dirty`, `tasks`, `context`, adjust/select/clear/refresh/
  quit), `r` reload, `?` help, `q` quit. Low-stock rows amber with `!`; inactive rows stay
  quiet. Errors surface in the status line, never crash the loop.

## 14. Lessons borrowed from Clatri (D18/D19)

TLDR answers, confirm before registering, provenance, transparent costs (no surprise credits),
Android parity and performance tested on a real device, visible human support.
