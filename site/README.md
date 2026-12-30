# Orbe — landing (`site/`)

Static landing page for Orbe (P3): the orb guides the page. No framework, no build
step, no trackers, no external requests.

| File | Role |
|---|---|
| `index.html` | Content: hero orb + one phrase, interactive attention demo, three questions, modules, pricing/CTA, ES/EN toggle |
| `styles.css` | Tokens mirror `crates/orbe-api/public/main.css`; responsive; `prefers-reduced-motion` |
| `demo.js` | Reusable "needs your attention" demo (`initAttentionDemo(root)`) — same module for the weekly deck |
| `app.js` | ES/EN copy dictionary, orb scroll guide, wires the demo |
| `fonts/` | Self-hosted OFL fonts (Poppins, Atkinson Hyperlegible) copied from the app |

## Preview locally

```bash
cd site && python3 -m http.server 4173
# http://localhost:4173
```

(Temporary: to preview through the app server, copy the folder into the served
`public/site/` path; the landing ships on Cloudflare Pages from this folder.)

## Deploy (Cloudflare Pages)

- Root directory: `site`
- Build command: *(none — static)*
- Output directory: `.` (or `site`)
- Deploy on pushes to `main` (pending credentials).

## Demo reuse

`site/demo.js` exports `initAttentionDemo(root)`. Any page with the same markup
(`#attention-list`, `#attention-count`, `#decision-hint`, `#decision-body`,
`#memory-count`, `#demo-reset`) gets the deterministic demo; resolving emits
`window` event `orbe:resolved` (`{ choice, remaining }`) for the deck/orb.
