//! Inventory page · list + create + adjust.

use dioxus::prelude::*;

use crate::core::{
    orb_state_for_task, tldr_from_receipt, tldr_from_task, AdjustStockInput, AppContext,
    DecisionStatus, DomNode, MovementKind, NewProduct, OrbState, Product, Receipt, ResolveDecision,
    StockMovement, UndoInput,
};
use crate::flow::context::ContextRequest;
use crate::ui::feedback::{OrbOverlay, TldrView};
use crate::ui::qty::{Keypad, Qty};
use crate::ui::server_fns::{
    apply_stock_adjustment as apply_stock_adjustment_fn,
    capture_app_context as capture_app_context_fn, create_product as create_product_fn,
    get_product as get_product_fn, home as home_fn, list_alerts as list_alerts_fn,
    list_categories as list_categories_fn, list_movements as list_movements_fn,
    list_products as list_products_fn, list_suppliers as list_suppliers_fn,
    list_tasks as list_tasks_fn, new_idempotency_key as new_key_fn,
    resolve_package as resolve_package_fn, undo_receipt as undo_receipt_fn,
};

type ProductsResource = Resource<Result<Vec<Product>, ServerFnError>>;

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
                })();
                "#,
            )
            .await;
        });
    });

    rsx! {
        div { class: "o-shell",
            header { class: "o-topbar",
                h1 { class: "o-topbar__title", "Orbe" }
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
        OrbOverlay { state: orb_state, tldr: orb_tldr }
    }
}

/// Minimal test-auth login (P1): posts the password to `/api/v1/auth/login`,
/// receives the HttpOnly session cookie, then returns to the app.
#[component]
pub fn Login() -> Element {
    let mut password = use_signal(String::new);

    rsx! {
        section { class: "o-card",
            header { class: "o-card__head",
                h2 { class: "o-card__title", "Entrar" }
            }
            form {
                class: "o-form",
                onsubmit: move |e| {
                    e.prevent_default();
                    let pw = password.read().clone();
                    async move {
                        let pw_json = serde_json::to_string(&pw).unwrap_or_else(|_| "\"\"".into());
                        let js = format!(
                            r#"
                            (async () => {{
                              const out = document.getElementById('o-login-msg');
                              try {{
                                const r = await fetch('/api/v1/auth/login', {{
                                  method: 'POST', credentials: 'include',
                                  headers: {{ 'Content-Type': 'application/json' }},
                                  body: JSON.stringify({{ password: {pw_json} }})
                                }});
                                if (r.ok) {{ location.href = '/'; }}
                                else if (out) {{ out.textContent = 'Contraseña incorrecta'; }}
                              }} catch (e) {{
                                if (out) out.textContent = 'Error de red';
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
                        value: "{password}",
                        oninput: move |e| password.set(e.value()),
                    }
                }
                p { id: "o-login-msg", class: "o-error" }
                button { class: "o-btn o-btn--primary", r#type: "submit", "Entrar" }
            }
            p { class: "o-card__meta", "Auth de prueba P1: ORBE_PASSWORD (por defecto 123)." }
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
    let products = use_resource(move || {
        let q = query.read().trim().to_string();
        async move {
            let q = if q.is_empty() { None } else { Some(q) };
            list_products_fn(q).await
        }
    });
    let alerts = use_resource(|| async { list_alerts_fn().await });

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
        ContextIndicator { search: query().trim().to_string() }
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
                oninput: move |e| query.set(e.value()),
            }
            div { class: "o-card__body o-card__body--fill",
                match products.read().as_ref() {
                    Some(Ok(list)) if list.is_empty() => rsx! { p { "Sin productos." } },
                    Some(Ok(list)) => rsx! {
                        if list.len() > 4 {
                            p { class: "o-scroll-hint", "↕ Desliza la lista · {list.len()} productos" }
                        }
                        ProductList { items: list.clone(), reload: products }
                    },
                    Some(Err(e)) => rsx! { p { class: "o-error", "Error: {e}" } },
                    None => rsx! { p { "Cargando…" } },
                }
            }
        }
    }
}

/// D14 visible indicator: when the orbe reads app state, it says what it read
/// and shows the privacy line. Visual capture stays off (opt-in only).
#[component]
fn ContextIndicator(search: String) -> Element {
    let mut ctx = use_signal(|| Option::<AppContext>::None);
    let mut busy = use_signal(|| false);

    rsx! {
        div { class: "o-context",
            button {
                class: "o-btn o-context__read",
                r#type: "button",
                "aria-label": "Leer contexto de la app",
                disabled: busy(),
                onclick: move |_| {
                    let search = search.clone();
                    spawn(async move {
                        busy.set(true);
                        let req = ContextRequest {
                            route: "/inventory".into(),
                            search: (!search.trim().is_empty()).then(|| search.trim().to_string()),
                            dom: Some(DomNode {
                                role: "main".into(),
                                name: Some("Inventario".into()),
                                children: vec![],
                            }),
                            ..Default::default()
                        };
                        if let Ok(c) = capture_app_context_fn(req).await {
                            ctx.set(Some(c));
                        }
                        busy.set(false);
                    });
                },
                if busy() { "Leyendo contexto…" } else { "👁 Leer contexto" }
            }
            if let Some(c) = ctx() {
                p { class: "o-context__privacy", "role": "status", "aria-live": "polite",
                    "{c.privacy_line}"
                }
            }
        }
    }
}

#[component]
fn ProductList(items: Vec<Product>, reload: ProductsResource) -> Element {
    rsx! {
        div { class: "o-scroll-wrap", "data-more": "false",
            ul { class: "o-list o-list--scroll",
                for p in items {
                    ProductCard { product: p, reload }
                }
            }
        }
    }
}

#[component]
fn ProductCard(product: Product, reload: ProductsResource) -> Element {
    let mut qty = use_signal(Qty::initial);
    let shake = use_signal(|| false);
    let mut keypad_open = use_signal(|| false);
    let mut keypad_buf = use_signal(Keypad::default);
    let mut keypad_prev = use_signal(|| 1i32);
    let mut reason = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);
    let mut receipt = use_signal(|| Option::<Receipt>::None);

    let pid = product.id.clone();

    rsx! {
        li { class: "o-card o-card--row o-stock-row",
            div { class: "o-card__body",
                Link { to: Route::InventoryDetail { id: product.id.clone() }, class: "o-card__link",
                    strong { "{product.sku}" }
                }
                span { class: "o-card__meta", "{product.name}" }
                span { class: "o-card__meta", "stock={product.stock}" }
                if product.is_low_stock() {
                    span { class: "o-badge o-badge--low", "Stock bajo" }
                }
                if let Some(cat) = product.category.as_ref() {
                    span { class: "o-badge", "{cat}" }
                }
                if let Some(sup) = product.supplier.as_ref() {
                    span { class: "o-badge", "{sup}" }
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
                            keypad_buf.set(Keypad::with_value(cur.magnitude()));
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
                input {
                    placeholder: "razón",
                    "aria-label": "Razón",
                    value: "{reason}",
                    oninput: move |e| reason.set(e.value()),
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
        if *keypad_open.read() {
            KeypadPopup { buf: keypad_buf, qty, open: keypad_open, prev: keypad_prev }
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

#[component]
pub fn InventoryNew() -> Element {
    let nav = use_navigator();
    let mut sku = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut price = use_signal(|| 0i64);
    let mut stock = use_signal(|| 0i32);
    let mut min_stock = use_signal(|| 0i32);
    let mut category = use_signal(String::new);
    let mut supplier = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);
    let categories = use_resource(|| async { list_categories_fn().await });
    let suppliers = use_resource(|| async { list_suppliers_fn().await });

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
                            sku: sku.read().clone(),
                            name: name.read().clone(),
                            price_cents: *price.read(),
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
                    class: "o-form",
                    label { "SKU" input { value: "{sku}", oninput: move |e| sku.set(e.value()) } }
                    label { "Nombre" input { value: "{name}", oninput: move |e| name.set(e.value()) } }
                    label { "Precio (centavos)" input {
                        r#type: "number",
                        min: "0",
                        value: "{price}",
                        oninput: move |e| { if let Ok(n) = e.value().parse::<i64>() { price.set(n.max(0)); } }
                    } }
                    label { "Stock" input {
                        r#type: "number",
                        min: "0",
                        value: "{stock}",
                        oninput: move |e| { if let Ok(n) = e.value().parse::<i32>() { stock.set(n.max(0)); } }
                    } }
                    label { "Stock mínimo" input {
                        r#type: "number",
                        min: "0",
                        value: "{min_stock}",
                        oninput: move |e| { if let Ok(n) = e.value().parse::<i32>() { min_stock.set(n.max(0)); } }
                    } }
                    label { "Categoría" select {
                        value: "{category}",
                        onchange: move |e| category.set(e.value()),
                        option { value: "", "Sin categoría" }
                        match categories.read().as_ref() {
                            Some(Ok(list)) => rsx! {
                                for c in list {
                                    option { key: "{c.slug}", value: "{c.slug}", "{c.name}" }
                                }
                            },
                            _ => rsx! {},
                        }
                    } }
                    label { "Proveedor" select {
                        value: "{supplier}",
                        onchange: move |e| supplier.set(e.value()),
                        option { value: "", "Sin proveedor" }
                        match suppliers.read().as_ref() {
                            Some(Ok(list)) => rsx! {
                                for s in list {
                                    option { key: "{s.id}", value: "{s.id}", "{s.name}" }
                                }
                            },
                            _ => rsx! {},
                        }
                    } }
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
