# Orbe — Business model

> Purpose: make the money explicit so product decisions can be judged against it.
> **No invented numbers.** Every figure is `[PENDIENTE]` until measured or decided.
> License context: [`docs/legal/COMMERCIAL.md`](docs/legal/COMMERCIAL.md) (AGPL-3.0-only).

## 1. What we sell

| | Free | Paid |
|---|---|---|
| **Orbe (code)** | Self-host, modify, redistribute under AGPL-3.0-only | — |
| **Orbe Cloud** | — | We host it: infrastructure, backups, upgrades, onboarding, support |
| **Commercial license** | — | Optional: on-prem / white-label without AGPL obligations (needs a CLA or single copyright holder) |

The monthly fee buys **operations**, not permission to run the software.

## 2. Who pays

- **Primary:** Colombian SMEs (tiendas, distributors, small warehouses) that want inventory control without hiring IT.
- **Secondary:** businesses that already have a system but want a modern, mobile-first front end.
- **Not our customer:** companies with an IT team that will self-host and never call us.

## 3. Value proposition (why they pay instead of self-hosting)

| Pain | What Orbe Cloud removes |
|---|---|
| "I don't have a server" | We run it |
| "I don't know how to install it" | Onboarding in under `[PENDIENTE: minutes]` |
| "What if the data is lost?" | Automated backups + restore |
| "It broke" | WhatsApp/chat support with a `[PENDIENTE: response time]` promise |
| "Updates?" | We upgrade; nothing to install |

If any row is not true, the price is not justified. These are the promises to keep honest.

## 4. Pricing (to define)

| Tier | Scope | Price (COP/month) | Notes |
|---|---|---|---|
| Semilla | 1 business, 1 user, core inventory | `[PENDIENTE]` | entry |
| Tienda | 1 business, `[PENDIENTE]` users, movements + alerts + CSV | `[PENDIENTE]` | target tier |
| Empresa | multi-user, audit log, priority support | `[PENDIENTE]` | upsell |
| On-prem | commercial license, customer infrastructure | `[PENDIENTE]` | only if demand appears |

Anchors to decide: local competitors' pricing, cost of a part-time bookkeeper, cost of stock loss from errors.

## 5. Unit economics (to measure)

| Item | Value |
|---|---|
| Hosting cost per tenant / month | `[PENDIENTE]` |
| Support minutes per tenant / month | `[PENDIENTE]` |
| Gross margin per tenant | `[PENDIENTE]` |
| CAC | `[PENDIENTE]` |
| Payback period | `[PENDIENTE]` |
| Monthly churn | `[PENDIENTE]` |
| Break-even tenant count | `[PENDIENTE]` |

Rules of thumb to respect: support must stay a small fraction of revenue; onboarding must be
near-instant; a tenant that needs custom features is a services business, not a product.

## 6. Cost structure

- Infrastructure: `[PENDIENTE]` (single-tenant container per customer vs shared cluster — decide in P4).
- Payments: transaction fees (Wompi/PSE/Stripe) `[PENDIENTE]`.
- Time: the founder's hours are the scarcest resource — every support hour is a product hour lost.

## 7. Risks

| Risk | Mitigation |
|---|---|
| Someone self-hosts the free version and never pays | Accept it — that is what open source means. Compete on operations, not on lock-in. |
| A competitor sells hosting of the unmodified code | Legal under AGPL. Defend with trademark + service quality. |
| AGPL obligations forgotten in the hosted UI (§13 source link) | Launch blocker, tracked as a task. |
| Data protection (Habeas Data, Ley 1581) | Privacy policy, consent, export and deletion — before the first customer. |
| Single founder, single product | The weekly deck and the CLI/docs keep the project legible if someone joins. |
| Dependency risk (SurrealDB beta line) | Pin + monitor + keep the port layer as an exit path. |

## 8. What would change this model

- If onboarding consistently takes longer than `[PENDIENTE]`, the product is not ready to sell.
- If support dominates the week, raise the price or narrow the tier.
- If nobody self-hosts, the AGPL choice costs nothing — keep it for trust, not for leverage.

## 9. Open questions for the PO

1. Price per tier and what the entry tier must include.
2. Do we sell on-prem/commercial licenses at all, or only hosting?
3. Support channel and response-time promise.
4. Billing provider (Stripe vs Wompi/PSE) and invoicing requirements (DIAN).
5. Do we host in Colombia or abroad? (latency, data-residency expectations)
