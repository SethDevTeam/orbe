//! Inventory page · list + create + adjust.

use dioxus::prelude::*;

use crate::core::{
    orb_state_for_task, tldr_from_receipt, tldr_from_task, AdjustStockInput, DecisionStatus,
    HelpPrompt, MovementKind, NewProduct, OrbState, Product, Receipt, ResolveDecision,
    StockMovement, UndoInput,
};
use crate::flow::help::HelpSuggestRequest;
use crate::ui::feedback::{OrbOverlay, TldrView};
use crate::ui::qty::{format_thousands, parse_price_pesos, truncate_text, Keypad, Qty};
use crate::ui::server_fns::{
    answer_help as answer_help_fn, apply_stock_adjustment as apply_stock_adjustment_fn,
    create_product as create_product_fn, get_product as get_product_fn, home as home_fn,
    list_alerts as list_alerts_fn, list_categories as list_categories_fn,
    list_image_ids as list_image_ids_fn, list_movements as list_movements_fn,
    list_products as list_products_fn, list_suppliers as list_suppliers_fn,
    list_tasks as list_tasks_fn, new_idempotency_key as new_key_fn,
    resolve_package as resolve_package_fn, suggest_help as suggest_help_fn,
    undo_receipt as undo_receipt_fn,
};

type ProductsResource = Resource<Result<Vec<Product>, ServerFnError>>;

/// App-wide event bus + input-focus rule + automatic D14 context triggers.
/// Bound once in the shell; event-driven (debounce 280 ms), never a polling loop.
const APP_BUS_JS: &str = r#"
(() => {
  if (!window.OrbeBus) {
    const subs = new Map();
    window.OrbeBus = {
      on(type, fn) {
        if (!subs.has(type)) subs.set(type, new Set());
        subs.get(type).add(fn);
        return () => window.OrbeBus.off(type, fn);
      },
      off(type, fn) { const s = subs.get(type); if (s) s.delete(fn); },
      emit(type, detail) {
        const s = subs.get(type);
        if (s) for (const fn of Array.from(s)) { try { fn(detail); } catch (_) {} }
      }
    };
  }
  const bus = window.OrbeBus;

  // Opening the virtual keyboard replaces the current value: numeric fields
  // are cleared (input event so state resets); text fields select-all so the
  // first keystroke overwrites instead of appending.
  if (!window.__orbeFocusBound) {
    window.__orbeFocusBound = true;
    document.addEventListener('focusin', (e) => {
      const el = e.target;
      if (!el || (el.tagName !== 'INPUT' && el.tagName !== 'TEXTAREA')) return;
      if (el.readOnly || el.disabled) return;
      const type = (el.getAttribute('type') || 'text').toLowerCase();
      if (['password', 'checkbox', 'radio', 'search', 'file', 'button', 'submit'].includes(type)) return;
      if (el.dataset.clearOnFocus === '0') return;
      const numeric = type === 'number' || /numeric|decimal|tel/.test(el.getAttribute('inputmode') || '');
      if (numeric) {
        if (el.value !== '') {
          el.value = '';
          el.dispatchEvent(new Event('input', { bubbles: true }));
        }
      } else {
        try { el.select(); } catch (_) {}
      }
    });
  }

  // Auto app-context capture (D14): route, search and product selection
  // trigger a debounced, deduplicated snapshot — no manual "Leer contexto".
  if (!window.__orbeCtxBound) {
    window.__orbeCtxBound = true;
    let timer = 0, last = '';
    const capture = async () => {
      const path = location.pathname;
      if (path === '/login') return;
      const searchEl = document.querySelector('.o-search');
      const search = searchEl ? searchEl.value.trim() : '';
      const selEl = document.querySelector('.o-stock-row.is-context-selected');
      const selection = selEl
        ? { kind: 'product', id: selEl.dataset.navrow || '', label: selEl.dataset.name || '' }
        : null;
      const heading = document.querySelector('main h2');
      const body = {
        route: path,
        search: search || null,
        selection: selection,
        dom: { role: 'main', name: heading ? heading.textContent.trim() : 'Orbe', children: [] }
      };
      const sig = JSON.stringify(body);
      if (sig === last) return;
      last = sig;
      try {
        const r = await fetch('/api/v1/assistant/context', {
          method: 'POST', credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(body)
        });
        if (!r.ok) return;
        const c = await r.json();
        const el = document.getElementById('o-context-privacy');
        if (el && c.privacy_line) el.textContent = c.privacy_line;
        bus.emit('context:captured', c);
      } catch (_) {}
    };
    const trigger = () => {
      clearTimeout(timer);
      timer = setTimeout(() => bus.emit('context:request'), 280);
    };
    bus.on('context:trigger', trigger);
    bus.on('context:request', capture);
    window.__orbeContextTrigger = trigger;

    for (const m of ['pushState', 'replaceState']) {
      const orig = history[m];
      if (orig && !orig.__orbeWrapped) {
        const wrapped = function () {
          const out = orig.apply(this, arguments);
          window.dispatchEvent(new CustomEvent('orbe:route'));
          return out;
        };
        wrapped.__orbeWrapped = true;
        history[m] = wrapped;
      }
    }
    window.addEventListener('orbe:route', trigger);
    window.addEventListener('popstate', trigger);

    document.addEventListener('click', (e) => {
      const t = e.target;
      if (!t || !t.closest) return;
      const row = t.closest('[data-navrow]');
      if (row) {
        document.querySelectorAll('.o-stock-row.is-context-selected')
          .forEach((r) => r.classList.remove('is-context-selected'));
        row.classList.add('is-context-selected');
        trigger();
      } else if (t.closest('.o-search') || t.closest('input, textarea, select')) {
        trigger();
      }
    }, true);
    document.addEventListener('input', (e) => {
      if (e.target && e.target.matches && e.target.matches('.o-search')) trigger();
    }, true);
    document.addEventListener('focusin', (e) => {
      if (e.target && e.target.matches && e.target.matches('input, textarea, select')) trigger();
    }, true);
    bus.emit('context:trigger');
  }
})();
"#;

#[derive(Routable, Clone, Debug, PartialEq)]
pub enum Route {
    // The shell (topbar + nav) wraps every route, so `Link` always has the
    // router context and the user can always reach the inventory.
    #[layout(Shell)]
    #[route("/")]
    Home {},
    #[route("/inventory")]
    Inventory {},
    #[route("/inventory/new")]
    InventoryNew {},
    #[route("/inventory/:id")]
    InventoryDetail { id: String },
    #[route("/login")]
    Login {},
}

