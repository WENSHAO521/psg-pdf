//! How many characters a keyboard's "delete" means.

/// The text on either side of the cursor, as last shown, and what was typed since.
#[derive(Clone, Default)]
pub struct Around {
    before: String,
    after: String,
}

impl Around {
    #[must_use]
    pub fn new(before: &str, after: &str) -> Self {
        Self { before: before.into(), after: after.into() }
    }

    /// `text` was typed at the cursor.
    pub fn typed(&mut self, text: &str) {
        self.before.push_str(text);
    }

    /// This many characters around the cursor were deleted.
    pub fn deleted(&mut self, before: usize, after: usize) {
        let keep = self.before.char_indices().rev().take(before).last().map_or(self.before.len(), |(at, _)| at);
        self.before.truncate(keep);
        self.after = self.after.chars().skip(after).collect();
    }

    /// The characters in this many UTF-16 units before and after the cursor. Beyond the text known
    /// here (a password's isn't) a character counts as one unit.
    #[must_use]
    pub fn characters(&self, before: usize, after: usize) -> (usize, usize) {
        (count(self.before.chars().rev(), before), count(self.after.chars(), after))
    }
}

fn count(text: impl Iterator<Item = char>, units: usize) -> usize {
    let (mut left, mut characters) = (units, 0);
    for c in text {
        if left == 0 {
            break;
        }
        left = left.saturating_sub(c.len_utf16());
        characters += 1;
    }
    characters + left
}
