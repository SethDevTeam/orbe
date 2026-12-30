# Orbe — Design System

> Dark-first, arcane-modern, calm. One orb, one accent, one attention colour.
> **Canonical tokens: `crates/orbe-api/public/main.css`.** This file describes them; when
> they disagree, the CSS wins and this file is updated in the same commit.

## 1. Philosophy

Orbe is a **mission control** for a small business, not a spreadsheet with a skin.
Three rules drive every decision:

1. **Attention is the scarce resource.** The screen answers *what needs me now* — everything
   else is one gesture away.
2. **The orb is the interface.** It is present, it reacts, it explains. Copy and chrome are
   support; the orb is the character.
3. **Magic, not decoration.** Motion, light and glass exist to communicate state
   (thinking, working, needs you, done) — never to entertain.

Inspirations: **Guilty Spark** (present, helpful, slightly ominous), **Clippy** (small, friendly,
never in the way), **Sparky** from MTG Arena (a companion that reacts to what you do).

## 2. Palette

Base is near-black (`#0A0A0A`). Purple is the only brand hue; yellow ("stardust") is
reserved for *attention* and nothing else.

Shipped tokens (canonical: `crates/orbe-api/public/main.css`):

| Token | Value | Use |
|---|---|---|
| `--o-black` | `#0A0A0A` | page background |
| `--o-surface` | `#161616` | cards, panels |
| `--o-surface-2` | `#1E1E1E` | borders, raised surfaces |
| `--o-surface-alt` | `#1E1E1E` | inputs (alias of surface-2) |
| `--o-purple` | `#6B21A8` | primary actions, links |
| `--o-purple-light` | `#9333EA` | highlights, gradients, focus |
| `--o-purple-50` | `rgba(107,33,168,0.5)` | focus ring halo |
| `--o-teal` | `#2DD4BF` | accents, gradients |
| `--o-success` | `#22C55E` | success |
| `--o-danger` | `#EF4444` | errors, destructive |
| `--o-text` | `#F5F5F5` | body text |
| `--o-muted` | `#A3A3A3` | secondary text, labels |

Planned tokens (P1 — the orb and attention surfaces; **not in `main.css` yet**):

| Token | Value | Use |
|---|---|---|
| `--o-glass` | `rgba(255,255,255,0.06)` | crystal fill |
| `--o-glass-strong` | `rgba(255,255,255,0.12)` | crystal rim, hover |
| `--o-purple-deep` | `#4C1D95` | orb depth, gradients |
| `--o-stardust` | `#FDE68A` | **attention only** — needs you, pending decision |
| `--o-stardust-strong` | `#FACC15` | attention pulses, badges |

**Rule:** yellow never decorates. If something is yellow, it needs a decision.

## 3. Crystal material (planned — P1)

The orb and the glass panels share one material: **transparent crystal**.

| Layer | Implementation |
|---|---|
| Body | `backdrop-filter: blur(24px) saturate(140%)` over `--o-glass` |
| Refraction | a `conic-gradient` overlay at 8–12% opacity, slowly rotating |
| Rim light | `box-shadow: inset 0 1px 0 rgba(255,255,255,.28), inset 0 -1px 0 rgba(124,58,237,.25)` |
| Specular | a small radial highlight, top-left, 20–30% opacity |
| Depth | `--o-purple-deep` radial gradient at the bottom, 30% opacity |
| Fallback | solid `--o-surface` when `backdrop-filter` is unavailable |

Glass on glass muddies; use `--o-surface` for dense text blocks and reserve glass for the orb,
panels and overlays.

## 4. The orb 🔮 (implemented — P1 `ui/feedback.rs` + `.o-orb*` CSS)

The orb is a character with a state machine. It is never decorative.

