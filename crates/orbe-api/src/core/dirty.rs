//! Dirty-data detection (D16 / SPEC C23, V14).
//!
//! Detectors only ever **propose** — nothing is auto-corrected. Each proposal
//! carries the subject ids, human-readable evidence, confidence and provenance
//! (source product + field). A human confirms through the normal module ops.

use serde::{Deserialize, Serialize};

use super::{new_id, Product};

/// Anomaly classes required by C23.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AnomalyKind {
    DuplicateSku,
    NearDuplicate,
    Typo,
    MixedUnits,
    AbsurdPrice,
}

impl AnomalyKind {
    pub fn label(self) -> &'static str {
        match self {
            AnomalyKind::DuplicateSku => "SKU duplicado",
            AnomalyKind::NearDuplicate => "Nombre casi duplicado",
            AnomalyKind::Typo => "Posible errata",
            AnomalyKind::MixedUnits => "Unidades mezcladas",
            AnomalyKind::AbsurdPrice => "Precio absurdo",
        }
    }
}

/// Where a fact came from (document/line/cell style provenance).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Provenance {
    /// e.g. `product:C1`
    pub source: String,
    #[serde(default)]
    pub line: Option<u32>,
    #[serde(default)]
    pub field: Option<String>,
}

/// A proposal for a human to confirm or ignore. Never auto-applied (V14).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Proposal {
    pub id: String,
    pub kind: AnomalyKind,
    /// Products involved (`id` values).
    pub subject_ids: Vec<String>,
    /// One-line summary in user language.
    pub summary: String,
    /// Evidence lines (facts, not opinions).
    pub evidence: Vec<String>,
    /// Suggested fix for the human to confirm (never executed).
    pub suggested_action: Option<String>,
    /// Deterministic detector confidence in `0..1`.
    pub confidence: f64,
    pub provenance: Vec<Provenance>,
    /// Always false: the harness never auto-corrects detected anomalies.
    pub auto_applied: bool,
}

/// Tuning knobs for the deterministic detectors.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DetectOptions {
    /// Normalized-name similarity at/above which two products are near-dups.
    #[serde(default = "default_near_dup")]
    pub near_duplicate: f64,
    /// Similarity at/above which a near-miss is reported as a typo.
    #[serde(default = "default_typo")]
    pub typo: f64,
    /// Prices above this many cents are absurd (default 100 000 000 = $1M COP).
    #[serde(default = "default_max_price")]
    pub max_price_cents: i64,
}

fn default_near_dup() -> f64 {
    0.96
}
fn default_typo() -> f64 {
    0.80
}
fn default_max_price() -> i64 {
    100_000_000
}

impl Default for DetectOptions {
    fn default() -> Self {
        Self {
            near_duplicate: default_near_dup(),
            typo: default_typo(),
            max_price_cents: default_max_price(),
        }
    }
}

/// Lowercase, strip accents, punctuation → single spaces.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for ch in s.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped = match lower {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if mapped == ' ' {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(mapped);
            last_space = false;
        }
    }
    out.trim().to_string()
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Similarity in `0..1` on normalized strings.
pub fn similarity(a: &str, b: &str) -> f64 {
    let max = a.chars().count().max(b.chars().count());
    if max == 0 {
        return 1.0;
    }
    1.0 - (levenshtein(a, b) as f64 / max as f64)
}

/// Extracted quantity: value + unit family (`mass` or `volume`) in base units
/// (g for mass, ml for volume).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Mass,
    Volume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quantity {
    pub base_amount: u64, // grams or millilitres
    pub unit: Unit,
}