/// App chrome — rendered around the matched route (Dioxus `#[layout]`).
#[component]
pub fn Shell() -> Element {
    // Orb state derives from the most recently updated harness task.
    let tasks = use_resource(|| async { list_tasks_fn().await });
    let latest_task = match tasks.read().as_ref() {
        Some(Ok(list)) => list.iter().max_by_key(|t| t.updated_at).cloned(),
        _ => None,
    };
    let orb_state = latest_task
        .as_ref()
        .map(|t| orb_state_for_task(t.state, None))
        .unwrap_or_else(OrbState::idle);
    let orb_tldr = latest_task.as_ref().map(tldr_from_task);
    let mut help = use_signal(|| Option::<HelpPrompt>::None);

    // Proactive help: after idle, ask the harness (patterns + decision model)
    // for one help question; never more than one per 90 s (server + loop).
    use_future(move || async move {
        sleep_ms(9_000).await;
        loop {
            if help.peek().is_none() {
                let req = HelpSuggestRequest {
                    route: "/inventory".into(),
                    context: None,
                };
                if let Ok(Some(p)) = suggest_help_fn(req).await {
                    help.set(Some(p));
                    let _ = document::eval("if (window.__orbeOpen) window.__orbeOpen();").await;
                }
            }
            sleep_ms(45_000).await;
        }
    });

    // App bus: focus-replace rule, automatic context triggers, SPA navigation
    // events. Bound once; everything is event-driven.
    use_effect(|| {
        spawn(async move {
            let _ = document::eval(APP_BUS_JS).await;
        });
    });

    // Scroll affordance: toggles the page hint and each scrollable list's
    // bottom fade whenever hidden content exists below the fold.
    use_effect(|| {
        spawn(async move {
            let _ = document::eval(
                r#"
                (() => {
                    const hint = document.getElementById('o-page-scroll-hint');
                    const main = document.getElementById('o-main');
                    const update = () => {
                        if (main) {
                            const more = main.scrollHeight > main.clientHeight + 4 &&
                                (main.scrollTop + main.clientHeight < main.scrollHeight - 8);
                            if (hint) hint.hidden = !more;
                        }
                        document.querySelectorAll('.o-list--scroll').forEach(ul => {
                            const wrap = ul.closest('.o-scroll-wrap');
                            if (!wrap) return;
                            const more = ul.scrollHeight > ul.clientHeight + 4 &&
                                (ul.scrollTop + ul.clientHeight < ul.scrollHeight - 8);
                            wrap.dataset.more = more ? 'true' : 'false';
                        });
                    };
                    document.addEventListener('scroll', update, { passive: true, capture: true });
                    document.addEventListener('input', () => setTimeout(update, 60));
                    window.addEventListener('resize', update);
                    const ro = new ResizeObserver(update);
                    if (main) ro.observe(main);
                    const attach = () => document.querySelectorAll('.o-list--scroll').forEach(ul => ro.observe(ul));
                    new MutationObserver(() => { attach(); update(); })
                        .observe(document.body, { childList: true, subtree: true });
                    attach();
                    update();
                    // Broken/missing product images keep the placeholder visible.
                    document.addEventListener('error', (e) => {
                        const t = e.target;
                        if (t && t.classList && (t.classList.contains('o-thumb__img') || t.classList.contains('o-detail__thumb'))) {
                            t.style.opacity = '0';
                        }
                    }, true);
                })();
                "#,
            )
            .await;
        });
    });

    // Keyboard navigation for lists/tables: arrows + vim j/k/h/l + Enter, with
    // a maintained row selection. Bound once; skips inputs, overlays and
    // modifier combos so it never collides with typing or the orb/keypad.
    use_effect(|| {
        spawn(async move {
            let _ = document::eval(
                r#"
                (() => {
                    if (window.__orbeNavBound) return;
                    window.__orbeNavBound = true;
                    const selById = {};
                    const rowsOf = (c) => Array.from(c.querySelectorAll('[data-navrow]'));
                    const editable = (el) => el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable);
                    const overlayOpen = () => !!(document.querySelector('.o-keypad-backdrop, .o-lightbox') ||
                        (document.getElementById('o-orb') && document.getElementById('o-orb').dataset.open === 'true'));
                    const mark = (c, row) => {
                        const rs = rowsOf(c);
                        rs.forEach((r) => {
                            const on = r === row;
                            r.classList.toggle('is-nav-selected', on);
                            r.setAttribute('aria-selected', on ? 'true' : 'false');
                            r.setAttribute('tabindex', on ? '0' : '-1');
                        });
                    };
                    const selectRow = (c, row, focus) => {
                        if (!row) return;
                        selById[c.getAttribute('data-navlist')] = row.getAttribute('data-navrow');
                        mark(c, row);
                        if (focus) row.focus({ preventScroll: true });
                        row.scrollIntoView({ block: 'nearest' });
                    };
                    const currentRow = (c) => {
                        const rs = rowsOf(c);
                        const id = selById[c.getAttribute('data-navlist')];
                        if (id) { const r = rs.find((x) => x.getAttribute('data-navrow') === id); if (r) return r; }
                        return null;
                    };
                    const activeList = () => {
                        const ae = document.activeElement;
                        if (ae) { const c = ae.closest('[data-navlist]'); if (c) return c; }
                        return Array.from(document.querySelectorAll('[data-navlist]')).find((c) => c.offsetParent !== null) || null;
                    };
                    document.addEventListener('keydown', (e) => {
                        if (editable(e.target) || overlayOpen() || e.metaKey || e.ctrlKey || e.altKey) return;
                        const c = activeList();
                        if (!c) return;
                        const rs = rowsOf(c);
                        if (!rs.length) return;
                        const cur = currentRow(c);
                        const i = cur ? rs.indexOf(cur) : -1;
                        const prev = document.querySelector('.o-pager button[aria-label="Página anterior"]');
                        const next = document.querySelector('.o-pager button[aria-label="Página siguiente"]');
                        let handled = true;
                        if (e.key === 'ArrowDown' || e.key === 'j') selectRow(c, rs[i < 0 ? 0 : Math.min(i + 1, rs.length - 1)], true);
                        else if (e.key === 'ArrowUp' || e.key === 'k') selectRow(c, rs[i < 0 ? rs.length - 1 : Math.max(i - 1, 0)], true);
                        else if (e.key === 'Home') selectRow(c, rs[0], true);
                        else if (e.key === 'End') selectRow(c, rs[rs.length - 1], true);
                        else if (e.key === 'ArrowLeft' || e.key === 'h') { if (prev && !prev.disabled) prev.click(); else handled = false; }
                        else if (e.key === 'ArrowRight' || e.key === 'l') { if (next && !next.disabled) next.click(); else handled = false; }
                        else if (e.key === 'Enter') { const link = cur && cur.querySelector('a[href]'); if (link) link.click(); else handled = false; }
                        else handled = false;
                        if (handled) e.preventDefault();
                    });
                    // Re-apply the stored selection after re-renders / pagination.
                    new MutationObserver(() => {
                        document.querySelectorAll('[data-navlist]').forEach((c) => {
                            const id = selById[c.getAttribute('data-navlist')];
                            if (!id) return;
                            const row = rowsOf(c).find((x) => x.getAttribute('data-navrow') === id);
                            if (row && !row.classList.contains('is-nav-selected')) mark(c, row);
                        });
                    }).observe(document.body, { childList: true, subtree: true });
                })();
                "#,
            )
            .await;
        });
    });

    rsx! {
        div { class: "o-shell",
            header { class: "o-topbar",
                h1 { class: "o-topbar__title",
                    span { id: "o-brand-o", class: "o-brand__o", "O" }
                    span { class: "o-brand__rest", "rbe" }
                }
                nav { class: "o-nav",
                    // Plain anchors: a `#[layout]` component renders outside the
                    // router scope, where `Link` panics ("no parent router").
                    a { href: "/", class: "o-nav__link", "Inicio" }
                    a { href: "/inventory", class: "o-nav__link", "Inventario" }
                    a { href: "/inventory/new", class: "o-nav__link", "Nuevo" }
                    a { href: "/login", class: "o-nav__link", "Entrar" }
                }
            }
            main { class: "o-main", id: "o-main",
                Outlet::<Route> {}
            }
        }
        p {
            class: "o-page-scroll-hint",
            id: "o-page-scroll-hint",
            hidden: true,
            "↕ Hay más contenido — desliza"
        }
        OrbOverlay {
            state: orb_state,
            tldr: orb_tldr,
            help: help(),
            on_help_choice: move |key: String| {
                let prompt = help.peek().clone();
                async move {
                    let target = prompt.as_ref().map(|p| p.target.clone()).unwrap_or_default();
                    if let Some(p) = prompt {
                        let _ = answer_help_fn(p, key).await;
                    }
                    help.set(None);
                    let _ = document::eval("if (window.__orbeClose) window.__orbeClose();").await;
                    // Guide the user to the thing this answer refers to: scroll
                    // to it (if hidden) and blink a glow that fades within 3 s.
                    if !target.is_empty() {
                        let _ = document::eval(&format!(
                            "if (window.__orbeGuide) window.__orbeGuide({});",
                            serde_json::to_string(&target).unwrap_or_else(|_| "\"\"".into())
                        ))
                        .await;
                    }
                }
            },
        }
    }
}

