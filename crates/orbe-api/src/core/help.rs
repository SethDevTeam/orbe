//! Proactive help questions chosen by patterns + a decision model.
//!
//! The orb occasionally reviews the app state and decides ONE short help
//! question when a known pattern occurs (low stock, dirty proposals, pending
//! decisions, empty or large inventory). Answers are at most three and always
//! ordered left→right: **negative / most substantial change** first, neutral
//! wildcard in the middle, **positive / idempotent** last. A cooldown (in the
//! router) keeps the user's decision capacity from being saturated.

use serde::{Deserialize, Serialize};

use super::{new_id, Product};

/// Ordering bucket for help answers (negative left … positive right).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum HelpTone {
    /// Most substantial / risky change — rendered on the LEFT.
    Negative,
    /// Neutral wildcard — middle.
    Neutral,
    /// Positive / idempotent (no-change) — rendered on the RIGHT.
    Positive,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HelpOption {
    pub key: String,
    pub label: String,
    pub tone: HelpTone,
    #[serde(default)]
    pub detail: String,
}

/// Pattern that triggers a help question.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum HelpPattern {
    LowStock,
    DirtyData,
    NeedsDecision,
    EmptyInventory,
    ManyProducts,
}

impl HelpPattern {
    /// Stable priority when several patterns hold (most urgent first).
    pub fn priority(self) -> u8 {
        match self {
            HelpPattern::LowStock => 1,
            HelpPattern::DirtyData => 2,
            HelpPattern::NeedsDecision => 3,
            HelpPattern::EmptyInventory => 4,
            HelpPattern::ManyProducts => 5,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HelpTemplate {
    pub pattern: HelpPattern,
    pub key: String,
    pub question: String,
    pub options: Vec<HelpOption>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HelpPrompt {
    pub id: String,
    pub pattern: HelpPattern,
    pub question: String,
    /// Left→right: negative…neutral…positive (max 3).
    pub options: Vec<HelpOption>,
    pub confidence: f64,
    pub model: String,
    /// What the answer refers to, so the UI can scroll to + highlight it
    /// (e.g. `"low-stock"`, `"new-product"`). Empty = no specific target.
    #[serde(default)]
    pub target: String,
}

/// Map a pattern to the DOM target the UI should guide the user to.
pub fn pattern_target(pattern: HelpPattern) -> &'static str {
    match pattern {
        HelpPattern::LowStock => "low-stock",
        HelpPattern::DirtyData => "dirty",
        HelpPattern::NeedsDecision => "decision",
        HelpPattern::EmptyInventory => "new-product",
        HelpPattern::ManyProducts => "search",
    }
}

fn opt(key: &str, label: &str, tone: HelpTone, detail: &str) -> HelpOption {
    HelpOption {
        key: key.into(),
        label: label.into(),
        tone,
        detail: detail.into(),
    }
}

/// The base of help questions (only shown when their pattern matches).
pub fn templates() -> Vec<HelpTemplate> {
    vec![
        HelpTemplate {
            pattern: HelpPattern::LowStock,
            key: "low_stock".into(),
            question: "Hay productos con stock bajo. ¿Qué prefieres hacer?".into(),
            options: vec![
                opt(
                    "restock_all",
                    "Reponer todo ahora",
                    HelpTone::Negative,
                    "Aplica cambios de stock en varios productos",
                ),
                opt(
                    "create_task",
                    "Crear tarea de reposición",
                    HelpTone::Neutral,
                    "Queda en la cola para después",
                ),
                opt(
                    "review_item",
                    "Revisar el producto",
                    HelpTone::Positive,
                    "Solo mirar, sin cambios",
                ),
            ],
        },
        HelpTemplate {
            pattern: HelpPattern::DirtyData,
            key: "dirty_data".into(),
            question: "Hay datos sucios propuestos. ¿Los revisamos?".into(),
            options: vec![
                opt(
                    "fix_all",
                    "Corregir todo",
                    HelpTone::Negative,
                    "Cambia varios registros; requiere confirmación",
                ),
                opt(
                    "review_one",
                    "Revisar uno por uno",
                    HelpTone::Neutral,
                    "Ver propuesta y evidencia",
                ),
                opt(
                    "ignore_now",
                    "Ignorar por ahora",
                    HelpTone::Positive,
                    "No cambia nada",
                ),
            ],
        },
        HelpTemplate {
            pattern: HelpPattern::NeedsDecision,
            key: "needs_decision".into(),
            question: "Hay una decisión esperándote. ¿Qué hacemos?".into(),
            options: vec![
                opt(
                    "discard",
                    "Descartar tarea",
                    HelpTone::Negative,
                    "Elimina la tarea pendiente",
                ),
                opt(
                    "later",
                    "Revisar después",
                    HelpTone::Neutral,
                    "La deja en la cola",
                ),
                opt(
                    "open_task",
                    "Abrir la tarea",
                    HelpTone::Positive,
                    "Solo muestra el detalle",
                ),
            ],
        },
        HelpTemplate {
            pattern: HelpPattern::EmptyInventory,
            key: "empty_inventory".into(),
            question: "Tu inventario está vacío. ¿Cómo empezamos?".into(),
            options: vec![
                opt(
                    "bulk_import",
                    "Importar catálogo",
                    HelpTone::Negative,
                    "Carga masiva de productos",
                ),
                opt(
                    "create_product",
                    "Crear un producto",
                    HelpTone::Neutral,
                    "Formulario nuevo",
                ),
                opt(
                    "explore",
                    "Seguir explorando",
                    HelpTone::Positive,
                    "No cambia nada",
                ),
            ],
        },
        HelpTemplate {
            pattern: HelpPattern::ManyProducts,
            key: "many_products".into(),
            question: "Tienes muchos productos. ¿Qué prefieres?".into(),
            options: vec![
                opt(
                    "bulk_cleanup",
                    "Limpiar varios",
                    HelpTone::Negative,
                    "Archiva o elimina en lote",
                ),
                opt(
                    "search_one",
                    "Buscar uno",
                    HelpTone::Neutral,
                    "Filtra la lista",
                ),
                opt(
                    "keep_browsing",
                    "Seguir viendo",
                    HelpTone::Positive,
                    "No cambia nada",
                ),
            ],
        },
    ]
}

/// Detect which patterns currently hold. Deterministic and ordered by priority.
pub fn detect_patterns(
    route: &str,
    products: &[Product],
    dirty_proposals: usize,
    tasks_needing_decision: usize,
) -> Vec<HelpPattern> {
    if !route.starts_with("/inventory") && route != "/" {
        return Vec::new();
    }
    let mut out = Vec::new();
    if products.iter().any(Product::is_low_stock) {
        out.push(HelpPattern::LowStock);
    }
    if dirty_proposals > 0 {
        out.push(HelpPattern::DirtyData);
    }
    if tasks_needing_decision > 0 {
        out.push(HelpPattern::NeedsDecision);
    }
    if products.is_empty() {
        out.push(HelpPattern::EmptyInventory);
    }
    if products.len() > 12 {
        out.push(HelpPattern::ManyProducts);
    }
    out.sort_by_key(|p| p.priority());
    out
}

/// Templates whose pattern matched, in priority order.
pub fn candidates(patterns: &[HelpPattern]) -> Vec<HelpTemplate> {
    let mut out: Vec<HelpTemplate> = templates()
        .into_iter()
        .filter(|t| patterns.contains(&t.pattern))
        .collect();
    out.sort_by_key(|t| t.pattern.priority());
    out
}

/// Order answers left→right (Negative → Neutral → Positive), keeping order
/// inside a bucket and capping at 3.
pub fn order_options(mut options: Vec<HelpOption>) -> Vec<HelpOption> {
    options.sort_by_key(|o| o.tone);
    if options.len() > 3 {
        // Keep at most one per tone, preserving left→right ordering.
        let pick = |tone: HelpTone, last: bool| -> Option<HelpOption> {
            let found = if last {
                options.iter().rev().find(|o| o.tone == tone)
            } else {
                options.iter().find(|o| o.tone == tone)
            };
            found.cloned()
        };
        let neg = pick(HelpTone::Negative, false);
        let neu = pick(HelpTone::Neutral, false);
        let pos = pick(HelpTone::Positive, true);
        options = [neg, neu, pos].into_iter().flatten().collect();
    }
    options.truncate(3);
    options
}

/// Build a prompt from a chosen template, normalising option order/limit.
pub fn build_prompt(template: &HelpTemplate, confidence: f64, model: &str) -> HelpPrompt {
    HelpPrompt {
        id: new_id("help"),
        pattern: template.pattern,
        question: template.question.clone(),
        options: order_options(template.options.clone()),
        confidence: confidence.clamp(0.0, 1.0),
        model: model.to_string(),
        target: pattern_target(template.pattern).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn p(id: &str, stock: i32, min: i32) -> Product {
        let now = Utc::now();
        Product {
            id: id.into(),
            sku: id.into(),
            name: "Widget".into(),
            price_cents: 100,
            stock,
            min_stock: min,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn detects_patterns_by_priority_and_route() {
        assert!(detect_patterns("/login", &[p("A", 1, 5)], 1, 1).is_empty());
        let products = vec![p("A", 1, 5), p("B", 10, 1)];
        let patterns = detect_patterns("/inventory", &products, 0, 0);
        assert_eq!(patterns, vec![HelpPattern::LowStock]);

        let many: Vec<Product> = (0..13).map(|i| p(&format!("P{i}"), 10, 1)).collect();
        let patterns = detect_patterns("/inventory", &many, 2, 1);
        assert_eq!(
            patterns,
            vec![
                HelpPattern::DirtyData,
                HelpPattern::NeedsDecision,
                HelpPattern::ManyProducts
            ]
        );
        assert_eq!(
            detect_patterns("/inventory", &[], 0, 0),
            vec![HelpPattern::EmptyInventory]
        );
    }

    #[test]
    fn options_order_negative_left_positive_right_and_cap_three() {
        let opts = vec![
            opt("pos", "Seguir", HelpTone::Positive, ""),
            opt("neg", "Cambiar todo", HelpTone::Negative, ""),
            opt("neu", "Revisar", HelpTone::Neutral, ""),
            opt("extra", "Otra", HelpTone::Negative, ""),
        ];
        let ordered = order_options(opts);
        assert!(ordered.len() <= 3);
        assert_eq!(ordered[0].tone, HelpTone::Negative);
        assert_eq!(ordered[ordered.len() - 1].tone, HelpTone::Positive);
        assert!(ordered.iter().any(|o| o.tone == HelpTone::Neutral));
    }

    #[test]
    fn every_template_has_at_most_three_ordered_options() {
        for t in templates() {
            let p = build_prompt(&t, 0.85, "rules");
            assert!(p.options.len() <= 3, "{} has too many", t.key);
            let tones: Vec<HelpTone> = p.options.iter().map(|o| o.tone).collect();
            let mut sorted = tones.clone();
            sorted.sort();
            assert_eq!(tones, sorted, "{} not ordered", t.key);
            assert_eq!(p.id[..4].to_string(), "help");
        }
    }

    #[test]
    fn candidates_filter_by_pattern_priority() {
        let c = candidates(&[HelpPattern::ManyProducts, HelpPattern::LowStock]);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].pattern, HelpPattern::LowStock);
        assert_eq!(c[1].pattern, HelpPattern::ManyProducts);
    }
}
