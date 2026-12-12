//! Language tags (BCP 47, the subset translation services use: `en`, `zh-Hant`, `pt-BR`).

use crate::Error;

/// A checked language tag: 2–3 letter primary language, then optional script (4 letters) and
/// region (2 letters or 3 digits) subtags. Stored in canonical case (`zh-Hant-TW`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Lang(String);

impl Lang {
    /// Parse a tag; `_` is accepted for `-`. Anything else is refused with the reason.
    pub fn parse(tag: &str) -> Result<Self, Error> {
        let tag = tag.trim();
        if tag.is_empty() || tag.len() > 16 {
            return Err(Error::Invalid(format!("'{tag}' is not a language tag (expected e.g. en, zh-Hant, pt-BR)")));
        }
        let mut out = String::with_capacity(tag.len());
        for (i, part) in tag.split(['-', '_']).enumerate() {
            let canonical = match (i, part.len()) {
                (0, 2 | 3) if part.chars().all(|c| c.is_ascii_alphabetic()) => part.to_ascii_lowercase(),
                (1, 4) if part.chars().all(|c| c.is_ascii_alphabetic()) => title_case(part),
                (1..=2, 2) if part.chars().all(|c| c.is_ascii_alphabetic()) => part.to_ascii_uppercase(),
                (1..=2, 3) if part.chars().all(|c| c.is_ascii_digit()) => part.to_owned(),
                _ => return Err(Error::Invalid(format!("'{tag}' is not a language tag (expected e.g. en, zh-Hant, pt-BR)"))),
            };
            if i > 0 {
                out.push('-');
            }
            out.push_str(&canonical);
        }
        Ok(Self(out))
    }

    /// The tag as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The primary language alone (`zh` for `zh-Hant`).
    pub fn primary(&self) -> &str {
        self.0.split('-').next().unwrap_or(&self.0)
    }
}

impl std::fmt::Display for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, c) in s.chars().enumerate() {
        if i == 0 {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}