/// Login screen (P1 test auth): posts the password to `/api/v1/auth/login`,
/// receives the HttpOnly session cookie, then returns to the requested page
/// (`?next=…`, set by the server redirect) or home.
#[component]
pub fn Login() -> Element {
    let mut password = use_signal(String::new);

    rsx! {
        section { class: "o-login",
            div { class: "o-login__orb", aria_hidden: "true" }
            div { class: "o-login__card",
                h2 { class: "o-login__title", "Entrar a Orbe" }
                p { class: "o-login__sub", "Tu mission control del negocio. Una contraseña y adentro." }
                form {
                    class: "o-form",
                    onsubmit: move |e| {
                        e.prevent_default();
                        let pw = password.read().clone();
                        async move {
                            let pw_json =
                                serde_json::to_string(&pw).unwrap_or_else(|_| "\"\"".into());
                            let js = format!(
                                r#"
                                (async () => {{
                                  const out = document.getElementById('o-login-msg');
                                  const btn = document.getElementById('o-login-btn');
                                  const next = new URLSearchParams(location.search).get('next');
                                  const safe = next && next.startsWith('/') && !next.startsWith('//')
                                    && !next.startsWith('/login') ? next : '/';
                                  try {{
                                    if (btn) {{ btn.disabled = true; btn.textContent = 'Entrando…'; }}
                                    const r = await fetch('/api/v1/auth/login', {{
                                      method: 'POST', credentials: 'include',
                                      headers: {{ 'Content-Type': 'application/json' }},
                                      body: JSON.stringify({{ password: {pw_json} }})
                                    }});
                                    if (r.ok) {{ location.href = safe; }}
                                    else {{
                                      if (out) out.textContent = 'Contraseña incorrecta';
                                      if (btn) {{ btn.disabled = false; btn.textContent = 'Entrar'; }}
                                    }}
                                  }} catch (e) {{
                                    if (out) out.textContent = 'Error de red';
                                    if (btn) {{ btn.disabled = false; btn.textContent = 'Entrar'; }}
                                  }}
                                }})();
                                "#
                            );
                            let _ = document::eval(&js).await;
                        }
                    },
                    label { "Contraseña"
                        input {
                            r#type: "password",
                            name: "password",
                            autocomplete: "current-password",
                            autofocus: true,
                            placeholder: "••••••",
                            value: "{password}",
                            oninput: move |e| password.set(e.value()),
                        }
                    }
                    p { id: "o-login-msg", class: "o-error", role: "alert" }
                    button {
                        id: "o-login-btn",
                        class: "o-btn o-btn--primary",
                        r#type: "submit",
                        "Entrar"
                    }
                }
                p { class: "o-card__meta o-login__note",
                    "Auth de prueba P1: ORBE_PASSWORD (por defecto 123)."
                }
            }
        }
    }
}

/// Mission-control home (T45): attention list + decision packages + decision
/// memory, all from the same contract as REST/CLI.
#[component]
pub fn Home() -> Element {
    let view = use_resource(|| async { home_fn().await });
    rsx! {
        match view.read().as_ref() {
            Some(Ok(v)) => rsx! {
                section { class: "o-card",
                    header { class: "o-card__head",
                        h2 { class: "o-card__title", "Atención ({v.attention.len()})" }
                    }
                    if v.attention.is_empty() {
                        p { class: "o-card__meta", "Nada urgente ahora." }
                    } else {
                        ul { class: "o-list",
                            for item in v.attention.iter() {
                                li { key: "{item.id}", class: "o-alert-row",
                                    strong { "{item.kind.label()}" }
                                    span { class: "o-card__meta", " {item.summary}" }
                                }
                            }
                        }
                    }
                }
                section { class: "o-card",
                    header { class: "o-card__head",
                        h2 { class: "o-card__title", "Decisiones ({v.packages.len()})" }
                    }
                    if v.packages.is_empty() {
                        p { class: "o-card__meta", "Sin paquetes pendientes." }
                    }
                    for pkg in v.packages.iter() {
                        div { key: "{pkg.id}", class: "o-decision",
                            p { class: "o-tldr__headline", strong { "{pkg.question}" } }
                            ul { class: "o-list",
                                for opt in pkg.options.iter() {
                                    li { key: "{opt.key}",
                                        strong { "{opt.label}" }
                                        span { class: "o-card__meta", " · {opt.impact} · riesgo: {opt.risk}" }
                                        if let Some(ev) = opt.evidence.first() {
                                            span { class: "o-card__meta", " · evidencia: {ev}" }
                                        }
                                    }
                                }
                            }
                            if pkg.status == DecisionStatus::Pending {
                                div { class: "o-decision__actions",
                                    if let Some(rec) = pkg.recommendation.as_ref() {
                                        button {
                                            class: "o-btn o-btn--primary",
                                            r#type: "button",
                                            onclick: {
                                                let id = pkg.id.clone();
                                                let choice = rec.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    let choice = choice.clone();
                                                    async move {
                                                        let _ = resolve_package_fn(
                                                            id,
                                                            ResolveDecision {
                                                                status: DecisionStatus::Approved,
                                                                choice: Some(choice),
                                                                actor: "ui".into(),
                                                            },
                                                        )
                                                        .await;
                                                        let mut v = view;
                                                        v.restart();
                                                    }
                                                }
                                            },
                                            "Aprobar: {rec}"
                                        }
                                    }
                                    button {
                                        class: "o-btn o-btn--ghost",
                                        r#type: "button",
                                        onclick: {
                                            let id = pkg.id.clone();
                                            move |_| {
                                                let id = id.clone();
                                                async move {
                                                    let _ = resolve_package_fn(
                                                        id,
                                                        ResolveDecision {
                                                            status: DecisionStatus::Deferred,
                                                            choice: None,
                                                            actor: "ui".into(),
                                                        },
                                                    )
                                                    .await;
                                                    let mut v = view;
                                                    v.restart();
                                                }
                                            }
                                        },
                                        "Posponer"
                                    }
                                }
                            } else {
                                p { class: "o-card__meta", "Resuelta: {pkg.resolved_choice.clone().unwrap_or_else(|| \"sin opción\".into())}" }
                            }
                        }
                    }
                }
                section { class: "o-card",
                    header { class: "o-card__head",
                        h2 { class: "o-card__title", "Memoria de decisiones ({v.memory.len()})" }
                    }
                    if v.memory.is_empty() {
                        p { class: "o-card__meta", "Aún sin decisiones." }
                    } else {
                        ul { class: "o-list",
                            for m in v.memory.iter() {
                                li { key: "{m.id}", class: "o-alert-row",
                                    span { class: "o-card__meta", "{m.question} · {m.choice.clone().unwrap_or_default()} · {m.actor}" }
                                }
                            }
                        }
                    }
                }
            },
            Some(Err(e)) => rsx! { p { class: "o-error", "Error: {e}" } },
            None => rsx! { p { "Cargando…" } },
        }
    }
}

