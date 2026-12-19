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

/// The leading number of `text` and what follows it, trimmed. The number is what Rust's `f64`
/// reads (`1e3` included); `inf` and `NaN` are refused.
fn split_number(text: &str) -> Option<(f64, &str)> {
    let text = text.trim();
    let end = text
        .char_indices()
        .find(|&(i, c)| {
            let exponent_sign = (c == '-' || c == '+') && i > 0 && matches!(text.as_bytes()[i - 1], b'e' | b'E');
            !(c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' || exponent_sign || ((c == '-' || c == '+') && i == 0))
        })
        .map_or(text.len(), |(i, _)| i);
    // An `e` that starts no exponent ("5em") belongs to the unit, not the number.
    let mut end = end;
    while end > 0 && text[..end].parse::<f64>().is_err() {
        end -= 1;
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
        for bad in ["", "mm", "3 px", "3mm4", "inf", "NaN", "infmm", "1e400", "--3", "3..2mm", "e5"] {
            assert_eq!(parse_length(bad), None, "{bad:?}");
        }
    }
}
