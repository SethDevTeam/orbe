# Orbe — Competition

> Companion to `docs/business/BUSINESS.md`. Purpose: know what the giants do better, what they do worse,
> and where Orbe can be genuinely different.
> **Prices change constantly.** Every figure below is marked `[verificar]` with the source
> where known and must be re-checked before quoting to a client.

## 1. The landscape

| Segment | Players | What they own |
|---|---|---|
| Global CRM / ERP | Salesforce, HubSpot, Microsoft Dynamics 365, Zoho | Brand, ecosystem, integrations |
| Open-source ERP | Odoo, ERPNext/Frappe | Self-host freedom, module breadth |
| LATAM accounting + inventory | Siigo, World Office, Alegra, Bsale, Bind ERP | DIAN compliance, accountants, local trust |
| POS / retail | Vend, Square, Loyverse | Shop-floor speed |

## 2. Profiles

### Salesforce
- **What:** the reference CRM. Huge ecosystem, AppExchange, deep customization.
- **Strengths:** brand trust, integrations, enterprise features, developer platform.
- **Weaknesses:** expensive per seat, heavy customization (consultants), overkill for a 3-person shop, weak inventory.
- **Pricing model:** per user per month, tiers + add-ons `[verificar]`.
- **Lesson for Orbe:** the ecosystem is the moat; we cannot out-ecosystem them. We can out-simplicity them.

### HubSpot
- **What:** CRM + marketing + sales hub with a generous free tier.
- **Strengths:** onboarding, free tier, polish, content marketing.
- **Weaknesses:** price jumps between tiers, no real inventory, data sprawl.
- **Pricing model:** freemium → per seat `[verificar]`.
- **Lesson:** a genuinely useful free tier is the best funnel. Our free tier is the whole code.

### Odoo
- **What:** open-source ERP with thousands of modules (inventory, billing, accounting).
- **Strengths:** breadth, community, self-host or SaaS, one system for everything.
- **Weaknesses:** dated UI, configuration complexity, upgrades are painful, support quality varies.
- **Pricing model:** Community free; Enterprise per user per month `[verificar]`.
- **Lesson:** breadth wins deals with businesses that need everything; complexity loses deals with businesses that need one thing. Orbe starts narrow on purpose.

### Microsoft Dynamics 365 Business Central
- **What:** enterprise ERP for mid-size companies.
- **Strengths:** accounting depth, enterprise trust, integrations.
- **Weaknesses:** implementation cost, per-seat pricing, requires partners.
- **Lesson:** the gap between "enterprise ERP" and "my tienda's notebook" is where we live.

### Zoho (CRM / Inventory)
- **What:** broad suite, cheap seats, popular with LATAM SMBs.
- **Strengths:** price, breadth, ecosystem.
- **Weaknesses:** fragmented products, inconsistent UX, support.
- **Lesson:** price pressure is real. We do not compete on price alone; we compete on focus.

### Siigo / World Office / Alegra (Colombia)
- **What:** local accounting + invoicing (DIAN) with inventory add-ons.
- **Strengths:** local legal compliance, accountant networks, established trust.
- **Weaknesses:** accounting-first UX, inventory is a side feature, dated feel, desktop legacy.
- **Pricing model:** subscription in COP, tiers by users/documents `[verificar]`.
- **Lesson:** DIAN compliance is table stakes to sell to Colombian SMEs eventually; their weakness is experience, not legality.

### Bsale / Bind ERP / Loyverse
- **What:** lighter retail/POS + inventory, LATAM SMB.
- **Strengths:** shop-floor workflow, affordable.
- **Weaknesses:** shallow CRM, limited assistant/automation.
- **Lesson:** the closest neighbors. Differentiate with the orb + assistant + agent-first CLI.

## 3. Where Orbe can be different

| Differentiator | Why it is hard for the others | Strength |
|---|---|---|
| **The orb as mission control** — attention-first, decision packages, not dashboards | Everyone else ships tables and menus | ⭐⭐⭐ core |
| **Assistant that actually operates** (queues real tasks, atomic, auditable) | Big vendors' AI is a chat bolted on | ⭐⭐⭐ core |
| **Agent-first CLI + TUI** on the same contract | SMB tools are GUI-only | ⭐⭐ |
| **One binary, full Rust, offline PWA** | Most are Electron/cloud-heavy | ⭐⭐ |
| **AGPL + self-host or hosted** | Closed SaaS can't offer this | ⭐⭐ trust |
| **Radically low cognitive load** | Enterprise tools optimize for capability | ⭐⭐⭐ |

## 4. Where we are weak (be honest)

- **No DIAN/accounting compliance** yet → an accountant will not adopt us alone.
- **No brand, no support history, no customers** → trust must be earned one client at a time.
- **One developer** → feature velocity vs. their hundreds of engineers.
- **No integrations** → payments, WhatsApp, banks will be demanded.

Mitigation: be excellent for one narrow job first, publish everything, and let the hosted
service carry the trust (we answer, we fix, we upgrade).

## 5. What we refuse to copy

- Per-seat pricing that punishes growth.
- Dashboards nobody reads.
- Customization via consultants.
- Feature bloat to match a comparison table.

## 6. Watchlist

Track quarterly: Salesforce/HubSpot AI announcements · Odoo releases · Siigo and Alegra inventory features
· Colombian regulatory changes (DIAN e-invoicing) · new LATAM AI-native ERPs.

## Sources

Marketing pages and public pricing as of `[verificar]` before any external use.
