//! Lengths in the units people measure paper in. Everything in this crate works in PDF points
//! (1/72 inch); a [`Unit`] turns a length typed in millimetres, centimetres, inches or points into
//! points and back, so the Print dialog, Preferences and automation convert one way.

/// A unit a length can be given or shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    Points,
    Inches,
    Millimetres,
    Centimetres,
}

impl Unit {
    /// Every unit, in the order a list offers them.
    pub const ALL: [Unit; 4] = [Unit::Millimetres, Unit::Centimetres, Unit::Inches, Unit::Points];

    /// Units per PDF point.
    pub fn per_point(self) -> f64 {
        match self {
            Unit::Points => 1.0,
            Unit::Inches => 1.0 / 72.0,
            Unit::Millimetres => 25.4 / 72.0,
            Unit::Centimetres => 2.54 / 72.0,
        }
    }

    /// `value` in this unit, in points.
    pub fn to_points(self, value: f64) -> f64 {
        value / self.per_point()
    }

    /// `points`, in this unit.
    pub fn from_points(self, points: f64) -> f64 {
        points * self.per_point()
    }

    /// The unit's short name: `pt`, `in`, `mm` or `cm`.
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Points => "pt",
            Unit::Inches => "in",
            Unit::Millimetres => "mm",
            Unit::Centimetres => "cm",
        }
    }

    /// The unit named by `name`, in any case: its symbol, or `points`, `inch(es)`,
    /// `millimetre(s)`/`millimeter(s)`, `centimetre(s)`/`centimeter(s)`, or `"` for inches.
    pub fn from_name(name: &str) -> Option<Unit> {
        let name = name.trim().to_ascii_lowercase();
        Some(match name.as_str() {
            "pt" | "pts" | "point" | "points" => Unit::Points,
            "in" | "inch" | "inches" | "\"" => Unit::Inches,
            "mm" | "millimetre" | "millimetres" | "millimeter" | "millimeters" => Unit::Millimetres,
            "cm" | "centimetre" | "centimetres" | "centimeter" | "centimeters" => Unit::Centimetres,
            _ => return None,
        })
    }
}

/// A length such as `12`, `-3mm`, `0.25 in` or `1.5cm`, in points: the number, then the unit if
/// any. A bare number is in points. `None` for anything else, a number that isn't finite
/// included.
pub fn parse_length(text: &str) -> Option<f64> {
    let (value, unit) = split_number(text)?;
    let unit = if unit.is_empty() { Unit::Points } else { Unit::from_name(unit)? };
    let points = unit.to_points(value);
    points.is_finite().then_some(points)
}

/// The longest length text read; anything longer is refused unread.
const MAX_LENGTH_TEXT: usize = 64;

/// The leading number of `text` and what follows it, trimmed: an optional sign, digits with at
/// most one decimal point, and an exponent (`1e3`) only when digits follow the `e`. Read in one
/// pass, and at most [`MAX_LENGTH_TEXT`] bytes; `inf` and `NaN` are refused.
fn split_number(text: &str) -> Option<(f64, &str)> {
    let text = text.trim();
    if text.len() > MAX_LENGTH_TEXT {
        return None;
    }
    let bytes = text.as_bytes();
    let digits_from = |mut i: usize| {
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let int_end = digits_from(end);
    let mut digits = int_end > end;
    end = int_end;
    if bytes.get(end) == Some(&b'.') {
        let frac_end = digits_from(end + 1);
        digits |= frac_end > end + 1;
        end = frac_end;
    }
    if !digits {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exp_end = digits_from(end + 1 + sign);
        if exp_end > end + 1 + sign {
            end = exp_end;
        }
    }
    let value: f64 = text[..end].parse().ok()?;
    value.is_finite().then_some((value, text[end..].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_convert_both_ways() {
        assert_eq!(Unit::Inches.to_points(8.5), 612.0);
        assert!((Unit::Millimetres.to_points(210.0) - 595.2756).abs() < 1e-3);
        assert!((Unit::Centimetres.from_points(72.0) - 2.54).abs() < 1e-12);
        assert_eq!(Unit::Points.from_points(12.5), 12.5);
        for unit in Unit::ALL {
            assert!((unit.from_points(unit.to_points(3.7)) - 3.7).abs() < 1e-12, "{unit:?}");
            assert_eq!(Unit::from_name(unit.symbol()), Some(unit));
            assert_eq!(Unit::from_name(&unit.symbol().to_uppercase()), Some(unit));
        }
        assert_eq!(Unit::from_name("Millimeters"), Some(Unit::Millimetres));
        assert_eq!(Unit::from_name("\""), Some(Unit::Inches));
        assert_eq!(Unit::from_name("px"), None);
    }

    #[test]
    fn a_length_reads_its_number_and_unit() {
        assert_eq!(parse_length("12"), Some(12.0));
        assert_eq!(parse_length("0.25in"), Some(18.0));
        assert_eq!(parse_length(" 0.25 IN "), Some(18.0));
        assert_eq!(parse_length("-1in"), Some(-72.0));
        assert_eq!(parse_length("+2pt"), Some(2.0));
        assert_eq!(parse_length("1e1pt"), Some(10.0));
        assert!((parse_length("1e-1in").unwrap() - 7.2).abs() < 1e-12);
        assert!((parse_length("25.4mm").unwrap() - 72.0).abs() < 1e-9);
        assert!((parse_length("2.54 cm").unwrap() - 72.0).abs() < 1e-9);
        assert_eq!(parse_length("1\""), Some(72.0));
        assert_eq!(parse_length(".5in"), Some(36.0));
        assert_eq!(parse_length("3.in"), Some(216.0));
        for bad in ["", "mm", "3 px", "3mm4", "inf", "NaN", "infmm", "1e400", "--3", "3..2mm", "e5", ".", "-.mm", "3e", "3e+mm"] {
            assert_eq!(parse_length(bad), None, "{bad:?}");
        }
    }

    /// A long malformed length is refused at once, not read prefix by prefix (Codex on #134).
    #[test]
    fn a_long_length_is_refused_unread() {
        let long = format!("{}..{}mm", "0".repeat(80_000), "0".repeat(80_000));
        let started = std::time::Instant::now();
        assert_eq!(parse_length(&long), None);
        assert_eq!(parse_length(&format!("{}mm", "1".repeat(65))), None, "past 64 characters");
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }
}
