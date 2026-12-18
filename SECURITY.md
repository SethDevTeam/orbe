# Security

## Reporting a vulnerability

**Do not open a public issue.** Report privately through
[GitHub Security Advisories](https://github.com/SethDevTeam/orbe/security/advisories/new)
on `SethDevTeam/orbe`.

Include: what you found, how to reproduce it, the affected version/commit, and the impact you
believe it has. If you have a suggested fix, include it — it speeds things up.

**What to expect:** acknowledgement within 72 h, an assessment within 7 days, and a fix or a
mitigation plan within 30 days for anything we confirm. We will credit you in the advisory unless
you prefer not to be named.

## Scope

In scope: the Orbe server (`crates/orbe-api`), the assistant harness, the API and server
functions, the CLI/TUI, the PWA service worker, and the hosted deployment.

Out of scope: vulnerabilities that require an already-compromised host, social engineering of the
owner, or issues in third-party services we do not control (report those upstream).

## What we do by default

- Dependencies are pinned by `Cargo.lock`; the lock is authoritative (SPEC V10).
- `just ci` runs formatting, lints, layer-boundary checks, tests and an API smoke suite.
- Secret values are never committed; `.env` is ignored and `config/Env.example` is the template.
- The hosted offering must offer its users the corresponding source (AGPL §13).

## Threat model in one paragraph

Orbe stores a small business's inventory and money-adjacent data. The realistic threats are:
an exposed deployment with no auth (we ship none in the MVP — do not expose it to the internet
before auth lands), prompt-injection against the assistant (treat every module payload as
untrusted input; the harness never executes a model suggestion without a receipt and, for
mutations, a human approval), and supply-chain drift (beta dependencies — pin and monitor).