#[component]
pub fn Inventory() -> Element {
    let mut query = use_signal(String::new);
    let mut page = use_signal(|| 1usize);
    const PER_PAGE: usize = 5;
    let products = use_resource(move || {
        let q = query.read().trim().to_string();
        async move {
            let q = if q.is_empty() { None } else { Some(q) };
            list_products_fn(q).await
        }
    });
    let alerts = use_resource(|| async { list_alerts_fn().await });
    let image_ids = use_resource(|| async { list_image_ids_fn().await });
    let image_ids_vec = image_ids
        .read()
        .as_ref()
        .cloned()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    // Client-side pagination: slice the loaded list to the current page so a
    // page shows at most PER_PAGE compact rows (no inner/outer scrolling).
    let (page_items, cur_page, total_pages, list_total) = match products.read().as_ref() {
        Some(Ok(list)) => {
            let total = list.len();
            let pages = total.div_ceil(PER_PAGE).max(1);
            let cur = page.read().clamp(1, pages);
            let start = (cur - 1) * PER_PAGE;
            let end = (start + PER_PAGE).min(total);
            (list[start..end].to_vec(), cur, pages, total)
        }
        _ => (Vec::new(), 1, 1, 0),
    };

    rsx! {
        match alerts.read().as_ref() {
            Some(Ok(list)) if !list.is_empty() => rsx! {
                section { class: "o-card o-alert-card", "role": "status",
                    header { class: "o-card__head",
                        h2 { class: "o-card__title", "Atención · stock bajo ({list.len()})" }
                    }
                    ul { class: "o-list o-alerts",
                        for p in list {
                            li { key: "{p.id}", class: "o-alert-row",
                                Link { to: Route::InventoryDetail { id: p.id.clone() }, class: "o-alert-link",
                                    strong { "{p.sku}" }
                                    span { class: "o-card__meta", " {p.name} · stock {p.stock} / min {p.min_stock}" }
                                }
                            }
                        }
                    }
                }
            },
            _ => rsx! {},
        }
        ContextIndicator {}
        section { class: "o-card o-card--fill",
            header { class: "o-card__head",
                div { class: "o-card__heading",
                    h2 { class: "o-card__title", "Productos" }
                    match products.read().as_ref() {
                        Some(Ok(list)) => rsx! { span { class: "o-card__meta", "{list.len()} productos" } },
                        _ => rsx! {},
                    }
                }
                Link { to: Route::InventoryNew {}, class: "o-btn o-btn--primary", "+ Nuevo" }
            }
            input {
                class: "o-search",
                r#type: "search",
                placeholder: "Buscar por SKU, nombre o categoría…",
                "aria-label": "Buscar productos",
                value: "{query}",
                oninput: move |e| {
                    query.set(e.value());
                    page.set(1);
                },
            }
            div { class: "o-card__body o-card__body--fill",
                match products.read().as_ref() {
                    Some(Ok(list)) if list.is_empty() => rsx! { p { "Sin productos." } },
                    Some(Ok(_)) => rsx! {
                        ProductList { items: page_items.clone(), reload: products, image_ids: image_ids_vec.clone() }
                        div { class: "o-pager", role: "navigation", "aria-label": "Paginación de productos",
                            button {
                                class: "o-btn o-btn--ghost",
                                r#type: "button",
                                "aria-label": "Página anterior",
                                disabled: cur_page <= 1,
                                onclick: move |_| {
                                    let p = cur_page.saturating_sub(1).max(1);
                                    page.set(p);
                                },
                                "←"
                            }
                            span { class: "o-pager__info",
                                "Página {cur_page} de {total_pages} · {list_total} productos"
                            }
                            button {
                                class: "o-btn o-btn--ghost",
                                r#type: "button",
                                "aria-label": "Página siguiente",
                                disabled: cur_page >= total_pages,
                                onclick: move |_| {
                                    let p = (cur_page + 1).min(total_pages);
                                    page.set(p);
                                },
                                "→"
                            }
                        }
                    },
                    Some(Err(e)) => rsx! { p { class: "o-error", "Error: {e}" } },
                    None => rsx! { p { "Cargando…" } },
                }
            }
        }
    }
}

/// D14 context status (automatic): the shell's event bus captures route,
/// search and selection on triggers; this only shows the privacy line. No
/// manual button and no background loop.
#[component]
fn ContextIndicator() -> Element {
    rsx! {
        div { class: "o-context o-context--auto",
            span { class: "o-context__dot", "aria-hidden": "true" }
            p {
                id: "o-context-privacy",
                class: "o-context__privacy",
                role: "status",
                "aria-live": "polite",
                "Contexto automático: solo estado de la app (ruta, búsqueda, selección); sin captura de pantalla."
            }
        }
    }
}

#[component]
fn ProductList(items: Vec<Product>, reload: ProductsResource, image_ids: Vec<String>) -> Element {
    rsx! {
        div { class: "o-scroll-wrap", "data-more": "false",
            ul { class: "o-list o-list--scroll", "data-navlist": "products",
                for p in items {
                    ProductCard {
                        has_image: image_ids.contains(&p.id),
                        product: p,
                        reload,
                    }
                }
            }
        }
    }
}

