//! Inventory page · list + create + adjust.

use dioxus::prelude::*;

use crate::core::{MovementKind, NewProduct, Product};
use crate::ui::qty::{Keypad, Qty};
use crate::ui::server_fns::{
    adjust_stock as adjust_stock_fn, create_product as create_product_fn,
    list_products as list_products_fn,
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
}

/// App chrome — rendered around the matched route (Dioxus `#[layout]`).
#[component]
pub fn Shell() -> Element {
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
                }
            }
            main { class: "o-main",
                Outlet::<Route> {}
            }
        }
    }
}

#[component]
pub fn Home() -> Element {
    rsx! { p { "Bienvenido a Orbe." } }
}

#[component]
pub fn Inventory() -> Element {
    let products = use_resource(|| async { list_products_fn().await });

    rsx! {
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

#[component]
fn ProductList(items: Vec<Product>, reload: ProductsResource) -> Element {
    rsx! {
        ul { class: "o-list o-list--scroll",
            for p in items {
                ProductCard { product: p, reload }
            }
        }
    }
}

#[component]
fn ProductCard(product: Product, reload: ProductsResource) -> Element {
    let mut qty = use_signal(Qty::initial);
    let shake = use_signal(|| false);
    let keypad_open = use_signal(|| false);
    let keypad_buf = use_signal(Keypad::default);
    let mut reason = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);

    let pid = product.id.clone();

    rsx! {
        li { class: "o-card o-card--row o-stock-row",
            div { class: "o-card__body",
                strong { "{product.sku}" }
                span { class: "o-card__meta", "{product.name}" }
                span { class: "o-card__meta", "stock={product.stock}" }
            }
            form {
                class: "o-form o-form--inline o-stock-form",
                onsubmit: move |e| {
                    e.prevent_default();
                    let cur = *qty.read();
                    let r = reason.read().clone();
                    let pid2 = pid.clone();
                    async move {
                        match adjust_stock_fn(pid2, cur.kind(), cur.delta(), r).await {
                            Ok(_) => {
                                qty.set(Qty::initial());
                                reason.set(String::new());
                                error.set(None);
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
                div { class: "o-step", role: "group", "aria-label": "Cantidad",
                    StepHalf { plus: false, glyph: "−", aria: "Restar", qty, shake, keypad_open, keypad_buf }
                    StepHalf { plus: true, glyph: "+", aria: "Sumar", qty, shake, keypad_open, keypad_buf }
                    span { class: "o-step__value", "aria-live": "polite", "{qty.read().label()}" }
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
        }
        if *keypad_open.read() {
            KeypadPopup { buf: keypad_buf, qty, open: keypad_open }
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
fn StepHalf(
    plus: bool,
    glyph: &'static str,
    aria: &'static str,
    qty: Signal<Qty>,
    shake: Signal<bool>,
    keypad_open: Signal<bool>,
    keypad_buf: Signal<Keypad>,
) -> Element {
    let mut qty = qty;
    let mut shake = shake;
    let mut keypad_open = keypad_open;
    let mut keypad_buf = keypad_buf;
    let mut hold_token = use_signal(|| 0u64);
    let mut hold_active = use_signal(|| false);
    let mut held = use_signal(|| false);
    let mut suppress_click = use_signal(|| false);

    // Press starts a 500 ms hold timer; releasing earlier steps on click.
    let start_hold = move |_: PointerEvent| {
        let tok = *hold_token.peek() + 1;
        hold_token.set(tok);
        hold_active.set(true);
        held.set(false);
        suppress_click.set(false);
        spawn(async move {
            sleep_ms(500).await;
            if *hold_token.peek() == tok && *hold_active.peek() {
                held.set(true);
                let cur = *qty.peek();
                keypad_buf.set(Keypad::with_value(cur.magnitude()));
                keypad_open.set(true);
            }
        });
    };

    // Releasing invalidates the timer. After a hold, the following click is swallowed.
    let end_hold = move |_: PointerEvent| {
        hold_active.set(false);
        let tok = *hold_token.peek() + 1;
        hold_token.set(tok);
        if *held.peek() {
            held.set(false);
            suppress_click.set(true);
        }
    };

    let cancel_hold = move |_: PointerEvent| {
        hold_active.set(false);
        let tok = *hold_token.peek() + 1;
        hold_token.set(tok);
    };

    let step = move |_: MouseEvent| {
        if *suppress_click.peek() {
            suppress_click.set(false);
            return;
        }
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
            class: if plus { "o-step__half o-step__half--plus" } else { "o-step__half o-step__half--minus" },
            "aria-label": aria,
            onpointerdown: start_hold,
            onpointerup: end_hold,
            onpointercancel: cancel_hold,
            onpointerleave: cancel_hold,
            onclick: step,
            "{glyph}"
        }
    }
}

#[component]
fn KeypadPopup(buf: Signal<Keypad>, qty: Signal<Qty>, open: Signal<bool>) -> Element {
    let buf = buf;
    let mut qty = qty;
    let mut open = open;

    rsx! {
        div {
            class: "o-keypad-backdrop",
            onclick: move |_| open.set(false),
            div {
                class: "o-keypad",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Cantidad personalizada",
                onclick: move |e| e.stop_propagation(),
                header { class: "o-keypad__head",
                    span { class: "o-keypad__hint", "Cantidad personalizada" }
                    output { class: "o-keypad__display", "aria-live": "polite", "{buf.read().display()}" }
                }
                div { class: "o-keypad__grid",
                    for d in [1u8, 2, 3, 4, 5, 6, 7, 8, 9] {
                        button {
                            key: "d{d}",
                            r#type: "button",
                            class: "o-keypad__key",
                            onclick: move |_| { let mut b = buf; b.write().push_digit(d); },
                            "{d}"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "o-keypad__key",
                        onclick: move |_| { let mut b = buf; b.write().push_thousand(); },
                        "000"
                    }
                    button {
                        r#type: "button",
                        class: "o-keypad__key",
                        onclick: move |_| { let mut b = buf; b.write().push_digit(0); },
                        "0"
                    }
                    button {
                        r#type: "button",
                        class: "o-keypad__key o-keypad__key--muted",
                        "aria-label": "Borrar",
                        onclick: move |_| { let mut b = buf; b.write().backspace(); },
                        "⌫"
                    }
                }
                footer { class: "o-keypad__actions",
                    button {
                        r#type: "button",
                        class: "o-btn o-btn--ghost",
                        onclick: move |_| open.set(false),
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
pub fn InventoryNew() -> Element {
    let nav = use_navigator();
    let mut sku = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut price = use_signal(|| 0i64);
    let mut stock = use_signal(|| 0i32);
    let mut min_stock = use_signal(|| 0i32);
    let mut error = use_signal(|| Option::<String>::None);

    rsx! {
        section { class: "o-card",
            header { class: "o-card__head",
                h2 { class: "o-card__title", "Nuevo producto" }
            }
            div { class: "o-card__body",
                form {
                    onsubmit: move |e| {
                        e.prevent_default();
                        let new = NewProduct {
                            sku: sku.read().clone(),
                            name: name.read().clone(),
                            price_cents: *price.read(),
                            stock: *stock.read(),
                            min_stock: *min_stock.read(),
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