| State | Look | Motion |
|---|---|---|
| **idle** | dim crystal, faint core | slow breathing (4 s), no particles |
| **listening** | core brightens, leans toward the input | 150 ms spring |
| **thinking** | inner swirl, sparse particles | continuous, low amplitude |
| **working** | orbiting particles = real progress | ring fills as steps complete |
| **needs you** | **stardust halo**, amber rim | gentle pulse, 2 s |
| **done** | teal flash, settles to idle | 400 ms, one soft chime |
| **error** | desaturates, red rim | slow dim, no bounce |

**Transformations** (used on the landing hero and on transitions):
move · expand · contract · illuminate · condense into a lens over content · split into droplets ·
re-fuse · fold · morph into a pill (nav) · cast light on nearby elements.
All motion runs on **springs**, so it can be interrupted and looks the same at any frame rate.

**Rules:** the orb never blocks the content; it yields (shrinks to a corner) when the user works.
Its size encodes urgency only through the halo, never through scale alone.

**Implementation (P1):** `core/feedback.rs` maps the harness task state deterministically to
`OrbState` (feeling + activity + message + progress flag). `ui/feedback.rs` renders the orb as
a **floating character over the app** (Clippy-style, fixed overlay, `pointer-events: none` on
the root, interactive bubble + handle only):

- **Shader:** a WebGL fragment shader (`#o-orb-shader`, noise/flow, purple→teal→stardust,
  constant slow drift, subtle) inside the 64 px bubble; CSS gradient fallback if WebGL is
  unavailable; frozen frame under `prefers-reduced-motion`.
- **Own identity:** own font `--o-font-orb` = **Chakra Petch** (OFL, self-hosted), own glassy
  dark popup (`.o-orb-popup`) with arrow, headline, steps and meta — deliberately distinct
  from the underlying UI. Clicking the orb toggles its popup; an outside click closes it.
- **Sound + haptics on by default** (no toggle): short Web Audio tones by state
  (660 Hz neutral, 880 Hz `Listo`, 440 Hz `Necesita tu decisión`) and `navigator.vibrate`
  (15 ms, 30 ms for decisions), unlocked on the first pointer gesture.
- **Birth from the brand:** the topbar `Orbe` uses **Poppins** (`--o-font-brand`); its `O` is
  a perfect circle with a purple/stardust glow. On launch/call the orb starts at the `O`
  center, the letter gets `.is-away` (opacity 0, slight blur/rotate) for ≤ 5 s and returns
  subtly while the orb glides to its resting spot.
- **Drag physics (BubbleStatus-inspired):** pointer drag with 4 px threshold, inertia with
  friction 0.92, edge bounce restitution 0.35, edge snap 24 px; a click (< 6 px, < 300 ms)
  opens the popup; a drop only repositions. A strong flick (> 1600 px/s) whose trajectory
  **leaves the viewport** hides the orb (`flyOut`); it never hides while still on screen.
- **Hold to listen:** holding > 450 ms starts a listening popup (`.o-orb-listen`) with a
  pulsing mic (`.o-orb-mic`) and live transcript; release stops the recorder and posts the
  clip to `/api/v1/assistant/transcribe` (local Hex dictation).
- **Hide streak (`core/orb.rs`):** 1st hide returns slowly in **6 s** (< 10 s); 2nd hide
  stays hidden **36 s** (6 s + 30 s extra; the streak survives auto-returns); 3rd+ hide is
  **locked** — it only returns on an explicit call (`Llamar al orbe` handle) or a
  focus/app-reopen after **≥ 60 s**. A slow return animation (~1.8 s) glides it back to the
  default corner. Streak persists in `localStorage` (`orbe.orb`).
- **Opacity:** the orb rests at **80 %** opacity when idle and snaps to **100 %** quickly
  (~110 ms) on hover, focus, click/active, drag (`.dragging`) or while its popup is open; the
  landing orb follows the same rule (80 % idle, 100 % while scrolling/active/resolved).
- `aria-live` message always announced (`#o-orb-live`).

## 5. Typography

Four families, one job each (all self-hosted in `public/fonts/`, `font-display: swap`,
latin + latin-ext; licenses in `public/fonts/`):

