<p align="center">
  <img src="crates/orbe-api/public/icon-192.svg" width="96" alt="Orbe">
</p>

<h1 align="center">Orbe</h1>

<p align="center">
  <em>El centro de control de tu negocio.</em><br>
  CRM open-source para pymes colombianas: inventario primero, más módulos después.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.97-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Dioxus-0.7-00A98F?style=flat-square" alt="Dioxus 0.7">
  <img src="https://img.shields.io/badge/Axum-0.8-8B5CF6?style=flat-square" alt="Axum 0.8">
  <img src="https://img.shields.io/badge/SurrealDB-4.0-FF00A0?style=flat-square" alt="SurrealDB 4.0">
  <img src="https://img.shields.io/badge/AGPL--3.0--only-A855F7?style=flat-square" alt="AGPL-3.0-only">
</p>

---

**Orbe** es un CRM que respeta tu tiempo. El primer módulo es **inventario**: productos,
categorías, proveedores, stock y movimientos, con el asistente 🔮 al frente para decirte
_qué necesita tu atención ahora_, sin formularios de más. Después vendrán otros módulos
(facturación, transportes) sobre la misma plataforma.

Se usa en la web (PWA), la API, la terminal y el móvil. Todo es Rust.

Trabajamos en `develop`; `main` es la rama estable. Los cambios: [`CHANGELOG.md`](CHANGELOG.md).

<details>
<summary><b>🧭 Navegación rápida</b> — ¿qué quieres hacer?</summary>

| Quiero… | Ir a |
|---|---|
| Correr la app | [Inicio rápido](#inicio-rapido) |
| Entender el código | [`ARCHITECTURE.md`](ARCHITECTURE.md) |
| Ver el diseño | [`DESIGN.md`](DESIGN.md) |
| Ver el contrato del producto | [`SPEC.md`](SPEC.md) |
| Saber qué sigue | [`docs/PLAN.md`](docs/PLAN.md) |
| Entender el modelo de negocio | [`BUSINESS.md`](BUSINESS.md) |
| Ver a la competencia | [`COMPETITION.md`](COMPETITION.md) |
| Cómo contamos la historia | [`MARKETING.md`](MARKETING.md) |
| Contribuir sin romper nada | [`CONVENTIONS.md`](CONVENTIONS.md) |
| Reportar un fallo de seguridad | [`SECURITY.md`](SECURITY.md) |

</details>

<a id="inicio-rapido"></a>
## 🚀 Inicio rápido

Requisitos: **Rust** (ver `rust-toolchain.toml`), **just**, **jj** opcional para contribuir.
Comprueba tu entorno con `just doctor`.

```bash
just dev        # app web con recarga en caliente → http://localhost:8080
just seed       # arranca con datos de ejemplo
just test       # pruebas
just ci         # control completo antes de commitear
just            # atajos; `just help` para todos
```

Construir para otros destinos:

```bash
just pwa        # bundle web de producción (PWA)
just android    # APK de Android (requiere SDK + JDK 17, ver ANDROID.md)
```

## 🧱 Stack

| Capa | Elección |
|---|---|
| Lenguaje | Rust |
| Interfaz | Dioxus 0.7 · RSX · signals |
| Servidor | Axum 0.8 |
| Base de datos | SurrealDB 4.0 |
| Estilo | CSS plano con tokens de diseño |
| Herramientas | `just` · `cargo` · `dx` · `jj` |

Sin JS, sin Node, sin npm. Un solo árbol de código.

## 🗂️ Estructura

```
orbe/
├── crates/orbe-api/        # la aplicación (core · flow · gate · wire · ui)
├── database/               # esquema y datos de ejemplo
├── scripts/                # CI, smoke test, utilidades
├── docs/                   # plan, decisiones, presentaciones, legal
└── site/                   # página pública (en camino)
```

## 📚 Documentación

| Doc | Qué contiene |
|---|---|
| [`SPEC.md`](SPEC.md) | El contrato: objetivo, restricciones, invariantes, tareas |
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | Cómo está armado el código |
| [`DESIGN.md`](DESIGN.md) | Sistema de diseño y el orbe |
| [`docs/PLAN.md`](docs/PLAN.md) | Fases, decisiones y riesgos |
| [`BUSINESS.md`](BUSINESS.md) | Qué vendemos y a quién |
| [`WEB.md`](WEB.md) · [`ANDROID.md`](ANDROID.md) | Notas por plataforma |
| [`CONVENTIONS.md`](CONVENTIONS.md) | Reglas de nombres, capas y commits |

## 📄 Licencia

**AGPL-3.0-only** — ver [`LICENSE`](LICENSE) y [`NOTICE`](NOTICE).

El software es libre: instálalo, modifícalo, alójalo tú mismo. Lo que vendemos es el
**servicio alojado** (Orbe Cloud), no una licencia sobre el código. Detalles:
[`docs/legal/COMMERCIAL.md`](docs/legal/COMMERCIAL.md).