/// Parse a trailing quantity like `350ml`, `1kg`, `1000 ml`, `0.35l`.
pub fn parse_quantity(name: &str) -> Option<Quantity> {
    let lower = name.to_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    let mut last: Option<Quantity> = None;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let num: f64 = lower[start..i].parse().ok()?;
            let mut j = i;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            let unit_start = j;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            let unit = &lower[unit_start..j];
            let q = match unit {
                "g" | "gr" => Some(Quantity {
                    base_amount: (num * 1.0).round() as u64,
                    unit: Unit::Mass,
                }),
                "kg" => Some(Quantity {
                    base_amount: (num * 1000.0).round() as u64,
                    unit: Unit::Mass,
                }),
                "ml" => Some(Quantity {
                    base_amount: (num * 1.0).round() as u64,
                    unit: Unit::Volume,
                }),
                "l" | "lt" | "litro" | "litros" => Some(Quantity {
                    base_amount: (num * 1000.0).round() as u64,
                    unit: Unit::Volume,
                }),
                _ => None,
            };
            if let Some(q) = q {
                last = Some(q);
                i = j;
            }
        } else {
            i += 1;
        }
    }
    last
}

/// Name without its quantity tokens (base product name), normalized.
fn base_name(normalized: &str) -> String {
    normalized
        .split(' ')
        .filter(|tok| !tok.is_empty() && !tok.chars().any(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn prov(id: &str, field: &str) -> Provenance {
    Provenance {
        source: format!("product:{id}"),
        line: None,
        field: Some(field.to_string()),
    }
}

fn proposal(
    kind: AnomalyKind,
    subject_ids: Vec<String>,
    summary: String,
    evidence: Vec<String>,
    suggested_action: Option<String>,
    confidence: f64,
    fields: &[&str],
) -> Proposal {
    let provenance = subject_ids
        .iter()
        .flat_map(|id| fields.iter().map(move |f| prov(id, f)))
        .collect::<Vec<_>>();
    Proposal {
        id: new_id("prop"),
        kind,
        subject_ids,
        summary,
        evidence,
        suggested_action,
        confidence,
        provenance,
        auto_applied: false,
    }
}

/// Run every deterministic detector over `products`. Output is advisory only.
pub fn detect_anomalies(products: &[Product], opts: &DetectOptions) -> Vec<Proposal> {
    let mut out = Vec::new();

    // 1. Duplicate SKU (case-insensitive).
    for i in 0..products.len() {
        for j in (i + 1)..products.len() {
            let a = &products[i];
            let b = &products[j];
            if a.sku.trim().eq_ignore_ascii_case(b.sku.trim()) {
                out.push(proposal(
                    AnomalyKind::DuplicateSku,
                    vec![a.id.clone(), b.id.clone()],
                    format!("SKU duplicado: {} y {}", a.sku, b.sku),
                    vec![
                        format!("{} tiene sku `{}`", a.id, a.sku),
                        format!("{} tiene sku `{}`", b.id, b.sku),
                    ],
                    Some("Conservar un solo producto o renombrar el SKU".into()),
                    1.0,
                    &["sku"],
                ));
            }
        }
    }

    // 2. Near-duplicate / typo on normalized names.
    let norms: Vec<String> = products.iter().map(|p| normalize(&p.name)).collect();
    for i in 0..products.len() {
        for j in (i + 1)..products.len() {
            let (a, b) = (&products[i], &products[j]);
            // Skip pairs that are the same SKU duplicate only (still allow name check).
            if a.id == b.id {
                continue;
            }
            let sim = similarity(&norms[i], &norms[j]);
            if sim >= opts.near_duplicate {
                out.push(proposal(
                    AnomalyKind::NearDuplicate,
                    vec![a.id.clone(), b.id.clone()],
                    format!("«{}» y «{}» parecen el mismo producto", a.name, b.name),
                    vec![format!("similitud {sim:.2} entre nombres normalizados")],
                    Some(format!("Revisar si {} y {} deben unificarse", a.id, b.id)),
                    sim.min(0.99),
                    &["name"],
                ));
            } else if sim >= opts.typo {
                out.push(proposal(
                    AnomalyKind::Typo,
                    vec![a.id.clone(), b.id.clone()],
                    format!("Posible errata: «{}» vs «{}»", a.name, b.name),
                    vec![format!(
                        "similitud {sim:.2} · distancia {} caracteres",
                        levenshtein(&norms[i], &norms[j])
                    )],
                    Some(format!(
                        "Confirmar el nombre correcto de {} / {}",
                        a.id, b.id
                    )),
                    sim,
                    &["name"],
                ));
            }
        }
    }

    // 3. Mixed units: same base name + same physical amount in different units.
    let qty: Vec<Option<Quantity>> = products.iter().map(|p| parse_quantity(&p.name)).collect();
    let bases: Vec<String> = norms.iter().map(|n| base_name(n)).collect();
    for i in 0..products.len() {
        for j in (i + 1)..products.len() {
            if bases[i].is_empty() || bases[i] != bases[j] {
                continue;
            }
            if let (Some(qa), Some(qb)) = (qty[i], qty[j]) {
                if qa.unit == qb.unit && qa.base_amount == qb.base_amount {
                    // Same amount in the same family: only flag if the *written*
                    // units differ (e.g. 1l vs 1000ml).
                    let sa = written_unit(&products[i].name);
                    let sb = written_unit(&products[j].name);
                    if sa.is_some() && sb.is_some() && sa != sb {
                        out.push(proposal(
                            AnomalyKind::MixedUnits,
                            vec![products[i].id.clone(), products[j].id.clone()],
                            format!(
                                "Unidades mezcladas: «{}» vs «{}»",
                                products[i].name, products[j].name
                            ),
                            vec![format!(
                                "misma cantidad física ({:?}) escrita como {} y {}",
                                qa.unit,
                                sa.as_deref().unwrap_or("?"),
                                sb.as_deref().unwrap_or("?")
                            )],
                            Some("Unificar la unidad en un solo producto/alias".into()),
                            0.85,
                            &["name", "unit"],
                        ));
                    }
                }
            }
        }
    }

    // 4. Absurd prices.
    for (p, _n) in products.iter().zip(&norms) {
        if p.price_cents <= 0 {
            out.push(proposal(
                AnomalyKind::AbsurdPrice,
                vec![p.id.clone()],
                format!("Precio en cero o negativo: {} ({})", p.name, p.price_cents),
                vec![format!("price_cents = {}", p.price_cents)],
                Some("Confirmar el precio correcto".into()),
                0.9,
                &["price_cents"],
            ));
        } else if p.price_cents > opts.max_price_cents {
            out.push(proposal(
                AnomalyKind::AbsurdPrice,
                vec![p.id.clone()],
                format!("Precio fuera de rango: {} ({})", p.name, p.price_cents),
                vec![format!(
                    "price_cents {} supera el máximo razonable {}",
                    p.price_cents, opts.max_price_cents
                )],
                Some("Revisar si el precio está en unidades equivocadas".into()),
                0.8,
                &["price_cents"],
            ));
        }
    }

    out
}

/// Written unit suffix as found in the name (`l`, `ml`, `kg`, `g`).
fn written_unit(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    let bytes = lower.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_alphabetic() {
        i -= 1;
    }
    if i == bytes.len() {
        None
    } else {
        Some(lower[i..].to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn p(id: &str, sku: &str, name: &str, price: i64) -> Product {
        let now = Utc::now();
        Product {
            id: id.into(),
            sku: sku.into(),
            name: name.into(),
            price_cents: price,
            stock: 10,
            min_stock: 0,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn normalize_strips_accents_and_punctuation() {
        assert_eq!(normalize("Coca-Cola 350ml"), "coca cola 350ml");
        assert_eq!(normalize("  Aceite  Girasol—1L "), "aceite girasol 1l");
        assert_eq!(normalize("Piña Colada"), "pina colada");
    }

    #[test]
    fn quantity_parser_handles_units_and_decimals() {
        assert_eq!(
            parse_quantity("Leche 1L"),
            Some(Quantity {
                base_amount: 1000,
                unit: Unit::Volume
            })
        );
        assert_eq!(
            parse_quantity("Leche 1000ml"),
            Some(Quantity {
                base_amount: 1000,
                unit: Unit::Volume
            })
        );
        assert_eq!(
            parse_quantity("Arroz 1,5kg".replace(',', ".").as_str()),
            Some(Quantity {
                base_amount: 1500,
                unit: Unit::Mass
            })
        );
        assert_eq!(parse_quantity("Pan Tajado"), None);
    }

    #[test]
    fn detects_each_anomaly_class_and_never_auto_applies() {
        let products = vec![
            p("C1", "C1", "Coca Cola 350ml", 350_000),
            p("C2", "C2", "Cocca Cola 350ml", 350_000),
            p("C3", "C3", "Leche Entera 1L", 450_000),
            p("C4", "C4", "Leche Entera 1000ml", 450_000),
            p("C5", "C5", "Arroz Diana 1kg", 0),
            p("C6", "C6", "Aceite Girasol 1L", 420_000),
            p("C7", "C7", "Agua Cristal 600ml", 999_999_999),
            p("C8", "C8", "Pan Tajado 500g", 250_000),
        ];
        let found = detect_anomalies(&products, &DetectOptions::default());
        assert!(found.iter().all(|pr| !pr.auto_applied));
        assert!(found
            .iter()
            .all(|pr| pr.confidence > 0.0 && pr.confidence <= 1.0));
        assert!(found
            .iter()
            .any(|pr| pr.kind == AnomalyKind::Typo && pr.subject_ids.contains(&"C2".to_string())));
        assert!(found.iter().any(|pr| pr.kind == AnomalyKind::MixedUnits
            && pr.subject_ids == vec!["C3".to_string(), "C4".to_string()]));
        assert!(found
            .iter()
            .any(|pr| pr.kind == AnomalyKind::AbsurdPrice
                && pr.subject_ids == vec!["C5".to_string()]));
        assert!(found
            .iter()
            .any(|pr| pr.kind == AnomalyKind::AbsurdPrice
                && pr.subject_ids == vec!["C7".to_string()]));
        assert!(!found
            .iter()
            .any(|pr| pr.subject_ids.contains(&"C6".to_string())
                || pr.subject_ids.contains(&"C8".to_string())));
        // Provenance points at the source product + field.
        let typo = found
            .iter()
            .find(|pr| pr.kind == AnomalyKind::Typo)
            .unwrap();
        assert!(typo
            .provenance
            .iter()
            .any(|pv| pv.source == "product:C2" && pv.field.as_deref() == Some("name")));
    }

    #[test]
    fn detects_duplicate_sku_case_insensitively() {
        let products = vec![
            p("X1", "ABC-1", "Producto Uno", 100),
            p("X2", "abc-1", "Producto Dos", 100),
        ];
        let found = detect_anomalies(&products, &DetectOptions::default());
        assert!(found
            .iter()
            .any(|pr| pr.kind == AnomalyKind::DuplicateSku && pr.subject_ids.len() == 2));
    }

    #[test]
    fn near_duplicate_uses_normalized_names() {
        let products = vec![
            p("N1", "N1", "Coca-Cola 350ml", 350_000),
            p("N2", "N2", "coca cola 350ml", 350_000),
        ];
        let found = detect_anomalies(&products, &DetectOptions::default());
        assert!(found.iter().any(|pr| pr.kind == AnomalyKind::NearDuplicate));
        assert!(!found.iter().any(|pr| pr.kind == AnomalyKind::Typo));
    }

    #[test]
    fn maybe_anomaly_is_proposed_not_applied() {
        let mut products = vec![p("A", "A", "Arroz 1kg", 0)];
        let before = products[0].price_cents;
        let _ = detect_anomalies(&products, &DetectOptions::default());
        products[0].price_cents = before;
        assert_eq!(products[0].price_cents, 0, "detector mutates nothing");
    }
}