| Token | Family | Source / license | Used for |
|---|---|---|---|
| `--o-font-display` | DM Sans (fallback `system-ui`) | Google Fonts, OFL | headings, brand, buttons, stepper signs |
| `--o-font-body` | **Atkinson Hyperlegible** | Braille Institute, OFL | short relevant data, user input (`input`, search, reason), labels, TLDR headline |
| `--o-font-data` | **Iosvmata** | N-R-K/Iosvmata, OFL (Iosevka-derived) | figures with `tabular-nums`: stock, prices, quantities, SKUs, keypad, codes |
| `--o-font-condensed` | **Pragmasevka** | shytikov/pragmasevka, OFL (Iosevka-derived) | dense structure: tables, product lists/descriptions, card meta, badges, TLDR steps/evidence, scroll hints |
| `--o-font-orb` | **Chakra Petch** | Google Fonts (OFL) | the orb's own identity: floating character popups, call handle |
| `--o-font-brand` | **Poppins** | Google Fonts (OFL) | the `Orbe` wordmark / brand `O` (perfect circle the orb is born from) |

Rules: never set prose or long descriptions in the data face; never set numeric columns in
the body face (use `tabular-nums` data). `--o-font-mono` is an alias of `--o-font-data`.
Weights: 400 regular, 700 bold. Scale stays fluid with no more than three sizes per screen.

## 6. Spacing & layout

- 4 px base grid: 4, 8, 12, 16, 24, 32, 48, 64.
- **Viewport-first shell:** `.o-shell` is `height: 100dvh; display: flex; flex-direction: column;
  overflow: hidden` with a fluid max width (`min(100%, 960px)`, 1040 px ≥ 1100 px). The
  `.o-main` region is the single page scroll container (`flex: 1; min-height: 0; overflow-y:
  auto`); padding uses `clamp(10px, 2.4vw, 24px)`, cards 16 px padding (12 px ≤ 640 px), 12 px radius.
- **Responsive breakpoints:** ≤ 640 px compacts the topbar/nav, stacks the stock form
  full-width, shrinks kind pills and the keypad (`width ≤ 228px`), and removes inner list
  scrolling so there is only one scroll surface; ≥ 1100 px widens the shell.
- **Scroll affordance is mandatory** whenever content can hide: the shell shows a fixed pill
  `↕ Hay más contenido — desliza` while `.o-main` can scroll further; scrollable product lists
  (`o-scroll-wrap[data-more="true"]`) show a bottom gradient fade. Signals are reactive
  (scroll, resize, mutation, input) and disappear at the end of the content.
- Primary actions live in the thumb zone; the orb sits top-centre on mobile, top-right on desktop.

## 7. Component tokens

Plain CSS classes, no utility soup (C10).

**Shipped** (defined in `main.css`; inventory MVP):

| Token | Role |
|---|---|
| `o-shell` / `o-main` | page frame |
| `o-topbar` / `o-topbar__title` / `o-nav` / `o-nav__link` | app bar + navigation |
| `o-card` / `o-card--row` / `o-card__head` / `o-card__title` / `o-card__body` / `o-card__meta` | surfaces |
| `o-list` | list reset |
| `o-form` / `o-form--inline` | forms |
| `o-btn` / `o-btn--primary` | actions (min 44 px touch target) |
| `o-error` | inline, contextual error |

**Shipped in P1** (in addition): `o-orb-float`/`o-orb*`/`o-orb-popup*`/`o-orb-call`, `o-tldr*`, `o-step`/`o-step__btn`/`o-step__value`/`is-editing`,
`o-keypad*`, `o-scroll-wrap`, `o-page-scroll-hint`, `o-context*`, `o-decision*`, `o-badge*`,
`o-alert-*`, `o-detail__*`, `o-receipt`, `o-btn--ghost`.

**Planned** (do not assume these classes exist yet):

