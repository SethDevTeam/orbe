//! Orb + TLDR feedback components (D17/D18, SPEC C22).
//!
//! The orb renders its deterministic `OrbState` (feeling class + activity
//! animation + progress ring) and always announces via `aria-live`. Sound and
//! haptic feedback are opt-in (checkbox, default off). The TLDR component
//! renders the fixed response order: 1-line headline + action, expandable
//! steps/evidence, then confidence/latency/cost badges.

use dioxus::prelude::*;

use crate::core::{confidence_label, OrbActivity, OrbFeel, OrbState, Tldr};

fn feel_slug(f: OrbFeel) -> &'static str {
    match f {
        OrbFeel::Calm => "calm",
        OrbFeel::Warm => "warm",
        OrbFeel::Curious => "curious",
        OrbFeel::Unsure => "unsure",
        OrbFeel::Delighted => "delighted",
        OrbFeel::Startled => "startled",
        OrbFeel::Angry => "angry",
        OrbFeel::Deflated => "deflated",
        OrbFeel::Docile => "docile",
        OrbFeel::Disdainful => "disdainful",
        OrbFeel::Neutral => "neutral",
    }
}

fn activity_slug(a: OrbActivity) -> &'static str {
    match a {
        OrbActivity::Idle => "idle",
        OrbActivity::Listening => "listening",
        OrbActivity::Thinking => "thinking",
        OrbActivity::Speaking => "speaking",
        OrbActivity::Working => "working",
    }
}

/// Expressive orb: SVG-free CSS core + progress ring, aria-live message, and
/// an opt-in sound/haptic channel (off by default).
#[component]
pub fn Orb(state: OrbState) -> Element {
    let mut sound_on = use_signal(|| false);
    let feel = feel_slug(state.feeling);
    let activity = activity_slug(state.activity);
    let message = state.message.clone();
    let message_effect = state.message.clone();
    let label = state.message.clone();
    let progress = state.progress;

    // Announce haptic + beep on state change only when the user opted in.
    use_effect(move || {
        let on = sound_on();
        let msg = message_effect.clone();
        if on {
            spawn(async move {
                let js = format!(
                    r#"
                    (() => {{
                        try {{ if (navigator.vibrate) navigator.vibrate(20); }} catch (e) {{}}
                        try {{
                            const AC = window.AudioContext || window.webkitAudioContext;
                            if (!AC) return;
                            const ac = new AC();
                            const o = ac.createOscillator();
                            const g = ac.createGain();
                            o.frequency.value = {freq};
                            g.gain.value = 0.03;
                            o.connect(g); g.connect(ac.destination);
                            o.start(); o.stop(ac.currentTime + 0.08);
                        }} catch (e) {{}}
                    }})();
                    "#,
                    freq = match msg.as_str() {
                        "Listo" => 880,
                        "Necesita tu decisión" => 440,
                        _ => 660,
                    }
                );
                let _ = document::eval(&js).await;
            });
        }
    });

    rsx! {
        div { class: "o-orb-wrap",
            div {
                class: "o-orb o-orb--{feel} o-orb--{activity}",
                role: "img",
                "aria-label": "Orbe: {label}",
                div { class: "o-orb__core" }
                if progress {
                    div { class: "o-orb__ring", "aria-hidden": "true" }
                }
            }
            span { class: "o-orb__message", "aria-live": "polite", "aria-atomic": "true", "{message}" }
            label { class: "o-orb__sound",
                input {
                    r#type: "checkbox",
                    checked: "{sound_on}",
                    onchange: move |e| sound_on.set(e.checked()),
                }
                " sonido + háptico"
            }
        }
    }
}

/// TLDR response: 1-line result + action, expandable steps/evidence, and the
/// confidence / latency / cost badges (D18).
#[component]
pub fn TldrView(tldr: Tldr) -> Element {
    rsx! {
        section { class: "o-tldr",
            p { class: "o-tldr__headline", "aria-live": "polite",
                strong { "{tldr.headline}" }
                if let Some(a) = tldr.action.as_ref() {
                    span { class: "o-tldr__action", " · {a}" }
                }
            }
            details { class: "o-tldr__details",
                summary { "Detalle" }
                ul { class: "o-tldr__steps",
                    for s in tldr.steps.iter() {
                        li { key: "{s}", "{s}" }
                    }
                }
                div { class: "o-tldr__meta",
                    if let Some(b) = tldr.confidence_band {
                        span { class: "o-badge", "{confidence_label(b)}" }
                    }
                    if let Some(c) = tldr.confidence {
                        span { class: "o-badge", "confianza {c:.2}" }
                    }
                    if let Some(ms) = tldr.latency_ms {
                        span { class: "o-badge", "{ms} ms" }
                    }
                    if let Some(cost) = tldr.cost_label.as_ref() {
                        span { class: "o-badge", "{cost}" }
                    }
                }
            }
        }
    }
}
