//! Pure quantity-control state for the stock stepper (no Dioxus, no I/O).
//!
//! The control has three zones: minus button, value button (opens the keypad),
//! plus button. It edits a **signed** delta in `MIN_MAGNITUDE..=MAX_MAGNITUDE`;
//! crossing zero flips `In` ↔ `Out` (never storing a sign that contradicts the
//! kind). `Adjust` keeps the sign. The keypad edits the magnitude through the
//! `Keypad` buffer.

use crate::core::MovementKind;

pub const MIN_MAGNITUDE: i32 = 1;
pub const MAX_MAGNITUDE: i32 = 999_999;
const MAX_DIGITS: usize = 6;

/// Valid `(kind, delta)` pair. Invariant: `delta != 0`, `|delta| <= MAX`,
/// `In ⇒ delta > 0`, `Out ⇒ delta < 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Qty {
    kind: MovementKind,
    delta: i32,
}

/// Result of a step: the new state plus whether the kind flipped In↔Out
/// (drives the shake feedback on the kind control).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepResult {
    pub qty: Qty,
    pub flipped: bool,
}

impl Qty {
    pub fn initial() -> Self {
        Self {
            kind: MovementKind::In,
            delta: 1,
        }
    }

    pub fn kind(self) -> MovementKind {
        self.kind
    }

    pub fn delta(self) -> i32 {
        self.delta
    }

    pub fn magnitude(self) -> i32 {
        self.delta.abs()
    }

    fn sign(self) -> i32 {
        if self.delta < 0 {
            -1
        } else {
            1
        }
    }

    /// Right half of the stepper: add stock.
    pub fn plus(self) -> StepResult {
        self.shift(1)
    }

    /// Left half of the stepper: subtract stock.
    pub fn minus(self) -> StepResult {
        self.shift(-1)
    }

    fn shift(self, by: i32) -> StepResult {
        let next = self.delta + by;
        // Crossing zero jumps straight to the opposite unit — qty is never 0.
        let delta = if next == 0 {
            if by > 0 {
                MIN_MAGNITUDE
            } else {
                -MIN_MAGNITUDE
            }
        } else {
            next.clamp(-MAX_MAGNITUDE, MAX_MAGNITUDE)
        };
        let new_kind = match self.kind {
            MovementKind::Adjust => MovementKind::Adjust,
            _ if delta < 0 => MovementKind::Out,
            _ => MovementKind::In,
        };
        StepResult {
            qty: Self {
                kind: new_kind,
                delta,
            },
            flipped: new_kind != self.kind,
        }
    }

    /// Explicit kind choice: aligns the sign with the kind. `Adjust` keeps the
    /// current signed value so a correction can go either way.
    pub fn with_kind(self, kind: MovementKind) -> Self {
        let delta = match kind {
            MovementKind::In => self.magnitude(),
            MovementKind::Out => -self.magnitude(),
            MovementKind::Adjust => self.delta,
        };
        Self { kind, delta }
    }

    /// Keypad apply: replaces the magnitude, keeps the current sign/kind.
    pub fn with_magnitude(self, magnitude: i32) -> Self {
        let mag = magnitude.clamp(MIN_MAGNITUDE, MAX_MAGNITUDE);
        Self {
            kind: self.kind,
            delta: self.sign() * mag,
        }
    }

    /// Signed label for the field: `+5` / `−3`.
    pub fn label(self) -> String {
        if self.delta > 0 {
            format!("+{}", self.delta)
        } else {
            format!("−{}", -self.delta)
        }
    }
}

/// Colombian-style thousands grouping for a positive peso amount: `3500` →
/// `"3.500"`. Digits are the only input accepted (used by the price field).
pub fn format_thousands(n: i64) -> String {
    let digits = n.max(0).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Parse a formatted price field ("$ 3.500", "3500", "3.500") into pesos.
pub fn parse_price_pesos(raw: &str) -> i64 {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }
    digits.parse::<i64>().unwrap_or(0).min(999_999_999_999)
}