#[component]
fn ProductCard(product: Product, reload: ProductsResource, has_image: bool) -> Element {
    let mut qty = use_signal(Qty::initial);
    let shake = use_signal(|| false);
    let mut keypad_open = use_signal(|| false);
    let mut keypad_buf = use_signal(Keypad::default);
    let mut keypad_prev = use_signal(|| 1i32);
    let mut reason = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);
    let mut receipt = use_signal(|| Option::<Receipt>::None);
    let mut lightbox = use_signal(|| false);
    let mut zoom = use_signal(|| 1.0f64);
    let mut use_orig = use_signal(|| false);
    let mut details_open = use_signal(|| false);
    let mut stock_open = use_signal(|| false);
    let mut reason_open = use_signal(|| false);
    let mut reason_draft = use_signal(String::new);

    let pid = product.id.clone();
    let stock_detail = if product.is_low_stock() {
        format!("Stock bajo · {} / mín {}", product.stock, product.min_stock)
    } else {
        format!("Stock ok · {} / mín {}", product.stock, product.min_stock)
    };
    let category_label = product
        .category
        .clone()
        .unwrap_or_else(|| "Sin categoría".into());
    let supplier_label = product
        .supplier
        .clone()
        .unwrap_or_else(|| "Sin proveedor".into());
    let price_label = format!("$ {}", format_thousands(product.price_cents / 100));
    let reason_full = reason.read().trim().to_string();
    let reason_label = if reason_full.is_empty() {
        "✎ razón".to_string()
    } else {
        truncate_text(&reason_full, 20)
    };

    rsx! {
        li {
            class: "o-card o-card--row o-stock-row",
            "data-navrow": "{product.id}",
            "data-sku": "{product.sku}",
            "data-name": "{product.name}",
            div { class: "o-card__body",
                button {
                    r#type: "button",
                    class: "o-thumb",
                    "aria-label": "Ampliar imagen de {product.name}",
                    onclick: move |_| {
                        if !has_image {
                            return;
                        }
                        zoom.set(1.0);
                        use_orig.set(false);
                        lightbox.set(true);
                    },
                    span { class: "o-thumb__ph", "{product.name.chars().next().unwrap_or('?')}" }
                    if has_image {
                        img {
                            class: "o-thumb__img",
                            src: "/api/v1/inventory/products/{product.id}/image/thumb",
                            alt: "{product.name}",
                            loading: "lazy",
                        }
                    }
                }
                div { class: "o-card__ident",
                    button {
                        r#type: "button",
                        class: "o-name-btn",
                        title: "{product.name}",
                        "aria-label": "Detalles de {product.name}",
                        onclick: move |e| {
                            e.stop_propagation();
                            details_open.set(!details_open());
                        },
                        "{product.name}"
                    }
                    Link { to: Route::InventoryDetail { id: product.id.clone() }, class: "o-card__link o-sku-link",
                        "{product.sku}"
                    }
                }
                button {
                    r#type: "button",
                    class: if product.is_low_stock() {
                        if *stock_open.read() { "o-stock-pill is-low is-open" } else { "o-stock-pill is-low" }
                    } else if *stock_open.read() {
                        "o-stock-pill is-ok is-open"
                    } else {
                        "o-stock-pill is-ok"
                    },
                    "aria-label": "{stock_detail}",
                    "data-tip": "{stock_detail}",
                    onclick: move |e| {
                        e.stop_propagation();
                        stock_open.set(!stock_open());
                    },
                    span { class: "o-stock-pill__sym", "aria-hidden": "true", "▣" }
                    span { class: "o-stock-pill__num", "{product.stock}" }
                    span { class: "o-pill-detail", "{stock_detail}" }
                }
            }
            form {
                class: "o-form o-form--inline o-stock-form",
                onsubmit: move |e| {
                    e.prevent_default();
                    let cur = *qty.read();
                    let r = reason.read().clone();
                    let pid2 = pid.clone();
                    async move {
                        // Harness path: idempotency key + receipt (undo/audit, D18).
                        let key = match new_key_fn().await {
                            Ok(k) => k,
                            Err(e) => {
                                error.set(Some(e.to_string()));
                                return;
                            }
                        };
                        let input = AdjustStockInput {
                            idempotency_key: key,
                            actor: "ui".into(),
                            task_id: None,
                            product_id: pid2,
                            kind: cur.kind(),
                            qty: cur.delta(),
                            reason: if r.trim().is_empty() {
                                "ajuste UI".into()
                            } else {
                                r
                            },
                            dry_run: false,
                        };
                        match apply_stock_adjustment_fn(input).await {
                            Ok(rcpt) => {
                                qty.set(Qty::initial());
                                reason.set(String::new());
                                error.set(None);
                                receipt.set(Some(rcpt));
                                let mut res = reload;
                                res.restart();
                            }
                            Err(e) => error.set(Some(e.to_string())),
                        }
                    }
                },
                div {
                    class: if *shake.read() { "o-kind is-shaking" } else { "o-kind" },
                    role: "radiogroup",
                    "aria-label": "Tipo de movimiento",
                    for k in [MovementKind::In, MovementKind::Out, MovementKind::Adjust] {
                        button {
                            key: "{kind_slug(k)}",
                            r#type: "button",
                            role: "radio",
                            class: if qty.read().kind() == k { "o-kind__btn is-active" } else { "o-kind__btn" },
                            "aria-checked": if qty.read().kind() == k { "true" } else { "false" },
                            onclick: move |_| {
                                let cur = *qty.read();
                                qty.set(cur.with_kind(k));
                            },
                            "{kind_label(k)}"
                        }
                    }
                }
                // Three distinct zones: minus · value (opens keypad) · plus.
                // While the keypad is open this value IS the edited field:
                // typed digits show here directly and the popup highlights it.
                div {
                    class: if *keypad_open.read() { "o-step is-editing" } else { "o-step" },
                    role: "group",
                    "aria-label": "Cantidad",
                    StepButton { plus: false, glyph: "−", aria: "Restar", qty, shake }
                    button {
                        r#type: "button",
                        class: "o-step__value",
                        "aria-label": "Editar cantidad (abre teclado)",
                        "aria-live": "polite",
                        onclick: move |_| {
                            let cur = *qty.peek();
                            keypad_prev.set(cur.magnitude());
                            // Opening the keypad clears the field: the first
                            // digit replaces the old qty (5, not 15).
                            keypad_buf.set(Keypad::default());
                            keypad_open.set(true);
                        },
                        if *keypad_open.read() {
                            "{keypad_buf.read().display()}"
                        } else {
                            "{qty.read().label()}"
                        }
                    }
                    StepButton { plus: true, glyph: "+", aria: "Sumar", qty, shake }
                }
                button {
                    r#type: "button",
                    class: if reason_full.is_empty() { "o-reason-chip is-empty" } else { "o-reason-chip" },
                    "aria-label": "Editar razón o detalle",
                    title: "{reason_full}",
                    onclick: move |e| {
                        e.stop_propagation();
                        reason_draft.set(reason.peek().clone());
                        reason_open.set(true);
                    },
                    "{reason_label}"
                }
                button { class: "o-btn", r#type: "submit", "Aplicar" }
            }
            if let Some(err) = error.read().as_ref() {
                p { class: "o-error", "{err}" }
            }
            if let Some(rcpt) = receipt.read().clone() {
                div { class: "o-receipt",
                    TldrView { tldr: tldr_from_receipt(&rcpt) }
                    if !rcpt.rolled_back && !rcpt.dry_run {
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            onclick: move |_| {
                                let rid = rcpt.id.clone();
                                async move {
                                    match undo_receipt_fn(
                                        rid,
                                        UndoInput {
                                            actor: "ui".into(),
                                            reason: "deshacer desde UI".into(),
                                        },
                                    )
                                    .await
                                    {
                                        Ok(undone) => {
                                            receipt.set(Some(undone));
                                            let mut res = reload;
                                            res.restart();
                                        }
                                        Err(e) => error.set(Some(e.to_string())),
                                    }
                                }
                            },
                            "Deshacer"
                        }
                    }
                }
            }
        }
        if *details_open.read() {
            div {
                class: "o-popup-backdrop",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Detalles de {product.name}",
                onclick: move |_| details_open.set(false),
                div {
                    class: "o-popup",
                    onclick: move |e| e.stop_propagation(),
                    h3 { class: "o-popup__title", "{product.name}" }
                    dl { class: "o-popup__facts",
                        div { dt { "SKU" } dd { "{product.sku}" } }
                        div { dt { "Categoría" } dd { "{category_label}" } }
                        div { dt { "Proveedor" } dd { "{supplier_label}" } }
                        div { dt { "Stock" } dd { "{product.stock} / mín {product.min_stock}" } }
                        div { dt { "Precio" } dd { "{price_label}" } }
                    }
                    div { class: "o-popup__actions",
                        Link {
                            to: Route::InventoryDetail { id: product.id.clone() },
                            class: "o-btn o-btn--primary",
                            onclick: move |_| details_open.set(false),
                            "Ver producto"
                        }
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            onclick: move |_| details_open.set(false),
                            "Cerrar"
                        }
                    }
                }
            }
        }
        if *reason_open.read() {
            div {
                class: "o-popup-backdrop",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Razón o detalle",
                onclick: move |_| reason_open.set(false),
                div {
                    class: "o-popup o-popup--input",
                    onclick: move |e| e.stop_propagation(),
                    h3 { class: "o-popup__title", "Razón o detalle" }
                    input {
                        class: "o-popup__input",
                        r#type: "text",
                        placeholder: "motivo del ajuste",
                        "aria-label": "Razón o detalle",
                        autofocus: true,
                        value: "{reason_draft}",
                        oninput: move |e| reason_draft.set(e.value()),
                    }
                    div { class: "o-popup__actions",
                        button {
                            class: "o-btn o-btn--primary",
                            r#type: "button",
                            onclick: move |_| {
                                reason.set(reason_draft.read().trim().to_string());
                                reason_open.set(false);
                            },
                            "Guardar"
                        }
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            onclick: move |_| reason_open.set(false),
                            "Cancelar"
                        }
                    }
                }
            }
        }
        if *keypad_open.read() {
            KeypadPopup { buf: keypad_buf, qty, open: keypad_open, prev: keypad_prev }
        }
        if *lightbox.read() {
            div {
                class: "o-lightbox",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Imagen de {product.name}",
                onclick: move |_| lightbox.set(false),
                div {
                    class: "o-lightbox__panel",
                    onclick: move |e| e.stop_propagation(),
                    div { class: "o-lightbox__stage",
                        span { class: "o-thumb__ph", "{product.name.chars().next().unwrap_or('?')}" }
                        img {
                            class: "o-lightbox__img",
                            style: "transform: scale({zoom});",
                            src: if *use_orig.read() {
                                format!("/api/v1/inventory/products/{}/image/original", product.id)
                            } else {
                                format!("/api/v1/inventory/products/{}/image/zoom", product.id)
                            },
                            alt: "{product.name}",
                        }
                    }
                    div { class: "o-lightbox__ctrl",
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            "aria-label": "Reducir",
                            onclick: move |_| {
                                let z = (*zoom.peek() - 0.5).max(1.0);
                                zoom.set(z);
                            },
                            "−"
                        }
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            "aria-label": "Ampliar",
                            onclick: move |_| {
                                let z = (*zoom.peek() + 0.5).min(5.0);
                                zoom.set(z);
                            },
                            "+"
                        }
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            onclick: move |_| {
                                use_orig.set(true);
                                let z = (*zoom.peek()).max(2.0);
                                zoom.set(z);
                            },
                            "Original"
                        }
                        span { class: "o-lightbox__zoom", "{zoom.read():.1}x" }
                        button {
                            class: "o-btn o-btn--ghost",
                            r#type: "button",
                            onclick: move |_| lightbox.set(false),
                            "Cerrar ×"
                        }
                    }
                }
            }
        }
    }
}

