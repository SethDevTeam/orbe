# Changelog

All notable changes to Orbe are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

> Generated with `git-cliff` from conventional commits (`just changelog`).
> Hand edits are allowed only to the `Unreleased` section's prose.

## [Unreleased]

### Added
- Mission-control SPEC §G: platform of modules + orchestrator assistant (C18–C25, V11–V16, T38–T48).
- `docs/modules.md`: module contract (owns / contract / events / surfaces / leases / time / anomalies).
- Docs set: `ARCHITECTURE.md`, `WEB.md`, `ANDROID.md`, `SECURITY.md`, `COMPETITION.md`, `MARKETING.md`.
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
- README rewritten (house header + opencode minimalism); roadmap lives in `docs/PLAN.md`, growth in `MARKETING.md` §8.
- Repository layout: standard paths (`crates/`, `database/`, `config/`, `scripts/`, `docs/`); JuanJo.Decimal Q/W/Z retired.
- Branching: `develop` is integration, `main` is stable (`just release` promotes).
- Remotes: `upd` (private) · `codeberg` · `github` mirrors.

### Fixed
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
