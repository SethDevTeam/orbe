<p align="center">
  <img src="crates/orbe-api/public/icon-192.svg" width="96" alt="Orbe">
</p>

<h1 align="center">Orbe</h1>

<p align="center">
  <em>El centro de control de tu negocio.</em><br>
  CRM open-source para pymes colombianas: inventario primero, más módulos después.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.97.1-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.97.1">
  <img src="https://img.shields.io/badge/Dioxus-0.7-00A98F?style=flat-square" alt="Dioxus 0.7">
  <img src="https://img.shields.io/badge/Axum-0.8-8B5CF6?style=flat-square" alt="Axum 0.8">
  <img src="https://img.shields.io/badge/SurrealDB-4.0-FF00A0?style=flat-square" alt="SurrealDB 4.0">
  <img src="https://img.shields.io/badge/AGPL--3.0--only-A855F7?style=flat-square" alt="AGPL-3.0-only">
</p>

---

**Orbe** es un CRM que respeta tu tiempo. El primer módulo es **inventario**: productos,
categorías, proveedores, stock y movimientos. El asistente 🔮 — en camino en P1 — dirá
_qué necesita tu atención ahora_. Después vienen otros módulos (facturación, transportes)
sobre la misma plataforma.

<p align="center">
  <img src="docs/assets/inventory.png" alt="Inventario en Orbe: lista de productos y ajuste de stock" width="720">
</p>

Hoy se usa en la web (PWA) y por REST; el APK de Android compila. La CLI y la TUI llegan
en P2. Todo es Rust: Dioxus compila a WASM y el servidor es Axum, sin bundler ni framework
JavaScript (solo un service worker estático `public/sw.js` y CSS plano).

Trabajamos en `develop`; `main` es la rama estable. Los cambios: [`CHANGELOG.md`](CHANGELOG.md).

<details>
<summary><b>🧭 Navegación rápida</b> — ¿qué quieres hacer?</summary>

| Quiero… | Ir a |
|---|---|
| Correr la app | [Inicio rápido](#inicio-rapido) |
| Entender el código | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |
| Ver el diseño | [`docs/DESIGN.md`](docs/DESIGN.md) · [`docs/UX.md`](docs/UX.md) |
| Ver la landing (P3) | [`site/`](site/README.md) — estática, sin build |
| Ver el contrato del producto | [`SPEC.md`](SPEC.md) |
| Saber qué sigue | [`docs/PLAN.md`](docs/PLAN.md) |
| Entender el modelo de negocio | [`docs/business/BUSINESS.md`](docs/business/BUSINESS.md) |
| Ver a la competencia | [`docs/business/COMPETITION.md`](docs/business/COMPETITION.md) |
| Cómo contamos la historia | [`docs/business/MARKETING.md`](docs/business/MARKETING.md) |
| Contribuir sin romper nada | [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md) |
| Reportar un fallo de seguridad | [`SECURITY.md`](SECURITY.md) |

</details>

<a id="inicio-rapido"></a>
## 🚀 Inicio rápido

Requisitos: **Rust** (ver `rust-toolchain.toml`), **just**, **dx** (Dioxus CLI) y **jj**
opcional para contribuir. Comprueba tu entorno con `just doctor` — todos los checks en ✓.

```bash
just dev        # app web con recarga en caliente → http://localhost:8080
just seed       # servidor con los datos de ejemplo (6 productos, 4 categorías)
just test       # 33 tests (core + flow + parser de seeds + stepper) en verde
just smoke      # 18 checks REST + RPC contra un servidor propio
just ci         # gate local: fmt · clippy · capas · tests · build · paridad (reporte en target/ci/report.json)
just            # atajos; `just help` para todos
```

Construir para otros destinos:

```bash
just pwa        # bundle web de producción (PWA: wasm + manifest + iconos + sw.js)
just android    # APK de Android (requiere SDK + JDK 17, ver docs/ANDROID.md)
```

## 🧱 Stack

| Capa | Elección |
|---|---|
| Lenguaje | Rust 1.97.1 |
| Interfaz | Dioxus 0.7 · RSX · signals |
| Servidor | Axum 0.8 |
| Base de datos | SurrealDB 4.0 (`kv-mem` en dev) |
| Estilo | CSS plano con tokens de diseño (`public/main.css`) |
| Herramientas | `just` · `cargo` · `dx` · `jj` |

Arquitectura en una línea (detalle en [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)):

```
Dioxus UI (WASM) ──#[server] fns──┐
REST /api/v1/inventory/* ─────────┼→ flow → gate/ports → gate/surreal → SurrealDB
CLI / TUI (P2) ───────────────────┘
```

Dinero en `i64` (unidades menores, `*_cents`); sin `float`. Capas V1/V7 verificadas por
`just layer-check`.

## 🗂️ Estructura

```
orbe/
├── crates/orbe-api/        # la aplicación (core · flow · gate · wire · ui)
├── database/               # esquema SurrealQL y seeds .toon
├── scripts/                # CI local, smoke test, utilidades
├── config/                 # Env.example
└── docs/                   # plan, arquitectura, diseño, UX, guía, negocio, decisiones, decks
```

## 📚 Documentación

| Doc | Qué contiene |
|---|---|
| [`SPEC.md`](SPEC.md) | El contrato: objetivo, restricciones, invariantes, tareas, bugs |
| [`docs/PLAN.md`](docs/PLAN.md) | Fases, decisiones y riesgos |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Capas, flujo de datos, harness del asistente |
| [`docs/DESIGN.md`](docs/DESIGN.md) | Sistema de diseño y el orbe (tokens canónicos en `main.css`) |
| [`docs/UX.md`](docs/UX.md) | Flujos, estados, interacción y copy |
| [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md) | Nombres, capas, VCS y commits |
| [`docs/GUIDE.md`](docs/GUIDE.md) | Tutorial de Rust + Dioxus para nuevos devs |
| [`docs/modules.md`](docs/modules.md) | Contrato de módulo (operaciones, eventos, superficies) |
| [`docs/WEB.md`](docs/WEB.md) · [`docs/ANDROID.md`](docs/ANDROID.md) | Notas por plataforma |
| [`docs/business/BUSINESS.md`](docs/business/BUSINESS.md) | Qué vendemos y a quién |
| [`docs/decks/README.md`](docs/decks/README.md) | Decks: onboarding (presenterm) y cliente (typst) |
| [`docs/decisions/`](docs/decisions) | ADRs (SurrealDB, capas, Dioxus fullstack) |
| [`docs/legal/COMMERCIAL.md`](docs/legal/COMMERCIAL.md) | Licencia y modelo comercial |

## 📄 Licencia

**AGPL-3.0-only** — ver [`LICENSE`](LICENSE) y [`NOTICE`](NOTICE).
Seguridad: [`SECURITY.md`](SECURITY.md).

El software es libre: instálalo, modifícalo, alójalo tú mismo. Lo que vendemos es el
**servicio alojado** (Orbe Cloud), no una licencia sobre el código. Detalles:
[`docs/legal/COMMERCIAL.md`](docs/legal/COMMERCIAL.md).