fn kind_label(k: MovementKind) -> &'static str {
    match k {
        MovementKind::In => "In",
        MovementKind::Out => "Out",
        MovementKind::Adjust => "Adjust",
    }
}

fn kind_slug(k: MovementKind) -> &'static str {
    match k {
        MovementKind::In => "in",
        MovementKind::Out => "out",
        MovementKind::Adjust => "adjust",
    }
}

#[component]
fn StepButton(
    plus: bool,
    glyph: &'static str,
    aria: &'static str,
    qty: Signal<Qty>,
    shake: Signal<bool>,
) -> Element {
    let mut qty = qty;
    let mut shake = shake;

    let step = move |_: MouseEvent| {
        let cur = *qty.peek();
        let res = if plus { cur.plus() } else { cur.minus() };
        qty.set(res.qty);
        if res.flipped {
            shake.set(true);
            spawn(async move {
                sleep_ms(350).await;
                shake.set(false);
            });
        }
    };

    rsx! {
        button {
            r#type: "button",
            class: if plus { "o-step__btn o-step__btn--plus" } else { "o-step__btn o-step__btn--minus" },
            "aria-label": aria,
            onclick: step,
            "{glyph}"
        }
    }
}

#[component]
fn KeypadPopup(
    buf: Signal<Keypad>,
    qty: Signal<Qty>,
    open: Signal<bool>,
    prev: Signal<i32>,
) -> Element {
    let buf = buf;
    let mut qty = qty;
    let mut open = open;

    // Anchor the popup to the edited field (which is highlighted): below the
    // field when there is room, otherwise above it. Re-run on resize/scroll.
    use_effect(|| {
        spawn(async move {
            let _ = document::eval(
                r#"
                (() => {
                    const pop = document.querySelector('.o-keypad');
                    const anchor = document.querySelector('.o-step.is-editing');
                    if (!pop || !anchor) return;
                    const place = () => {
                        const r = anchor.getBoundingClientRect();
                        const pr = pop.getBoundingClientRect();
                        const gap = 8, pad = 8;
                        const below = r.bottom + gap + pr.height <= window.innerHeight - pad;
                        const top = below ? r.bottom + gap : Math.max(pad, r.top - gap - pr.height);
                        const left = Math.min(window.innerWidth - pr.width - pad,
                                              Math.max(pad, r.left + r.width / 2 - pr.width / 2));
                        pop.style.top = Math.round(top) + 'px';
                        pop.style.left = Math.round(left) + 'px';
                        pop.dataset.side = below ? 'below' : 'above';
                        pop.dataset.anchor = Math.round(r.left + r.width / 2) + ',' + Math.round(below ? r.bottom : r.top);
                    };
                    place();
                    window.addEventListener('resize', place);
                    window.addEventListener('scroll', place, true);
                })();
                "#,
            )
            .await;
        });
    });

    // Typing edits the same field value live, keeping the current kind/sign.
    let mut sync_qty = move |b: &Keypad| {
        let v = b.value();
        if v >= 1 {
            let cur = *qty.peek();
            qty.set(cur.with_magnitude(v));
        }
    };

    rsx! {
        div {
            class: "o-keypad-backdrop",
            onclick: move |_| open.set(false),
            div {
                class: "o-keypad",
                role: "dialog",
                "aria-label": "Teclado de cantidad",
                onclick: move |e| e.stop_propagation(),
                header { class: "o-keypad__head",
                    span { class: "o-keypad__hint", "Cantidad" }
                }
                div { class: "o-keypad__grid",
                    for d in [1u8, 2, 3, 4, 5, 6, 7, 8, 9] {
                        button {
                            key: "d{d}",
                            r#type: "button",
                            class: "o-keypad__key",
                            onclick: move |_| {
                                let mut b = buf;
                                let mut cur = b.peek().clone();
                                cur.push_digit(d);
                                b.set(cur.clone());
                                sync_qty(&cur);
                            },
                            "{d}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "o-keypad__key",
                        onclick: move |_| {
                            let mut b = buf;
                            let mut cur = b.peek().clone();
                            cur.push_thousand();
                            b.set(cur.clone());
                            sync_qty(&cur);
                        },
                        "000"
                    }
                    button {
                        r#type: "button",
                        class: "o-keypad__key",
                        onclick: move |_| {
                            let mut b = buf;
                            let mut cur = b.peek().clone();
                            cur.push_digit(0);
                            b.set(cur.clone());
                            sync_qty(&cur);
                        },
                        "0"
                    }
                    button {
                        r#type: "button",
                        class: "o-keypad__key o-keypad__key--muted",
                        "aria-label": "Borrar",
                        onclick: move |_| {
                            let mut b = buf;
                            let mut cur = b.peek().clone();
                            cur.backspace();
                            b.set(cur.clone());
                            sync_qty(&cur);
                        },
                        "⌫"
                    }
                }
                footer { class: "o-keypad__actions",
                    button {
                        r#type: "button",
                        class: "o-btn o-btn--ghost",
                        onclick: move |_| {
                            let cur = *qty.peek();
                            qty.set(cur.with_magnitude(*prev.peek()));
                            open.set(false);
                        },
                        "Cancelar"
                    }
                    button {
                        r#type: "button",
                        class: "o-btn o-btn--primary",
                        disabled: !buf.read().is_applyable(),
                        onclick: move |_| {
                            let cur = *qty.peek();
                            qty.set(cur.with_magnitude(buf.peek().value()));
                            open.set(false);
                        },
                        "Aplicar"
                    }
                }
            }
        }
    }
}

#[component]
pub fn InventoryDetail(id: String) -> Element {
    let id_product = id.clone();
    let product = use_resource(move || {
        let id = id_product.clone();
        async move { get_product_fn(id).await }
    });
    let id_moves = id.clone();
    let movements = use_resource(move || {
        let id = id_moves.clone();
        async move { list_movements_fn(id).await }
    });
    let id_img = id.clone();
    let image_ids = use_resource(move || {
        let id = id_img.clone();
        async move { list_image_ids_fn().await.map(|ids| ids.contains(&id)) }
    });
    let has_image = image_ids
        .read()
        .as_ref()
        .cloned()
        .and_then(|r| r.ok())
        .unwrap_or(false);

    // Image upload: raw file → server optimization (webp thumb + ≤1MB XL +
    // original copy) → preview refresh. Bound once in JS.
    let id_upload = id.clone();
    use_effect(move || {
        let pid = id_upload.clone();
        spawn(async move {
            let pid_json = serde_json::to_string(&pid).unwrap_or_else(|_| "\"\"".into());
            let js = format!(
                r#"
                (() => {{
                    const pid = {pid_json};
                    const input = document.getElementById('o-prod-img-input');
                    const status = document.getElementById('o-prod-img-status');
                    const preview = document.getElementById('o-prod-img-preview');
                    const pick = document.getElementById('o-prod-img-pick');
                    if (pick && !pick.dataset.bound) {{
                        pick.dataset.bound = '1';
                        pick.addEventListener('click', () => input && input.click());
                    }}
                    if (input && !input.dataset.bound) {{
                        input.dataset.bound = '1';
                        input.addEventListener('change', async () => {{
                            const f = input.files && input.files[0];
                            if (!f) return;
                            if (status) status.textContent = 'Optimizando…';
                            try {{
                                const r = await fetch('/api/v1/inventory/products/' + encodeURIComponent(pid) + '/image', {{
                                    method: 'POST', credentials: 'include',
                                    headers: {{ 'Content-Type': f.type || 'image/png' }}, body: f,
                                }});
                                const data = await r.json().catch(() => ({{}}));
                                if (!r.ok) {{
                                    if (status) status.textContent = data.error || ('Error ' + r.status);
                                    return;
                                }}
                                if (status) status.textContent = 'Optimizada · mini ' + data.bytes.thumb + ' B · XL ' + data.bytes.xl + ' B · original ' + data.bytes.original + ' B';
                                const src = '/api/v1/inventory/products/' + encodeURIComponent(pid) + '/image/thumb?t=' + Date.now();
                                if (preview) {{
                                    preview.style.opacity = '1';
                                    preview.src = src;
                                }} else {{
                                    const stage = document.getElementById('o-prod-img-stage');
                                    if (stage) {{
                                        const img = document.createElement('img');
                                        img.id = 'o-prod-img-preview';
                                        img.className = 'o-detail__thumb';
                                        img.alt = 'Imagen del producto';
                                        img.src = src;
                                        stage.appendChild(img);
                                    }}
                                }}
                            }} catch (e) {{
                                if (status) status.textContent = 'Error de red';
                            }}
                        }});
                    }}
                }})();
                "#
            );
            let _ = document::eval(&js).await;
        });
    });

    rsx! {
        section { class: "o-card",
            header { class: "o-card__head",
                h2 { class: "o-card__title", "Detalle de producto" }
                Link { to: Route::Inventory {}, class: "o-btn o-btn--ghost", "← Inventario" }
            }
            div { class: "o-card__body o-detail",
                match product.read().as_ref() {
                    Some(Ok(p)) => rsx! {
                        div { class: "o-detail__grid",
                            div { class: "o-detail__row", span { class: "o-card__meta", "SKU" } strong { "{p.sku}" } }
                            div { class: "o-detail__row", span { class: "o-card__meta", "Nombre" } strong { "{p.name}" } }
                            div { class: "o-detail__row", span { class: "o-card__meta", "Precio" } strong { "{p.price_cents} ¢" } }
                            div { class: "o-detail__row", span { class: "o-card__meta", "Stock" } strong { "{p.stock}" } }
                            div { class: "o-detail__row", span { class: "o-card__meta", "Stock mínimo" } strong { "{p.min_stock}" } }
                            div { class: "o-detail__row", span { class: "o-card__meta", "Categoría" } strong { "{p.category.clone().unwrap_or_else(|| \"—\".into())}" } }
                            div { class: "o-detail__row", span { class: "o-card__meta", "Proveedor" } strong { "{p.supplier.clone().unwrap_or_else(|| \"—\".into())}" } }
                            if p.is_low_stock() {
                                div { class: "o-detail__row", span { class: "o-badge o-badge--low", "Stock bajo · reponer" } }
                            }
                        }
                    },
                    Some(Err(e)) => rsx! { p { class: "o-error", "Error: {e}" } },
                    None => rsx! { p { "Cargando…" } },
                }
                div { class: "o-prod-img",
                    div { class: "o-prod-img__stage", id: "o-prod-img-stage",
                        span { class: "o-thumb__ph", "◈" }
                        if has_image {
                            img {
                                id: "o-prod-img-preview",
                                class: "o-detail__thumb",
                                src: "/api/v1/inventory/products/{id}/image/thumb",
                                alt: "Imagen del producto",
                            }
                        }
                    }
                    div { class: "o-prod-img__side",
                        button { id: "o-prod-img-pick", class: "o-btn o-btn--ghost", r#type: "button", "Subir imagen" }
                        input {
                            id: "o-prod-img-input",
                            r#type: "file",
                            accept: "image/*",
                            class: "o-sr-only",
                            "aria-label": "Subir imagen del producto",
                        }
                        span { id: "o-prod-img-status", class: "o-card__meta",
                            "Se valida y optimiza: thumb webp + XL ≤1MB + original para zoom."
                        }
                    }
                }
            }
        }
        section { class: "o-card o-card--fill",
            header { class: "o-card__head",
                h2 { class: "o-card__title", "Movimientos" }
            }
            div { class: "o-card__body o-card__body--fill",
                match movements.read().as_ref() {
                    Some(Ok(list)) if list.is_empty() => rsx! { p { "Sin movimientos." } },
                    Some(Ok(list)) => rsx! {
                        ul { class: "o-list o-list--scroll",
                            for m in list {
                                MovementRow { movement: m.clone() }
                            }
                        }
                    },
                    Some(Err(e)) => rsx! { p { class: "o-error", "Error: {e}" } },
                    None => rsx! { p { "Cargando…" } },
                }
            }
        }
    }
}

#[component]
fn MovementRow(movement: StockMovement) -> Element {
    let delta = if movement.qty > 0 {
        format!("+{}", movement.qty)
    } else {
        movement.qty.to_string()
    };
    let at = movement.at.format("%Y-%m-%d %H:%M").to_string();
    rsx! {
        li { class: "o-card o-card--row",
            div { class: "o-card__body",
                strong { "{kind_sign(movement.kind)} {delta}" }
                span { class: "o-card__meta", "{movement.reason}" }
                span { class: "o-card__meta", "{at}" }
            }
        }
    }
}

fn kind_sign(k: MovementKind) -> &'static str {
    match k {
        MovementKind::In => "In",
        MovementKind::Out => "Out",
        MovementKind::Adjust => "Adjust",
    }
}

/// Mobile-friendly option picker: tap opens the list; press, hold and drag
/// (horizontal or vertical) cycles options live; release selects.
#[component]
fn OptionPicker(
    icon: String,
    label: String,
    placeholder: String,
    mut value: Signal<String>,
    options: Vec<(String, String)>,
) -> Element {
    let mut open = use_signal(|| false);
    let mut pressed = use_signal(|| false);
    let mut holding = use_signal(|| false);
    let mut start = use_signal(|| (0.0f64, 0.0f64, 0usize));

    let current_label = options
        .iter()
        .find(|(v, _)| *v == value())
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| placeholder.clone());

    let field_class = if *open.read() {
        "o-picker__field is-open"
    } else if value().is_empty() {
        "o-picker__field is-empty"
    } else {
        "o-picker__field"
    };

    rsx! {
        div { class: "o-field o-field--picker",
            span { class: "o-field__ghost",
                span { class: "o-field__sym", "aria-hidden": "true", "{icon}" }
                "{label}"
            }
            button {
                r#type: "button",
                class: "{field_class}",
                "aria-label": "{label}: {current_label}",
                "aria-haspopup": "listbox",
                "aria-expanded": if *open.read() { "true" } else { "false" },
                onpointerdown: {
                    let opts = options.clone();
                    let cur = value.peek().clone();
                    let base = opts.iter().position(|(v, _)| *v == cur).unwrap_or(0);
                    move |e: Event<PointerData>| {
                        let c = e.data().coordinates().client();
                        start.set((c.x, c.y, base));
                        pressed.set(true);
                        holding.set(false);
                        let pressed = pressed;
                        let mut holding = holding;
                        spawn(async move {
                            sleep_ms(200).await;
                            if *pressed.peek() {
                                holding.set(true);
                            }
                        });
                    }
                },
                onpointermove: {
                    let opts = options.clone();
                    let mut value = value;
                    let mut holding = holding;
                    move |e: Event<PointerData>| {
                        if !*pressed.peek() || opts.is_empty() {
                            return;
                        }
                        let c = e.data().coordinates().client();
                        let (sx, sy, base) = start();
                        let dx = c.x - sx;
                        let dy = c.y - sy;
                        if dx.abs() < 14.0 && dy.abs() < 14.0 && !*holding.peek() {
                            return;
                        }
                        holding.set(true);
                        let delta = if dx.abs() >= dy.abs() { dx } else { -dy };
                        let steps = (delta / 30.0).round() as isize;
                        let idx = (base as isize + steps)
                            .clamp(0, opts.len() as isize - 1) as usize;
                        value.set(opts[idx].0.clone());
                    }
                },
                onpointerup: move |_e| {
                    pressed.set(false);
                    if *holding.peek() {
                        holding.set(false);
                        open.set(false);
                    } else {
                        let cur_open = *open.peek();
                        open.set(!cur_open);
                    }
                },
                onpointercancel: move |_| {
                    pressed.set(false);
                    holding.set(false);
                },
                span { class: "o-picker__value", "{current_label}" }
                span { class: "o-picker__hint", "aria-hidden": "true", "↕" }
            }
            if *open.read() {
                div {
                    class: "o-popup-backdrop",
                    role: "dialog",
                    "aria-modal": "true",
                    "aria-label": "{label}",
                    onclick: move |_| open.set(false),
                    div {
                        class: "o-popup o-popup--options",
                        onclick: move |e| e.stop_propagation(),
                        h3 { class: "o-popup__title", "{label}" }
                        div { class: "o-options", role: "listbox",
                            for (v, l) in options.iter() {
                                button {
                                    key: "{v}",
                                    r#type: "button",
                                    role: "option",
                                    class: if value() == *v { "o-option is-selected" } else { "o-option" },
                                    "aria-selected": if value() == *v { "true" } else { "false" },
                                    onclick: {
                                        let vv = v.clone();
                                        move |_| {
                                            value.set(vv.clone());
                                            open.set(false);
                                        }
                                    },
                                    span { "{l}" }
                                    if value() == *v {
                                        span { class: "o-option__check", "aria-hidden": "true", "✓" }
                                    }
                                }
                            }
                        }
                        p { class: "o-popup__hint", "Toca una opción o mantén y arrastra para cambiar." }
                    }
                }
            }
        }
    }
}

