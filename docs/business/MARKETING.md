# Orbe — Marketing

> Companion to `docs/business/BUSINESS.md` and `docs/business/COMPETITION.md`. How we tell the story, to whom, and with
> what. Keep it small: one message, one demo, one weekly ritual.

## 1. One sentence

**Orbe es el centro de control de tu negocio** — un orbe 🔮 que te dice qué necesita tu
atención y lo resuelve contigo, en lugar de un sistema con cien formularios.

Para quien necesita más detalle: _CRM de inventario para pymes colombianas, rápido, en la
nube o en tu propia máquina, con un asistente que de verdad opera tu negocio._

## 2. Audience and message

| Audience | What they care about | Message |
|---|---|---|
| Dueño de tienda / distribuidor pequeño | "no perder plata por errores de stock" | *Mira qué necesita tu atención y resuélvelo en segundos.* |
| Contador / administrador | datos limpios, exportables | *Inventario ordenado, duplicados detectados, CSV cuando lo necesites.* |
| PO (Andrés) | progreso tangible | weekly deck: shipped / numbers / next / asks |
| Diseño (David) | el orbe y el flujo | annotated screenshots, one decision per screen |
| Devs / agentes | CLI, docs, licencia | *todo lo que hace la UI lo hace el CLI, con `--json`.* |

## 3. The demo is the pitch

The single most valuable asset is a **30-second interactive demo** of the attention list:

1. El orbe muestra "3 cosas necesitan tu atención".
2. Abres un paquete de decisión: *"El SKU A001 y A001-2 parecen el mismo producto."*
3. Aprobas con un toque → el orbe se pone verde, suena suave, vibra.
4. La memoria del asistente ya sabe cómo decides.

This demo lives in three places, one source: the landing page, the weekly deck, and the
product itself (`site/` reuses the same static demo).

## 4. Channels (ranked by effort → return)

| Channel | Effort | Use |
|---|---|---|
| **Landing + demo** (`site/`, Cloudflare Pages) | low | always the link you send |
| **Weekly deck to PO/design** | low | alignment, decisions |
| **WhatsApp / chat with the first clients** | low | onboarding + support = the funnel |
| **GitHub repo** (public, AGPL, good README) | low | devs and agents find us |
| **Short vertical videos** (30 s, Spanish) | medium | "antes lo hacías en Excel…" |
| **Accountant partnerships** | high | later, once DIAN matters |
| Paid ads | high cost | **not now** |

## 5. Pricing anchor (to fill with the PO)

- Anchor against: cost of a mistake in stock, hours spent in Excel, a part-time bookkeeper.
- Free = self-host. Paid = hosted, with onboarding, backups and support.
- Numbers: see `[PENDIENTE]` in `docs/business/BUSINESS.md`.

## 6. Weekly ritual (Friday, 10 min to produce)

`just weekly` produces a 5-slide typst PDF:

1. **Qué salió** (del `CHANGELOG.md`, en lenguaje simple).
2. **Prueba viva** (capturas de la app corriendo).
3. **Números** (tests verdes, smoke, tamaño del bundle, tiempo a primer valor).
4. **Qué sigue** (top 3 del tracker).
5. **Qué necesito** (decisiones del PO o de diseño).

Sent as PDF + a `share` link. No meeting unless there is an ask.

## 7. Launch checklist (when the MVP is real)

- [ ] Landing page with the orb hero + demo, EN/ES.
- [ ] A real customer using it for a week (even for free) with their data.
- [ ] A 30-second video of the demo.
- [ ] Pricing page consistent with `docs/business/BUSINESS.md`.
- [ ] `CHANGELOG.md` v0.3.0 release notes.
- [ ] Support channel defined (WhatsApp number / email).

## 8. Growth ideas worth testing (cheap, reversible)

- **"Trae tu Excel"**: import an existing spreadsheet in the demo, show the cleaned inventory instantly.
- **Before/after screenshots**: Excel mess → Orbe attention list.
- **Open-source credibility**: publish the AGPL repo and an architecture post.
- **Agent angle**: publish `orbe` CLI usage so AI agent users can operate it.
- **Local**: Medellín/Bogotá dev meetups and accountant groups when there is something to show.

## 9. What not to do

- No paid ads before a working demo.
- No Slack/Discord channel nobody uses.
- No feature comparison matrix we cannot win.
- No English-only marketing: the customer speaks Spanish.
