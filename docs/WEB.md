# Web

The web surface is a Dioxus fullstack app: SSR on the server, WASM hydration in the browser,
`#[server]` functions as the only data path (SPEC V7).

## Run it

```bash
just dev          # dx serve — hot reload, http://localhost:8080
just pwa          # release bundle (wasm + manifest + icons + sw.js)
just wasm-size    # release wasm vs the 500 KB gzip budget
```

`cargo run` (`just run`) starts the server **without** the dev client bundle; use it for API work.
The dev loop that serves a matching client bundle is `dx serve`.

## What must be true for the page to work

- `public/main.css`, `public/manifest.json`, `public/sw.js` and the icons are served from the
  **web root** (`/main.css`, …). In SSR, `asset!()` leaks an absolute filesystem path into the
  HTML — use root-relative paths in RSX (this was a real bug: CSS and the manifest 404'd).
- `document::Title` sets the page title; the dev `index.html` is written by the server when the
  CLI's bundle has none next to the binary.
- The service worker (`public/sw.js`) is **network-first** for the shell with the cache as
  offline fallback (deploys are never masked by a stale cache) and **never** caches `/api/*`
  — a CRM must not show stale stock. Bump `CACHE` when the pre-cached shell list changes.

## Budgets

| Budget | Value | Checked by |
|---|---|---|
| WASM (release, gzip) | ≤ 500 KB | `scripts/wasm-size.sh` in `just ci-full` |
| First paint | < 1 s on a mid phone | manual for now |

## Accessibility

WCAG 2.1 AA, 44 px touch targets, visible focus rings, `prefers-reduced-motion` respected,
state never conveyed by colour alone. See `docs/DESIGN.md` §11.