#[component]
pub fn InventoryNew() -> Element {
    let nav = use_navigator();
    let mut sku = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut price_cents = use_signal(|| 0i64);
    let mut price_display = use_signal(String::new);
    let mut stock = use_signal(|| 0i32);
    let mut min_stock = use_signal(|| 0i32);
    let category = use_signal(String::new);
    let supplier = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);
    let categories = use_resource(|| async { list_categories_fn().await });
    let suppliers = use_resource(|| async { list_suppliers_fn().await });

    let category_options = match categories.read().as_ref() {
        Some(Ok(list)) => {
            let mut v = vec![(String::new(), "Sin categoría".to_string())];
            v.extend(list.iter().map(|c| (c.slug.clone(), c.name.clone())));
            v
        }
        _ => vec![(String::new(), "Sin categoría".to_string())],
    };
    let supplier_options = match suppliers.read().as_ref() {
        Some(Ok(list)) => {
            let mut v = vec![(String::new(), "Sin proveedor".to_string())];
            v.extend(list.iter().map(|s| (s.id.clone(), s.name.clone())));
            v
        }
        _ => vec![(String::new(), "Sin proveedor".to_string())],
    };
    let stock_display = if *stock.read() == 0 {
        String::new()
    } else {
        stock.read().to_string()
    };
    let min_display = if *min_stock.read() == 0 {
        String::new()
    } else {
        min_stock.read().to_string()
    };

    rsx! {
        section { class: "o-card",
            header { class: "o-card__head",
                h2 { class: "o-card__title", "Nuevo producto" }
            }
            div { class: "o-card__body",
                form {
                    onsubmit: move |e| {
                        e.prevent_default();
                        let cat = category.read().clone();
                        let sup = supplier.read().clone();
                        let new = NewProduct {
                            sku: sku.read().trim().to_string(),
                            name: name.read().trim().to_string(),
                            price_cents: *price_cents.read(),
                            stock: *stock.read(),
                            min_stock: *min_stock.read(),
                            category: if cat.is_empty() { None } else { Some(cat) },
                            supplier: if sup.is_empty() { None } else { Some(sup) },
                        };
                        async move {
                            match create_product_fn(new).await {
                                Ok(_) => { nav.push(Route::Inventory {}); }
                                Err(e) => { error.set(Some(e.to_string())); }
                            }
                        }
                    },
                    class: "o-form o-form--product",
                    label { class: "o-field",
                        span { class: "o-field__ghost",
                            span { class: "o-field__sym", "aria-hidden": "true", "#" }
                            "SKU"
                        }
                        input {
                            placeholder: "A001",
                            autocomplete: "off",
                            autocapitalize: "characters",
                            value: "{sku}",
                            oninput: move |e| sku.set(e.value()),
                        }
                    }
                    label { class: "o-field",
                        span { class: "o-field__ghost",
                            span { class: "o-field__sym", "aria-hidden": "true", "Aa" }
                            "Nombre"
                        }
                        input {
                            placeholder: "Coca-Cola 350ml",
                            autocomplete: "off",
                            value: "{name}",
                            oninput: move |e| name.set(e.value()),
                        }
                    }
                    label { class: "o-field",
                        span { class: "o-field__ghost",
                            span { class: "o-field__sym", "aria-hidden": "true", "$" }
                            "Precio"
                        }
                        input {
                            r#type: "text",
                            inputmode: "numeric",
                            placeholder: "0",
                            title: "Pesos colombianos (se formatea automáticamente)",
                            "aria-label": "Precio en pesos",
                            value: "{price_display}",
                            oninput: move |e| {
                                let raw = e.value();
                                let digits: String =
                                    raw.chars().filter(|c| c.is_ascii_digit()).collect();
                                if digits.is_empty() {
                                    price_cents.set(0);
                                    price_display.set(String::new());
                                } else {
                                    let pesos = parse_price_pesos(&digits);
                                    price_cents.set(pesos.saturating_mul(100));
                                    price_display.set(format_thousands(pesos));
                                }
                            },
                        }
                    }
                    div { class: "o-field-row",
                        label { class: "o-field",
                            span { class: "o-field__ghost",
                                span { class: "o-field__sym", "aria-hidden": "true", "▣" }
                                "Stock"
                            }
                            input {
                                r#type: "text",
                                inputmode: "numeric",
                                placeholder: "0",
                                "aria-label": "Stock",
                                value: "{stock_display}",
                                oninput: move |e| {
                                    let digits: String = e
                                        .value()
                                        .chars()
                                        .filter(|c| c.is_ascii_digit())
                                        .collect();
                                    let n = digits.parse::<i32>().unwrap_or(0).max(0);
                                    stock.set(n.min(1_000_000));
                                },
                            }
                        }
                        label { class: "o-field",
                            span { class: "o-field__ghost",
                                span { class: "o-field__sym", "aria-hidden": "true", "⚠" }
                                "Mín."
                            }
                            input {
                                r#type: "text",
                                inputmode: "numeric",
                                placeholder: "0",
                                "aria-label": "Stock mínimo",
                                value: "{min_display}",
                                oninput: move |e| {
                                    let digits: String = e
                                        .value()
                                        .chars()
                                        .filter(|c| c.is_ascii_digit())
                                        .collect();
                                    let n = digits.parse::<i32>().unwrap_or(0).max(0);
                                    min_stock.set(n.min(1_000_000));
                                },
                            }
                        }
                    }
                    OptionPicker {
                        icon: "◈".to_string(),
                        label: "Categoría".to_string(),
                        placeholder: "Sin categoría".to_string(),
                        value: category,
                        options: category_options,
                    }
                    OptionPicker {
                        icon: "⌂".to_string(),
                        label: "Proveedor".to_string(),
                        placeholder: "Sin proveedor".to_string(),
                        value: supplier,
                        options: supplier_options,
                    }
                    button { class: "o-btn o-btn--primary", r#type: "submit", "Crear" }
                    if let Some(err) = error.read().as_ref() {
                        p { class: "o-error", "{err}" }
                    }
                }
            }
        }
    }
}

/// Cross-platform sleep: real timer on the wasm client; never completes on
/// the server/SSR (event handlers do not run there).
async fn sleep_ms(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ms;
        std::future::pending::<()>().await;
    }
}