| Token | Role |
|---|---|
| `o-attention` / `o-attention__item` | the "needs you" list (currently `o-alert-row` inside Home cards) |
| `o-module` | frame for a module's screens (inventory today) |
| `o-progress` | task progress (steps, not spinners; orb ring covers the in-flight case) |
| `o-toast` | transient confirmation, auto-dismiss |

## 8. Feedback channels

Progress must be **real** and **multimodal** — never a spinner.

| Channel | Use | Rules |
|---|---|---|
| **Visual** | orb state + progress ring + step list | always on; the source of truth |
| **Audio** | soft tones: confirm, done, needs-you | WebAudio, ≤ 200 ms, never harsh; **off by default** until the user opts in |
| **Haptic** | `navigator.vibrate`: 10 ms confirm, 2×20 ms done, 3 pulses needs-you | mobile only; respects OS settings |
| **Text** | `aria-live="polite"` announcements for task state changes | required |

## 9. Motion

| Duration | Use |
|---|---|
| 150 ms | micro-interactions |
| 250 ms | standard transitions |
| 400 ms | page / orb transitions |

Easing: standard `cubic-bezier(0.4, 0, 0.2, 1)`; orb uses springs.
Patterns: card entry stagger 50 ms · decision sheet scale 0.95 → 1 + fade · orb state changes
interruptible. `prefers-reduced-motion` disables orbit, swirl and pulses — state is then
communicated by colour and text only.

## 10. Iconography

Lucide, outline only, 24 px default, consistent stroke. No filled variants. No emoji in the UI
chrome — the orb is the only character.

## 11. Accessibility

- WCAG 2.1 AA minimum; text contrast ≥ 4.5:1 (muted text ≥ 4.5:1 on `--o-bg`).
- Touch targets ≥ 44 px; focus rings visible (2 px purple, 2 px offset).
- Never convey state by colour alone: needs-you = stardust **+** label **+** haptic.
- Respect `prefers-reduced-motion`, `prefers-reduced-transparency` and `prefers-contrast`.
- Every task state change is announced to screen readers.

## 12. CSS variables

All tokens ship as CSS variables in `crates/orbe-api/public/main.css` (§2 lists the values).
Components consume variables only — no raw hex in components.

```css
/* canonical — copy of :root in crates/orbe-api/public/main.css */
:root {
  --o-purple: #6B21A8;
  --o-purple-light: #9333EA;
  --o-purple-50: rgba(107, 33, 168, 0.5);
  --o-black: #0A0A0A;
  --o-teal: #2DD4BF;
  --o-surface: #161616;
  --o-surface-2: #1E1E1E;
  --o-surface-alt: #1E1E1E;
  --o-text: #F5F5F5;
  --o-muted: #A3A3A3;
  --o-danger: #EF4444;
  --o-success: #22C55E;

  --o-radius: 12px;  --o-radius-sm: 8px;
  --o-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
  --o-space: 16px;   --o-space-sm: 8px;  --o-space-lg: 24px;
  --o-dur-fast: 150ms; --o-dur: 250ms; --o-dur-slow: 400ms;
  --o-ease: cubic-bezier(0.2, 0.7, 0.2, 1);
  --o-font-display: "DM Sans", system-ui, -apple-system, sans-serif;
  --o-font-body: "Atkinson Hyperlegible", system-ui, -apple-system, sans-serif;
  --o-font-mono: "JetBrains Mono", ui-monospace, "SF Mono", Menlo, monospace;
}
```

Atkinson Hyperlegible ships self-hosted (`public/fonts/*.woff2`, `OFL.txt`); body and form
controls use `--o-font-body`, headings keep `--o-font-display`, numbers use `--o-font-mono`.

## 13. Landing hero — the orb guides the page

On the landing page the orb is the protagonist: it **moves, expands, illuminates, splits,
re-fuses and folds** as the visitor scrolls, and it lights the section it is talking about.
Rules: one orb, always visible; it never covers text; it reduces to `idle` at rest; every
transformation is tied to content (never a loop for its own sake).