/// Truncate list-row text to at most `max` chars (ellipsis included).
pub fn truncate_text(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if s.chars().count() <= max {
        return s.to_string();
    }
    if max == 1 {
        return "…".to_string();
    }
    let cut: String = s.chars().take(max - 1).collect();
    format!("{cut}…")
}

/// Keypad buffer: digits only, max 6 digits / `MAX_MAGNITUDE`, `000` shortcut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keypad {
    digits: String,
}

impl Keypad {
    /// Seed the buffer with the current magnitude (e.g. opening the popup).
    pub fn with_value(value: i32) -> Self {
        Self {
            digits: value.abs().clamp(MIN_MAGNITUDE, MAX_MAGNITUDE).to_string(),
        }
    }

    pub fn push_digit(&mut self, digit: u8) {
        if digit > 9 {
            return;
        }
        if self.digits == "0" {
            self.digits.clear();
        }
        let mut candidate = self.digits.clone();
        candidate.push(char::from(b'0' + digit));
        if candidate.len() > MAX_DIGITS {
            return;
        }
        if candidate.parse::<i32>().unwrap_or(0) > MAX_MAGNITUDE {
            return;
        }
        self.digits = candidate;
    }

    /// `000` key: append three zeros only when the whole append stays in range.
    pub fn push_thousand(&mut self) {
        if self.digits.is_empty() || self.digits == "0" {
            self.push_digit(0);
            return;
        }
        let mut candidate = self.digits.clone();
        candidate.push_str("000");
        if candidate.len() <= MAX_DIGITS
            && candidate.parse::<i32>().is_ok_and(|v| v <= MAX_MAGNITUDE)
        {
            self.digits = candidate;
        }
    }

    pub fn backspace(&mut self) {
        self.digits.pop();
    }

    pub fn value(&self) -> i32 {
        self.digits.parse().unwrap_or(0)
    }

    pub fn is_applyable(&self) -> bool {
        self.value() >= MIN_MAGNITUDE
    }

