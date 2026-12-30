//! Orb + TLDR feedback components (D17/D18, SPEC C22).
//!
//! The orb is a floating character over the app (Clippy-style): own font,
//! own popups, WebGL shader motion, click-to-open dialog, drag physics with
//! BubbleStatus-style inertia, flick/dock hide streak (6 s → 36 s → locked
//! until call or focus after 60 s), sounds + haptics on by default.
//! The TLDR component renders the fixed response order: 1-line headline +
//! action, expandable steps/evidence, confidence/latency/cost badges.

use dioxus::prelude::*;

use crate::core::{confidence_label, HelpPrompt, HelpTone, OrbActivity, OrbFeel, OrbState, Tldr};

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

/// Floating orb character: shader bubble + own popup + drag/hide physics.
#[component]
pub fn OrbOverlay(
    state: OrbState,
    tldr: Option<Tldr>,
    help: Option<HelpPrompt>,
    on_help_choice: EventHandler<String>,
) -> Element {
    let feel = feel_slug(state.feeling);
    let activity = activity_slug(state.activity);
    let message = state.message.clone();
    let data_message = state.message.clone();
    let progress = state.progress;

    use_effect(|| {
        spawn(async move {
            let _ = document::eval(ORB_JS).await;
        });
    });

    rsx! {
        div {
            id: "o-orb",
            class: "o-orb-float",
            "data-feel": "{feel}",
            "data-activity": "{activity}",
            "data-message": "{data_message}",
            "data-open": "false",
            button {
                id: "o-orb-bubble",
                r#type: "button",
                class: "o-orb o-orb--{feel} o-orb--{activity}",
                "aria-label": "Orbe: {message}. Clic para abrir; arrastra para mover o esconder.",
                canvas { id: "o-orb-shader", class: "o-orb__shader", width: "96", height: "96" }
                div { class: "o-orb__core" }
                if progress {
                    div { class: "o-orb__ring", "aria-hidden": "true" }
                }
            }
            div { id: "o-orb-popup", class: "o-orb-popup", role: "dialog", "aria-label": "Orbe",
                p { class: "o-orb-popup__msg", "{message}" }
                div { id: "o-orb-listen", class: "o-orb-listen", hidden: true,
                    span { class: "o-orb-mic", "aria-hidden": "true",
                        svg { view_box: "0 0 24 24", width: "18", height: "18", fill: "currentColor",
                            rect { x: "9", y: "3", width: "6", height: "11", rx: "3" }
                            path { d: "M5 11a7 7 0 0 0 14 0M12 18v3M8 21h8", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round" }
                        }
                    }
                    p { id: "o-orb-transcript", class: "o-orb-transcript", "Escuchando…" }
                }
                if let Some(h) = help {
                    div { class: "o-orb-help",
                        p { class: "o-orb-help__q", "{h.question}" }
                        div { class: "o-orb-help__opts",
                            // Left→right: negative/heavy … neutral … positive/idempotent.
                            for o in h.options.iter() {
                                button {
                                    key: "{o.key}",
                                    class: if o.tone == HelpTone::Negative { "o-orb-help__btn is-negative" } else if o.tone == HelpTone::Positive { "o-orb-help__btn is-positive" } else { "o-orb-help__btn is-neutral" },
                                    r#type: "button",
                                    title: "{o.detail}",
                                    onclick: {
                                        let key = o.key.clone();
                                        move |_| on_help_choice.call(key.clone())
                                    },
                                    "{o.label}"
                                }
                            }
                        }
                    }
                }
                if let Some(t) = tldr {
                    p { class: "o-orb-popup__headline", "{t.headline}" }
                    if let Some(a) = t.action.as_ref() {
                        span { class: "o-orb-popup__action", "{a}" }
                    }
                    ul { class: "o-orb-popup__steps",
                        for s in t.steps.iter() {
                            li { key: "{s}", "{s}" }
                        }
                    }
                    div { class: "o-orb-popup__meta",
                        if let Some(b) = t.confidence_band {
                            span { "{confidence_label(b)}" }
                        }
                        if let Some(ms) = t.latency_ms {
                            span { " · {ms} ms" }
                        }
                        if let Some(cost) = t.cost_label.as_ref() {
                            span { " · {cost}" }
                        }
                    }
                }
            }
            p { id: "o-orb-live", class: "o-sr-only", "aria-live": "polite", "aria-atomic": "true", "{message}" }
            button {
                id: "o-orb-call",
                r#type: "button",
                class: "o-orb-call",
                hidden: true,
                "Llamar al orbe"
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

/// Self-contained orb behaviour: shader, sound/haptics, click popup, drag
/// physics and hide streak. Mirrors `core::orb` (6 s / 36 s / locked 60 s).
const ORB_JS: &str = r#"
(() => {
  const root = document.getElementById('o-orb');
  const bubble = document.getElementById('o-orb-bubble');
  const popup = document.getElementById('o-orb-popup');
  const call = document.getElementById('o-orb-call');
  if (!root || !bubble || root.dataset.ready === '1') return;
  root.dataset.ready = '1';

  // ── WebGL shader: smooth, constant, subtle flow inside the bubble ───────
  const canvas = document.getElementById('o-orb-shader');
  const reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  try {
    const gl = canvas && (canvas.getContext('webgl') || canvas.getContext('experimental-webgl'));
    if (gl) {
      const vs = 'attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }';
      const fs = `
        precision mediump float;
        uniform float u_t; uniform vec2 u_res;
        float hash(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
        float noise(vec2 p){
          vec2 i = floor(p), f = fract(p);
          f = f * f * (3.0 - 2.0 * f);
          return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
                     mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
        }
        void main(){
          vec2 uv = gl_FragCoord.xy / u_res;
          vec2 p = uv * 2.0 - 1.0;
          float r = length(p);
          float t = u_t * 0.32;
          float n = noise(p * 2.1 + vec2(t, -t * 0.65));
          n += 0.5 * noise(p * 4.2 - vec2(t * 0.55, t * 0.8));
          n /= 1.5;
          vec3 a = vec3(0.42, 0.13, 0.66);
          vec3 b = vec3(0.18, 0.83, 0.75);
          vec3 c = vec3(0.99, 0.90, 0.54);
          vec3 col = mix(a, b, smoothstep(0.22, 0.78, n));
          col = mix(col, c, smoothstep(0.74, 0.96, n + 0.12 * sin(t * 0.7)));
          col *= 0.55 + 0.45 * smoothstep(0.98, 0.25, r);
          float alpha = smoothstep(1.0, 0.5, r);
          gl_FragColor = vec4(col, alpha);
        }`;
      const mk = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
      const prog = gl.createProgram();
      gl.attachShader(prog, mk(gl.VERTEX_SHADER, vs));
      gl.attachShader(prog, mk(gl.FRAGMENT_SHADER, fs));
      gl.linkProgram(prog);
      gl.useProgram(prog);
      const buf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, -1,1, 1,1]), gl.STATIC_DRAW);
      const loc = gl.getAttribLocation(prog, 'p');
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
      const uT = gl.getUniformLocation(prog, 'u_t');
      const uR = gl.getUniformLocation(prog, 'u_res');
      const draw = (ms) => {
        if (!document.getElementById('o-orb-shader')) return;
        gl.viewport(0, 0, canvas.width, canvas.height);
        gl.uniform1f(uT, reduce ? 0 : ms / 1000);
        gl.uniform2f(uR, canvas.width, canvas.height);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        if (!reduce) requestAnimationFrame(draw);
      };
      requestAnimationFrame(draw);
    }
  } catch (e) { /* CSS gradient fallback */ }

  // ── Sound + haptics: always on by default (no toggle) ───────────────────
  let audio = null;
  const unlock = () => {
    if (audio) return;
    try { const AC = window.AudioContext || window.webkitAudioContext; if (AC) audio = new AC(); } catch (e) {}
  };
  const beep = (freq = 660, dur = 0.07, gain = 0.03) => {
    try {
      unlock();
      if (!audio) return;
      const o = audio.createOscillator(), g = audio.createGain();
      o.frequency.value = freq; g.gain.value = gain;
      o.connect(g); g.connect(audio.destination);
      o.start(); o.stop(audio.currentTime + dur);
    } catch (e) {}
  };
  const haptic = (ms = 15) => { try { if (navigator.vibrate) navigator.vibrate(ms); } catch (e) {} };
  let lastMsg = root.dataset.message || '';
  new MutationObserver(() => {
    const msg = root.dataset.message || '';
    if (msg === lastMsg) return;
    lastMsg = msg;
    beep(msg === 'Listo' ? 880 : (msg.includes('decisión') ? 440 : 660));
    haptic(msg.includes('decisión') ? 30 : 15);
  }).observe(root, { attributes: true, attributeFilter: ['data-message'] });
  bubble.addEventListener('pointerdown', unlock, { passive: true });

  // ── Brand "O": the orb is born from it and the letter hides briefly ─────
  const brand = document.getElementById('o-brand-o');
  let brandTimer = 0;
  function brandAway(ms) {
    if (!brand) return;
    brand.classList.add('is-away');
    clearTimeout(brandTimer);
    brandTimer = setTimeout(() => brand.classList.remove('is-away'), ms || 3400);
  }
  function brandCenter() {
    if (!brand || brand.classList.contains('is-away')) return null;
    const r = brand.getBoundingClientRect();
    if (!r.width) return null;
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  }
  // The white "O" morphs into the orb: grow from O-size to orb-size in <1 s
  // (crossfading the letter out), then glide to the resting position.
  function morphFromBrand(origin, target) {
    const ox = origin.x - SIZE / 2, oy = origin.y - SIZE / 2;
    brandAway(3400);
    if (reduce) {
      bubble.style.transform = `translate(${target.x}px, ${target.y}px) scale(1)`;
      bubble.style.opacity = '1';
      return;
    }
    bubble.style.transform = `translate(${ox}px, ${oy}px) scale(0.32)`;
    bubble.style.opacity = '0';
    bubble.style.transition = 'transform 680ms var(--o-ease), opacity 460ms ease';
    requestAnimationFrame(() => requestAnimationFrame(() => {
      bubble.style.transform = `translate(${ox}px, ${oy}px) scale(1)`;
      bubble.style.opacity = '1';
    }));
    setTimeout(() => {
      bubble.style.transition = 'transform 1500ms cubic-bezier(0.22, 1, 0.36, 1)';
      bubble.style.transform = `translate(${target.x}px, ${target.y}px) scale(1)`;
      setTimeout(() => { bubble.style.transition = ''; bubble.style.opacity = ''; }, 1600);
    }, 700);
  }

  // ── Position + drag physics (BubbleStatus-style) ────────────────────────
  const KEY = 'orbe.orb';
  const SIZE = 64, GAP = 10, EDGE = 8;
  const flickSpeed = 1600, clickMax = 6, dragMin = 4;
  const FRICTION = 0.92, RESTITUTION = 0.35, DAMPING = 0.6, SNAP = 24;
  const HIDE_1 = 6000, HIDE_EXTRA = 30000, LOCK = 60000;
  const listenEl = document.getElementById('o-orb-listen');
  const transcriptEl = document.getElementById('o-orb-transcript');
  let listening = false, holdTimer = 0, recorder = null, micStream = null, audioChunks = [];
  let focusTarget = null;
  const load = () => { try { return JSON.parse(localStorage.getItem(KEY) || '{}'); } catch (e) { return {}; } };
  const save = (s) => { try { localStorage.setItem(KEY, JSON.stringify(s)); } catch (e) {} };
  let st = Object.assign({ x: null, y: null, count: 0, hiddenAt: 0, hidden: false }, load());
  let raf = 0, timer = 0, dragging = false, moved = false;
  let downAt = 0, start = { x: 0, y: 0 }, last = { x: 0, y: 0 };
  let vx = 0, vy = 0;
  let samples = [];
  const maxX = () => Math.max(EDGE, window.innerWidth - SIZE - EDGE);
  const maxY = () => Math.max(EDGE, window.innerHeight - SIZE - EDGE);
  const clampX = (x) => Math.min(maxX(), Math.max(EDGE, x));
  const clampY = (y) => Math.min(maxY(), Math.max(EDGE, y));
  const defaultPos = () => ({ x: maxX(), y: Math.max(EDGE, window.innerHeight - 180) });

  function place(x, y, scale) {
    st.x = x; st.y = y;
    bubble.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px) scale(${scale || 1})`;
    if (root.dataset.open === 'true') positionPopup();
  }
  function positionPopup() {
    if (!popup) return;
    const w = Math.min(260, window.innerWidth - 16);
    popup.style.width = w + 'px';
    const h = popup.offsetHeight || 120;
    const left = Math.min(window.innerWidth - w - EDGE, Math.max(EDGE, st.x + SIZE / 2 - w / 2));
    const above = st.y > h + GAP + EDGE;
    popup.style.left = left + 'px';
    popup.style.top = (above ? st.y - h - GAP : st.y + SIZE + GAP) + 'px';
    popup.dataset.side = above ? 'above' : 'below';
  }
  // Fling out of the screen: only a strong flick whose trajectory exits the
  // viewport hides the orb. A plain drag/drop never hides (it just repositions).
  function flyOut() {
    const step = () => {
      vx *= FRICTION; vy *= FRICTION;
      const x = st.x + vx * 16.7 / 1000, y = st.y + vy * 16.7 / 1000;
      place(x, y);
      const cx = x + SIZE / 2, cy = y + SIZE / 2;
      if (cx < 0 || cy < 0 || cx > window.innerWidth || cy > window.innerHeight) {
        raf = 0;
        hideOrb();
        return;
      }
      if (Math.hypot(vx, vy) < 40) {
        place(clampX(x), clampY(y));
        st.x = clampX(x); st.y = clampY(y); save(st);
        raf = 0;
        return;
      }
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
  }
  function settle() {
    const step = () => {
      vx *= FRICTION; vy *= FRICTION;
      let x = st.x + vx * 16.7 / 1000, y = st.y + vy * 16.7 / 1000;
      let bounced = false;
      if (x < EDGE) { x = EDGE; if (vx < 0) { vx = -vx * RESTITUTION; vy *= DAMPING; bounced = true; } }
      if (x > maxX()) { x = maxX(); if (vx > 0) { vx = -vx * RESTITUTION; vy *= DAMPING; bounced = true; } }
      if (y < EDGE) { y = EDGE; if (vy < 0) { vy = -vy * RESTITUTION; vx *= DAMPING; bounced = true; } }
      if (y > maxY()) { y = maxY(); if (vy > 0) { vy = -vy * RESTITUTION; vx *= DAMPING; bounced = true; } }
      place(x, y);
      if (Math.hypot(vx, vy) < 12 && !bounced) {
        let fx = st.x, fy = st.y;
        if (Math.abs(fx - EDGE) <= SNAP) fx = EDGE;
        else if (Math.abs(fx - maxX()) <= SNAP) fx = maxX();
        if (Math.abs(fy - EDGE) <= SNAP) fy = EDGE;
        else if (Math.abs(fy - maxY()) <= SNAP) fy = maxY();
        place(fx, fy);
        st.x = fx; st.y = fy; save(st);
        raf = 0;
        return;
      }
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
  }

  // ── Hide streak: 1st → 6 s, 2nd → 36 s, 3rd+ → locked (call / focus 60 s)
  function scheduleReturn() {
    clearTimeout(timer); timer = 0;
    if (st.count === 1) timer = setTimeout(() => returnOrb(), HIDE_1);
    else if (st.count === 2) timer = setTimeout(() => returnOrb(), HIDE_1 + HIDE_EXTRA);
    else timer = 0;
  }
  function hideOrb() {
    cancelAnimationFrame(raf);
    if (st.hidden) return;
    st.count = (st.count || 0) + 1;
    st.hiddenAt = Date.now();
    st.hidden = true;
    save(st);
    root.classList.add('is-hidden');
    root.dataset.open = 'false';
    if (call) call.hidden = false;
    beep(330, 0.08, 0.025); haptic(20);
    scheduleReturn();
  }
  function returnOrb(resetStreak) {
    clearTimeout(timer); timer = 0;
    const stored = load();
    st.hidden = false;
    if (resetStreak) { st.count = 0; }
    st.hiddenAt = 0;
    const target = (stored.x != null) ? { x: clampX(stored.x), y: clampY(stored.y) } : defaultPos();
    st.x = target.x; st.y = target.y; save(st);
    root.classList.remove('is-hidden');
    if (call) call.hidden = true;
    const origin = brandCenter();
    if (origin) {
      morphFromBrand(origin, target);
    } else {
      place(target.x, target.y);
    }
    beep(660, 0.06, 0.025);
  }
  if (call) {
    call.addEventListener('click', () => {
      unlock();
      const s = load();
      if (s.x != null) { st.x = clampX(s.x); st.y = clampY(s.y); }
      returnOrb(true);
      beep(660, 0.06); haptic(15);
    });
  }
  const onFocus = () => {
    if (!st.hidden) return;
    if (st.count >= 3 && Date.now() - st.hiddenAt >= LOCK) {
      const s = load();
      if (s.x != null) { st.x = clampX(s.x); st.y = clampY(s.y); }
      returnOrb(true);
    }
  };
  window.addEventListener('focus', onFocus);
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible') onFocus(); });

  // ── Hold-to-listen: pulsing mic popup + local dictation via Hex ─────────
  function setTranscript(text) { if (transcriptEl) transcriptEl.textContent = text; }
  async function startListening() {
    if (listening) return;
    listening = true;
    moved = true;
    const ae = document.activeElement;
    focusTarget = (ae && (ae.tagName === 'INPUT' || ae.tagName === 'TEXTAREA')) ? ae : null;
    root.dataset.open = 'true';
    positionPopup();
    if (listenEl) listenEl.hidden = false;
    setTranscript('Escuchando…');
    beep(720, 0.06, 0.03); haptic(25);
    try {
      micStream = await navigator.mediaDevices.getUserMedia({ audio: true });
      audioChunks = [];
      recorder = new MediaRecorder(micStream);
      recorder.ondataavailable = (ev) => { if (ev.data && ev.data.size) audioChunks.push(ev.data); };
      recorder.onstop = async () => {
        const type = (recorder && recorder.mimeType) || 'audio/webm';
        const blob = new Blob(audioChunks, { type });
        setTranscript('Transcribiendo…');
        try {
          const r = await fetch('/api/v1/assistant/transcribe', {
            method: 'POST', credentials: 'include',
            headers: { 'Content-Type': type },
            body: blob,
          });
          const data = await r.json().catch(() => ({}));
          if (!r.ok) { setTranscript(data.error || ('Error ' + r.status)); return; }
          const text = (data.transcript || '').trim();
          setTranscript(text || '(sin voz detectada)');
          if (text && focusTarget && document.contains(focusTarget)) {
            const proto = focusTarget instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
            const setter = Object.getOwnPropertyDescriptor(proto, 'value').set;
            setter.call(focusTarget, text);
            focusTarget.dispatchEvent(new Event('input', { bubbles: true }));
          }
          beep(880, 0.05, 0.025);
        } catch (e) { setTranscript('Error al transcribir'); }
        audioChunks = [];
      };
      recorder.start();
    } catch (err) {
      setTranscript('Micrófono no disponible');
      listening = false;
    }
  }
  function stopListening() {
    if (!listening) return;
    listening = false;
    try {
      if (recorder && recorder.state !== 'inactive') recorder.stop();
      else setTranscript('Sin audio');
    } catch (e) { setTranscript('Sin audio'); }
    try { if (micStream) micStream.getTracks().forEach((t) => t.stop()); } catch (e) {}
    micStream = null;
  }

  // ── Pointer: click opens popup, hold listens, drag moves, flick-out hides ─
  bubble.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    unlock();
    try { bubble.setPointerCapture(e.pointerId); } catch (err) {}
    cancelAnimationFrame(raf); raf = 0;
    bubble.style.transition = '';
    dragging = true; moved = false;
    downAt = performance.now();
    start = { x: e.clientX, y: e.clientY };
    last = { x: e.clientX, y: e.clientY };
    samples = [{ t: downAt, x: start.x, y: start.y }];
    bubble.classList.add('dragging');
    if (st.x == null) { const p = defaultPos(); place(p.x, p.y); }
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      holdTimer = 0;
      if (dragging && !moved && !listening) {
        dragging = false;
        bubble.classList.remove('dragging');
        startListening();
      }
    }, 450);
  });
  window.addEventListener('pointermove', (e) => {
    if (!dragging || listening) return;
    const dx = e.clientX - last.x, dy = e.clientY - last.y;
    last = { x: e.clientX, y: e.clientY };
    if (!moved && Math.hypot(e.clientX - start.x, e.clientY - start.y) >= dragMin) {
      moved = true;
      clearTimeout(holdTimer); holdTimer = 0;
    }
    if (!moved) return;
    place(clampX(st.x + dx), clampY(st.y + dy), 0.92);
    const now = performance.now();
    samples.push({ t: now, x: e.clientX, y: e.clientY });
    while (samples.length > 2 && now - samples[0].t > 120) samples.shift();
  });
  const endDrag = (e, cancelled) => {
    clearTimeout(holdTimer); holdTimer = 0;
    if (listening) {
      stopListening();
      try { bubble.releasePointerCapture(e.pointerId); } catch (err) {}
      return;
    }
    if (!dragging) return;
    dragging = false;
    bubble.classList.remove('dragging');
    try { bubble.releasePointerCapture(e.pointerId); } catch (err) {}
    const dist = Math.hypot(e.clientX - start.x, e.clientY - start.y);
    const elapsed = performance.now() - downAt;
    if (!cancelled && !moved && dist < clickMax && elapsed < 300) {
      root.dataset.open = root.dataset.open === 'true' ? 'false' : 'true';
      if (root.dataset.open === 'true') positionPopup();
      beep(520, 0.04, 0.02); haptic(10);
      place(st.x, st.y, 1);
      return;
    }
    const now = performance.now();
    const recent = samples.filter((s) => now - s.t <= 100);
    vx = 0; vy = 0;
    if (recent.length >= 2) {
      const a = recent[0], b = recent[recent.length - 1];
      const dt = (b.t - a.t) / 1000;
      if (dt > 0.001) { vx = (b.x - a.x) / dt; vy = (b.y - a.y) / dt; }
    }
    samples = [];
    const speed = Math.hypot(vx, vy);
    if (!cancelled && speed > flickSpeed) {
      place(st.x, st.y, 1);
      flyOut();
      return;
    }
    if (cancelled) { vx = 0; vy = 0; }
    place(st.x, st.y, 1);
    settle();
  };
  window.addEventListener('pointerup', (e) => endDrag(e, false));
  window.addEventListener('pointercancel', (e) => endDrag(e, true));

  window.__orbeOpen = () => {
    root.dataset.open = 'true';
    positionPopup();
    beep(720, 0.05, 0.02); haptic(15);
  };
  window.__orbeClose = () => { root.dataset.open = 'false'; };
  // Guide the user to the element a help answer refers to: scroll it into view
  // (if hidden) and blink a soft glow that fades away within 3 s.
  window.__orbeGuide = (target) => {
    let el = null;
    if (target === 'low-stock') {
      const b = document.querySelector('.o-badge--low');
      el = b ? b.closest('li') : null;
    } else if (target === 'new-product') {
      el = document.querySelector('.o-btn--primary') || document.querySelector('a[href*="new"]');
    } else if (target === 'search') {
      el = document.querySelector('.o-search');
    } else if (target === 'dirty' || target === 'decision') {
      el = document.querySelector('.o-alert-card') || document.querySelector('.o-card--fill');
    }
    if (!el) return;
    el.scrollIntoView({ behavior: 'smooth', block: 'center' });
    el.classList.add('is-help-glow');
    clearTimeout(el.__glowT);
    el.__glowT = setTimeout(() => el.classList.remove('is-help-glow'), 3000);
  };
  document.addEventListener('pointerdown', (e) => {
    if (root.dataset.open === 'true' && !root.contains(e.target)) root.dataset.open = 'false';
  });
  window.addEventListener('resize', () => {
    if (st.x == null) return;
    st.x = clampX(st.x); st.y = clampY(st.y);
    place(st.x, st.y);
  });

  // ── Boot ────────────────────────────────────────────────────────────────
  const p = (st.x == null || st.hidden) ? defaultPos() : { x: clampX(st.x), y: clampY(st.y) };
  if (st.hidden) {
    const elapsed = Date.now() - (st.hiddenAt || 0);
    if (st.count >= 3 && elapsed >= LOCK) {
      st.count = 0; st.hidden = false; st.hiddenAt = 0;
      place(p.x, p.y); save(st);
    } else {
      place(p.x, p.y);
      root.classList.add('is-hidden');
      if (call) call.hidden = false;
      scheduleReturn();
    }
  } else {
    const origin = brandCenter();
    if (origin) {
      // Born from the brand "O": morph white O → orb (<1 s), then glide to the
      // resting position. Compute the target before any transform is applied.
      const target = (st.x != null) ? { x: clampX(st.x), y: clampY(st.y) } : defaultPos();
      st.x = target.x; st.y = target.y; save(st);
      morphFromBrand(origin, target);
    } else {
      place(p.x, p.y);
      save(st);
    }
  }
})();
"#;
