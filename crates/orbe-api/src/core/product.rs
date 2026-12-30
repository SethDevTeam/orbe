//! Product entity. V2 invariants enforced at construction.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::DomainError;

/// A product in the inventory.
///
/// `id` is the SurrealDB record key (the part after `product:`).
/// Empty on creation; gate assigns.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Product {
    pub id: String,
    pub sku: String,
    pub name: String,
    /// Stock keeping unit price in COP cents. Integer to avoid float drift.
    pub price_cents: i64,
    pub stock: i32,
    /// Optional alert threshold for low-stock UI badge.
    pub min_stock: i32,
    /// Optional category slug (key of the `category` table).
    #[serde(default)]
    pub category: Option<String>,
    /// Optional supplier id (key of the `supplier` table).
    #[serde(default)]
    pub supplier: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Product {
    /// True when the product needs restocking: stock at or below the threshold.
    pub fn is_low_stock(&self) -> bool {
        self.stock <= self.min_stock
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewProduct {
    pub sku: String,
    pub name: String,
    pub price_cents: i64,
    pub stock: i32,
    pub min_stock: i32,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub supplier: Option<String>,
}

impl NewProduct {
    /// V2: ∀ Product → sku ∉ ∅, price ≥ 0, stock ≥ 0
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.sku.trim().is_empty() {
            return Err(DomainError::EmptySku);
        }
        if self.name.trim().is_empty() {
            return Err(DomainError::EmptyName);
        }
        if self.price_cents < 0 {
            return Err(DomainError::NegativePrice);
        }
        if self.stock < 0 {
            return Err(DomainError::NegativeStock);
        }
        if let Some(c) = &self.category {
            if c.trim().is_empty() {
                return Err(DomainError::EmptySlug);
            }
        }
        if let Some(s) = &self.supplier {
            if s.trim().is_empty() {
                return Err(DomainError::EmptySupplier);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> NewProduct {
        NewProduct {
            sku: "A".into(),
            name: "x".into(),
            price_cents: 0,
            stock: 0,
            min_stock: 0,
            category: None,
            supplier: None,
        }
    }

    #[test]
    fn rejects_empty_sku() {
        let p = NewProduct {
            sku: " ".into(),
            ..base()
        };
        assert!(matches!(p.validate(), Err(DomainError::EmptySku)));
    }

    #[test]
    fn rejects_negative_price() {
        let p = NewProduct {
            price_cents: -1,
            ..base()
        };
        assert!(matches!(p.validate(), Err(DomainError::NegativePrice)));
    }

    #[test]
    fn rejects_negative_stock() {
        let p = NewProduct {
            stock: -1,
            ..base()
        };
        assert!(matches!(p.validate(), Err(DomainError::NegativeStock)));
    }

    #[test]
    fn accepts_zero_price_and_stock() {
        base().validate().unwrap();
    }

    #[test]
    fn rejects_empty_category_and_supplier_refs() {
        let c = NewProduct {
            category: Some("  ".into()),
            ..base()
        };
        assert!(matches!(c.validate(), Err(DomainError::EmptySlug)));
        let s = NewProduct {
            supplier: Some("".into()),
            ..base()
        };
        assert!(matches!(s.validate(), Err(DomainError::EmptySupplier)));
    }

    #[test]
    fn accepts_category_and_supplier_refs() {
        let p = NewProduct {
            category: Some("bebidas".into()),
            supplier: Some("distribuidora-norte".into()),
            ..base()
        };
        p.validate().unwrap();
    }

    #[test]
    fn low_stock_threshold() {
        let mut p = Product {
            id: "A".into(),
            sku: "A".into(),
            name: "x".into(),
            price_cents: 0,
            stock: 10,
            min_stock: 5,
            category: None,
            supplier: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert!(!p.is_low_stock());
        p.stock = 5;
        assert!(p.is_low_stock());
        p.stock = 4;
        assert!(p.is_low_stock());
    }
}