    /// Text shown in the popup field (`0` when empty).
    pub fn display(&self) -> String {
        if self.digits.is_empty() {
            "0".into()
        } else {
            self.digits.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_is_in_plus_one() {
        let q = Qty::initial();
        assert_eq!(q.kind(), MovementKind::In);
        assert_eq!(q.delta(), 1);
        assert_eq!(q.label(), "+1");
    }

    #[test]
    fn minus_from_plus_one_flips_to_out() {
        let s = Qty::initial().minus();
        assert_eq!(s.qty.kind(), MovementKind::Out);
        assert_eq!(s.qty.delta(), -1);
        assert!(s.flipped);
        assert_eq!(s.qty.label(), "−1");
    }

    #[test]
    fn plus_from_minus_one_flips_back_to_in() {
        let out = Qty::initial().minus().qty;
        let s = out.plus();
        assert_eq!(s.qty.kind(), MovementKind::In);
        assert_eq!(s.qty.delta(), 1);
        assert!(s.flipped);
    }

    #[test]
    fn stepping_never_hits_zero() {
        let mut q = Qty::initial();
        for _ in 0..10 {
            q = q.minus().qty;
            assert_ne!(q.delta(), 0);
        }
        for _ in 0..20 {
            q = q.plus().qty;
            assert_ne!(q.delta(), 0);
        }
    }

    #[test]
    fn clamps_at_max_and_min() {
        let mut q = Qty {
            kind: MovementKind::In,
            delta: MAX_MAGNITUDE,
        };
        let s = q.plus();
        assert_eq!(s.qty.delta(), MAX_MAGNITUDE);
        assert!(!s.flipped);

        q = Qty {
            kind: MovementKind::Out,
            delta: -MAX_MAGNITUDE,
        };
        let s = q.minus();
        assert_eq!(s.qty.delta(), -MAX_MAGNITUDE);
        assert!(!s.flipped);
    }

    #[test]
    fn with_kind_aligns_sign_and_keeps_magnitude() {
        let q = Qty::initial().plus().qty.plus().qty; // +3
        let out = q.with_kind(MovementKind::Out);
        assert_eq!(out.delta(), -3);
        assert_eq!(out.kind(), MovementKind::Out);
        let back = out.with_kind(MovementKind::In);
        assert_eq!(back.delta(), 3);
        assert_eq!(back.kind(), MovementKind::In);
    }

    #[test]
    fn adjust_keeps_signed_value_and_never_flips() {
        let adj = Qty::initial().with_kind(MovementKind::Adjust);
        let down = adj.minus().qty;
        assert_eq!(down.kind(), MovementKind::Adjust);
        assert_eq!(down.delta(), -1);
        assert!(!adj.minus().flipped);
        // Crossing zero in Adjust does not switch to In/Out.
        assert_eq!(down.plus().qty.kind(), MovementKind::Adjust);
    }

    #[test]
    fn with_magnitude_preserves_sign_and_clamps() {
        let out = Qty::initial().with_kind(MovementKind::Out);
        assert_eq!(out.with_magnitude(25).delta(), -25);
        assert_eq!(out.with_magnitude(0).delta(), -MIN_MAGNITUDE);
        assert_eq!(
            out.with_magnitude(MAX_MAGNITUDE + 10).delta(),
            -MAX_MAGNITUDE
        );

        let inc = Qty::initial();
        assert_eq!(inc.with_magnitude(7).delta(), 7);
    }

    #[test]
    fn formats_prices_and_truncates_row_text() {
        assert_eq!(format_thousands(0), "0");
        assert_eq!(format_thousands(3500), "3.500");
        assert_eq!(format_thousands(1234567), "1.234.567");
        assert_eq!(format_thousands(-5), "0");
        assert_eq!(parse_price_pesos("3.500"), 3500);
        assert_eq!(parse_price_pesos("$ 1.234.567"), 1234567);
        assert_eq!(parse_price_pesos("abc"), 0);
        assert_eq!(truncate_text("corto", 20), "corto");
        assert_eq!(
            truncate_text("razón muy larga para fila móvil", 20),
            "razón muy larga par…"
        );
        assert_eq!(
            truncate_text("123456789012345678901", 20).chars().count(),
            20
        );
    }

    #[test]
    fn keypad_starts_empty_so_first_digit_replaces() {
        let k = Keypad::default();
        assert_eq!(k.display(), "0");
        assert!(!k.is_applyable());
        let mut k = Keypad::default();
        k.push_digit(5);
        assert_eq!(k.value(), 5, "first digit must not append to previous qty");
    }

    #[test]
    fn keypad_digits_leading_zero_and_backspace() {
        let mut k = Keypad::default();
        k.push_digit(0);
        k.push_digit(5); // leading zero is dropped
        assert_eq!(k.display(), "5");
        k.push_digit(2);
        assert_eq!(k.value(), 52);
        k.backspace();
        assert_eq!(k.value(), 5);
        k.backspace();
        assert_eq!(k.display(), "0");
        assert!(!k.is_applyable());
    }

    #[test]
    fn keypad_thousand_key_appends_three_zeros() {
        let mut k = Keypad::with_value(5);
        k.push_thousand();
        assert_eq!(k.value(), 5000);
        k.push_thousand();
        assert_eq!(k.value(), 5000); // rejected: 7 digits would exceed the cap
    }

    #[test]
    fn keypad_rejects_over_max_and_extra_digits() {
        let mut k = Keypad::with_value(999_999);
        k.push_digit(9);
        assert_eq!(k.value(), 999_999);

        let mut k = Keypad::default();
        for d in [9, 9, 9, 9, 9, 9] {
            k.push_digit(d);
        }
        assert_eq!(k.display(), "999999");
        k.push_digit(1);
        assert_eq!(k.display(), "999999");
    }

    #[test]
    fn keypad_applyable_from_one() {
        let mut k = Keypad::default();
        assert!(!k.is_applyable());
        k.push_digit(1);
        assert!(k.is_applyable());
        assert_eq!(k.value(), 1);
    }
}
