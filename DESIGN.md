# Orbe — Design System

> Dark-first, arcane-modern, calm. One orb, one accent, one attention colour.
> Source of truth for tokens: `crates/orbe-api/public/main.css`. Keep the two in sync.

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

Base is **eigengrau** (`#16161D`) — the colour the eye sees in darkness. Purple is the only
brand hue; yellow ("stardust") is reserved for *attention* and nothing else.

| Token | Value | Use |
|---|---|---|
| `--o-bg` | `#16161D` | page background (eigengrau) |
| `--o-surface` | `#1C1C26` | cards, panels |
| `--o-surface-2` | `#24242F` | raised surfaces, borders |
| `--o-glass` | `rgba(255,255,255,0.06)` | crystal fill |
| `--o-glass-strong` | `rgba(255,255,255,0.12)` | crystal rim, hover |
| `--o-purple` | `#7C3AED` | primary actions, links, focus |
| `--o-purple-light` | `#A855F7` | highlights, orb core |
| `--o-purple-deep` | `#4C1D95` | orb depth, gradients |
| `--o-stardust` | `#FDE68A` | **attention only** — needs you, pending decision |
| `--o-stardust-strong` | `#FACC15` | attention pulses, badges |
| `--o-teal` | `#2DD4BF` | success, completed |
| `--o-danger` | `#F87171` | errors, destructive |
| `--o-text` | `#E8E8F0` | body text |
| `--o-muted` | `#9A9AB0` | secondary text, labels |

**Rule:** yellow never decorates. If something is yellow, it needs a decision.

## 3. Crystal material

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

## 4. The orb 🔮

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

## 5. Typography

- **Display / body:** DM Sans (geometric, modern).
- **Data:** JetBrains Mono with `tabular-nums` for stock, prices, quantities, SKUs, durations.
- Scale: fluid; bold weights for hierarchy; no more than three sizes per screen.

## 6. Spacing & layout

- 4 px base grid: 4, 8, 12, 16, 24, 32, 48, 64.
- Mobile-first, max-width 720 px for content; cards 16 px padding, 12 px radius.
- Primary actions live in the thumb zone; the orb sits top-centre on mobile, top-right on desktop.

## 7. Component tokens

Plain CSS classes, no utility soup (C10).

| Token | Role |
|---|---|
| `o-shell` | page frame |
| `o-topbar` / `o-topbar__title` / `o-nav` / `o-nav__link` | app bar + navigation |
| `o-orb` | the crystal ball (state classes: `is-idle`, `is-listening`, `is-thinking`, `is-working`, `is-needs-you`, `is-done`, `is-error`) |
| `o-attention` / `o-attention__item` | the "needs you" list |
| `o-decision` | a decision package: question, impact, evidence, recommendation, risk, actions |
| `o-card` / `o-card--row` / `o-card__head` / `o-card__title` / `o-card__body` / `o-card__meta` | surfaces |
| `o-module` | frame for a module's screens (inventory today) |
| `o-form` / `o-form--inline` | forms |
| `o-btn` / `o-btn--primary` / `o-btn--ghost` | actions (min 44 px touch target) |
| `o-badge` / `o-badge--ok` / `o-badge--low` / `o-badge--stardust` | status pills |
| `o-progress` | task progress (steps, not spinners) |
| `o-toast` | transient confirmation, auto-dismiss |
| `o-error` | inline, contextual, with a retry action |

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
:root {
  --o-bg: #16161D;            /* eigengrau */
  --o-surface: #1C1C26;
  --o-surface-2: #24242F;
  --o-glass: rgba(255,255,255,.06);
  --o-glass-strong: rgba(255,255,255,.12);
  --o-purple: #7C3AED;
  --o-purple-light: #A855F7;
  --o-purple-deep: #4C1D95;
  --o-stardust: #FDE68A;      /* attention only */
  --o-stardust-strong: #FACC15;
  --o-teal: #2DD4BF;
  --o-danger: #F87171;
  --o-text: #E8E8F0;
  --o-muted: #9A9AB0;

  --o-radius: 12px;  --o-radius-sm: 8px;
  --o-shadow: 0 8px 24px rgba(0,0,0,.45);
  --o-space: 16px;   --o-space-sm: 8px;  --o-space-lg: 24px;
  --o-dur-fast: 150ms; --o-dur: 250ms; --o-dur-slow: 400ms;
  --o-ease: cubic-bezier(.4,0,.2,1);
  --o-font-display: "DM Sans", system-ui, sans-serif;
  --o-font-mono: "JetBrains Mono", ui-monospace, monospace;
}
```

## 13. Landing hero — the orb guides the page

On the landing page the orb is the protagonist: it **moves, expands, illuminates, splits,
re-fuses and folds** as the visitor scrolls, and it lights the section it is talking about.
Rules: one orb, always visible; it never covers text; it reduces to `idle` at rest; every
transformation is tied to content (never a loop for its own sake).
