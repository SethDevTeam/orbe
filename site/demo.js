// Reusable "needs your attention" demo — shared by the landing page and the
// weekly deck (import `initAttentionDemo` from any page with the same markup).
// Pure DOM, no dependencies, deterministic data.

const ITEMS = [
  {
    id: "stock",
    kindKey: "demo.kind.low",
    title: "Jabón Rey 300g · stock 6 ≤ 8",
    question: "¿Reponer ahora los 3 productos en stock bajo?",
    options: [
      {
        key: "ahora",
        label: "Reponer hoy (45 unidades)",
        impact: "Costo $1.2M · alertas resueltas",
        risk: "bajo",
        evidence: ["Jabón Rey: stock 6 ≤ 8", "Pan Tajado: stock 4 ≤ 10", "Café Águila Roja: stock 3 ≤ 6"],
      },
      {
        key: "lunes",
        label: "Reponer el lunes",
        impact: "Menor costo · riesgo de quiebre",
        risk: "medio",
        evidence: ["Proveedor entrega en 48 h"],
      },
    ],
    recommendation: "ahora",
    memory: "Reponer hoy cuando el stock baja del mínimo",
  },
  {
    id: "typo",
    kindKey: "demo.kind.dirty",
    title: "«Coca-Cola 350ml» vs «Cocca Cola 350ml»",
    question: "El SKU A001 y el SKU A008 parecen el mismo producto. ¿Los unificamos?",
    options: [
      {
        key: "unificar",
        label: "Unificar en Coca-Cola 350ml",
        impact: "1 SKU · menos ruido en alertas",
        risk: "bajo",
        evidence: ["A001 Coca-Cola 350ml", "A008 Cocca Cola 350ml (posible errata)"],
      },
      {
        key: "separar",
        label: "Mantener separados",
        impact: "Sin cambio",
        risk: "bajo",
        evidence: ["Podrían ser referencias distintas"],
      },
    ],
    recommendation: "unificar",
    memory: "Unificar casi duplicados con confirmación y procedencia",
  },
  {
    id: "decision",
    kindKey: "demo.kind.decision",
    title: "Leche Entera 1L vs 1000ml",
    question: "¿Unificamos Leche Entera 1L y Leche Entera 1000ml?",
    options: [
      {
        key: "unificar",
        label: "Unificar como 1L",
        impact: "1 SKU · menos ruido",
        risk: "bajo",
        evidence: ["A019 Leche Entera 1L", "A007 Leche Entera 1000ml"],
      },
      {
        key: "separar",
        label: "Mantener separados",
        impact: "Sin cambio",
        risk: "bajo",
        evidence: ["Presentaciones distintas en proveedor"],
      },
    ],
    recommendation: "unificar",
    memory: "Unificar unidades mezcladas del mismo producto",
  },
];

/**
 * Mount the attention demo inside `root`.
 * Returns `{ reset }`.
 */
export function initAttentionDemo(root) {
  const list = root.querySelector("#attention-list");
  const count = root.querySelector("#attention-count");
  const empty = root.querySelector("#attention-empty");
  const hint = root.querySelector("#decision-hint");
  const body = root.querySelector("#decision-body");
  const memoryEl = root.querySelector("#memory-count");
  const panel = root.querySelector("#decision-panel");
  const resetBtn = root.querySelector("#demo-reset");

  let remaining = [];
  let memory = 0;
  let active = null;

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  }

  function renderList() {
    list.innerHTML = "";
    for (const item of remaining) {
      const li = document.createElement("li");
      li.className = "attention__item" + (active && active.id === item.id ? " is-active" : "");
      li.innerHTML = `
        <span class="attention__dot attention__dot--${item.id}" aria-hidden="true"></span>
        <span class="attention__text">
          <strong data-i18n="${item.kindKey}"></strong>
          <span>${escapeHtml(item.title)}</span>
        </span>
        <span class="attention__chev" aria-hidden="true">›</span>`;
      li.querySelector("button, .attention__text");
      li.setAttribute("role", "button");
      li.tabIndex = 0;
      const open = () => openItem(item);
      li.addEventListener("click", open);
      li.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          open();
        }
      });
      list.appendChild(li);
    }
    count.textContent = String(remaining.length);
    empty.hidden = remaining.length > 0;
    if (window.__orbeApplyI18n) window.__orbeApplyI18n(root);
  }

  function openItem(item) {
    active = item;
    renderList();
    hint.hidden = true;
    body.hidden = false;
    const rec = item.options.find((o) => o.key === item.recommendation);
    body.innerHTML = `
      <p class="decision__question">${escapeHtml(item.question)}</p>
      <ul class="decision__options">
        ${item.options
          .map(
            (o) => `
          <li>
            <button class="option" type="button" data-key="${escapeHtml(o.key)}">
              <strong>${escapeHtml(o.label)}${rec && rec.key === o.key ? ' <em class="rec" data-i18n="demo.recommended">Recomendado</em>' : ""}</strong>
              <span class="muted">${escapeHtml(o.impact)} · <span data-i18n="demo.risk">riesgo</span>: ${escapeHtml(o.risk)}</span>
              <span class="muted">${o.evidence.map(escapeHtml).join(" · ")}</span>
            </button>
          </li>`
          )
          .join("")}
      </ul>`;
    body.querySelectorAll(".option").forEach((btn) => {
      btn.addEventListener("click", () => resolve(btn.dataset.key));
    });
    if (window.__orbeApplyI18n) window.__orbeApplyI18n(body);
  }

  function resolve(choiceKey) {
    if (!active) return;
    const chosen = active.options.find((o) => o.key === choiceKey);
    remaining = remaining.filter((i) => i.id !== active.id);
    memory += 1;
    memoryEl.textContent = String(memory);
    const label = chosen ? chosen.label : choiceKey;
    body.innerHTML = `
      <p class="decision__done"><strong>✓</strong> <span data-i18n="demo.applied">Aplicado</span>: ${escapeHtml(label)}</p>
      <p class="muted" data-i18n="demo.learned">El orbe guardó esta decisión en su memoria.</p>`;
    if (window.__orbeApplyI18n) window.__orbeApplyI18n(body);
    panel.classList.add("is-resolved");
    active = null;
    renderList();
    window.dispatchEvent(new CustomEvent("orbe:resolved", { detail: { choice: label, remaining: remaining.length } }));
    setTimeout(() => panel.classList.remove("is-resolved"), 1200);
  }

  function reset() {
    remaining = ITEMS.map((i) => ({ ...i }));
    memory = 0;
    active = null;
    memoryEl.textContent = "0";
    hint.hidden = false;
    body.hidden = true;
    body.innerHTML = "";
    renderList();
  }

  resetBtn.addEventListener("click", reset);
  reset();
  return { reset };
}
