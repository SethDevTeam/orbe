// Orbe landing — ES/EN copy, the orb that follows the section you are reading,
// and the shared attention demo. No dependencies, no network, no trackers.

import { initAttentionDemo } from "./demo.js";

const I18N = {
  es: {
    "nav.demo": "Demo",
    "nav.questions": "Preguntas",
    "nav.modules": "Módulos",
    "nav.start": "Empezar",
    "hero.eyebrow": "Mission control para pymes",
    "hero.title": "¿Qué necesita tu atención ahora?",
    "hero.lead": "Orbe te lo dice de un vistazo, te da la evidencia y lo resuelve contigo. El inventario primero; lo demás, después.",
    "hero.cta": "Probar la demo",
    "hero.repo": "Ver el código",
    "hero.fine": "Sin trackers. Sin formularios eternos. Un orbe y tres preguntas.",
    "demo.eyebrow": "La demo es el pitch",
    "demo.title": "Mira qué necesita tu atención",
    "demo.sub": "Tres cosas piden tu atención. Abre una, decide con la evidencia delante y mira cómo el orbe aprende.",
    "demo.attention": "Atención",
    "demo.package": "Paquete de decisión",
    "demo.hint": "Elige algo de la lista para ver la pregunta, las opciones y la evidencia.",
    "demo.empty": "Nada urgente ahora. Respira.",
    "demo.memory": "Memoria de decisiones",
    "demo.reset": "Reiniciar demo",
    "demo.recommended": "Recomendado",
    "demo.risk": "riesgo",
    "demo.applied": "Aplicado",
    "demo.learned": "El orbe guardó esta decisión en su memoria.",
    "demo.kind.low": "Stock bajo",
    "demo.kind.dirty": "Dato sucio propuesto",
    "demo.kind.decision": "Necesita tu decisión",
    "questions.eyebrow": "Tres preguntas",
    "questions.title": "Lo que Orbe responde de un vistazo",
    "questions.q1": "¿Qué necesita mi atención ahora?",
    "questions.a1": "Stock bajo, datos sucios y decisiones pendientes, ordenados por urgencia y con su evidencia.",
    "questions.q2": "¿Qué decisión está pendiente y con qué evidencia?",
    "questions.a2": "Opciones lado a lado, impacto, riesgo y una recomendación. Tú apruebas; nunca se muta nada a ciegas.",
    "questions.q3": "¿Qué está pasando en todo lo demás?",
    "questions.a3": "Inventario, movimientos, tareas del asistente y memoria de decisiones. Todo sobre el mismo contrato.",
    "modules.eyebrow": "Plataforma de módulos",
    "modules.title": "Un módulo a la vez, completo",
    "modules.inventory": "Inventario",
    "modules.inventoryDesc": "Productos, stock, alertas, imágenes y movimientos con undo. En la web, por API, CLI, TUI y MCP.",
    "modules.now": "Hoy",
    "modules.billing": "Facturación",
    "modules.billingDesc": "En camino: el mismo contrato de módulo y el mismo orbe.",
    "modules.transport": "Transportes",
    "modules.transportDesc": "Parqueaderos, rutas y entregas. También en camino.",
    "modules.soon": "En camino",
    "start.eyebrow": "Precio y CTA",
    "start.title": "Empieza gratis; la nube está en piloto",
    "start.sub": "Self-host es gratis. La versión alojada con backups y soporte está en piloto con las primeras tiendas; escríbenos antes de que nosotros te escribamos a ti.",
    "start.cta": "Ver el repo",
    "start.pilot": "Pedir un piloto",
    "start.fine": "Código abierto (AGPL) · Sin números inventados · El precio se publica cuando lo midamos.",
    "footer.built": "hecho con Rust, Dioxus y un orbe",
  },
  en: {
    "nav.demo": "Demo",
    "nav.questions": "Questions",
    "nav.modules": "Modules",
    "nav.start": "Get started",
    "hero.eyebrow": "Mission control for small businesses",
    "hero.title": "What needs your attention right now?",
    "hero.lead": "Orbe tells you at a glance, hands you the evidence and resolves it with you. Inventory first; the rest comes after.",
    "hero.cta": "Try the demo",
    "hero.repo": "See the code",
    "hero.fine": "No trackers. No endless forms. One orb and three questions.",
    "demo.eyebrow": "The demo is the pitch",
    "demo.title": "See what needs your attention",
    "demo.sub": "Three things ask for your attention. Open one, decide with the evidence in front of you and watch the orb learn.",
    "demo.attention": "Attention",
    "demo.package": "Decision package",
    "demo.hint": "Pick something from the list to see the question, options and evidence.",
    "demo.empty": "Nothing urgent right now. Breathe.",
    "demo.memory": "Decision memory",
    "demo.reset": "Reset demo",
    "demo.recommended": "Recommended",
    "demo.risk": "risk",
    "demo.applied": "Applied",
    "demo.learned": "The orb saved this decision to its memory.",
    "demo.kind.low": "Low stock",
    "demo.kind.dirty": "Dirty data proposed",
    "demo.kind.decision": "Needs your decision",
    "questions.eyebrow": "Three questions",
    "questions.title": "What Orbe answers at a glance",
    "questions.q1": "What needs my attention right now?",
    "questions.a1": "Low stock, dirty data and pending decisions, ordered by urgency and with their evidence.",
    "questions.q2": "Which decision is pending and what is the evidence?",
    "questions.a2": "Options side by side, impact, risk and a recommendation. You approve; nothing is mutated blindly.",
    "questions.q3": "What is happening everywhere else?",
    "questions.a3": "Inventory, movements, assistant tasks and decision memory. All on the same contract.",
    "modules.eyebrow": "Module platform",
    "modules.title": "One module at a time, done properly",
    "modules.inventory": "Inventory",
    "modules.inventoryDesc": "Products, stock, alerts, images and movements with undo. On the web, API, CLI, TUI and MCP.",
    "modules.now": "Here today",
    "modules.billing": "Billing",
    "modules.billingDesc": "Coming: the same module contract and the same orb.",
    "modules.transport": "Transport",
    "modules.transportDesc": "Parking, routes and deliveries. Also coming.",
    "modules.soon": "Coming",
    "start.eyebrow": "Pricing & CTA",
    "start.title": "Start free; the cloud is in pilot",
    "start.sub": "Self-hosting is free. The hosted version with backups and support is in pilot with the first stores; write to us before we write to you.",
    "start.cta": "See the repo",
    "start.pilot": "Request a pilot",
    "start.fine": "Open source (AGPL) · No made-up numbers · Pricing is published once measured.",
    "footer.built": "built with Rust, Dioxus and an orb",
  },
};

const storedLang = localStorage.getItem("orbe.lang");
const browserLang = (navigator.language || "es").startsWith("es") ? "es" : "en";
let lang = storedLang && I18N[storedLang] ? storedLang : browserLang;

function applyI18n(root = document) {
  const dict = I18N[lang];
  root.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (dict[key] !== undefined) el.textContent = dict[key];
  });
}
window.__orbeApplyI18n = applyI18n;

function updateLangButton() {
  const btn = document.getElementById("lang-toggle");
  if (btn) btn.textContent = lang === "es" ? "EN" : "ES";
  document.documentElement.lang = lang;
  document.title = lang === "es"
    ? "Orbe — el centro de control de tu negocio"
    : "Orbe — the control center for your business";
}

function setLang(next) {
  lang = next;
  localStorage.setItem("orbe.lang", lang);
  updateLangButton();
  applyI18n(document);
}

document.getElementById("lang-toggle")?.addEventListener("click", () => {
  setLang(lang === "es" ? "en" : "es");
});
updateLangButton();
applyI18n(document);

// ── Demo ────────────────────────────────────────────────────────────────
const demoRoot = document.getElementById("demo");
const demo = demoRoot ? initAttentionDemo(demoRoot) : null;
window.addEventListener("orbe:resolved", () => {
  const orb = document.getElementById("orb");
  if (!orb) return;
  orb.dataset.mood = "resolved";
  clearTimeout(orb._resetTimer);
  orb._resetTimer = setTimeout(() => {
    delete orb.dataset.mood;
  }, 1400);
});

// ── The orb guides the page ─────────────────────────────────────────────
// One fixed orb; it travels to a track point tied to the section in view and
// scales per section. It never covers text (sections reserve right/top room).
const orb = document.getElementById("orb");
const heroSlot = document.querySelector(".orb-slot");
const sections = Array.from(document.querySelectorAll("section[id]"));
const REDUCED = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const MOODS = {
  inicio: { scale: 1.15, x: 0.5, y: 0.5 },
  demo: { scale: 0.9, x: 0.5, y: 0.5 },
  preguntas: { scale: 0.75, x: 0.5, y: 0.5 },
  modulos: { scale: 0.8, x: 0.5, y: 0.5 },
  empezar: { scale: 1.0, x: 0.5, y: 0.5 },
};

function placeOrb() {
  if (!orb) return;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const mobile = vw < 860;

  // Pick the section covering the viewport center.
  let activeId = "inicio";
  const mid = vh * 0.45;
  for (const s of sections) {
    const r = s.getBoundingClientRect();
    if (r.top <= mid && r.bottom >= mid) activeId = s.id;
  }
  const mood = MOODS[activeId] || MOODS.inicio;
  const isHero = activeId === "inicio";

  let cx, cy;
  if (isHero && heroSlot) {
    const r = heroSlot.getBoundingClientRect();
    cx = r.left;
    cy = r.top;
  } else if (mobile) {
    cx = vw - 62;
    cy = vh - 66;
  } else {
    // Right rail: clear of the 1040px content column.
    const railX = (vw + Math.min(vw, 1040)) / 2 - 20;
    cx = Math.max(vw - 180, railX);
    cy = vh * 0.42;
  }
  const size = orb.offsetWidth || 240;
  const tx = cx - size / 2;
  const ty = cy - size / 2;
  orb.style.transform = `translate(${tx}px, ${ty}px) scale(${REDUCED ? 1 : mood.scale})`;
  orb.dataset.section = activeId;
}

let raf = 0;
let activeTimer = 0;
function wakeOrb() {
  if (!orb) return;
  orb.classList.add("is-active");
  clearTimeout(activeTimer);
  activeTimer = setTimeout(() => orb && orb.classList.remove("is-active"), 700);
}
function onScroll() {
  wakeOrb();
  if (raf) return;
  raf = requestAnimationFrame(() => {
    raf = 0;
    placeOrb();
  });
}
window.addEventListener("scroll", onScroll, { passive: true });
window.addEventListener("resize", onScroll);
window.addEventListener("pointermove", wakeOrb, { passive: true });
placeOrb();
