//! The **measurement** of a string: how wide it is, and what the
//! typeface could not measure.
//!
//! The tree's own typeface is drawn in code and does not have every
//! letter yet. A letter it lacks is measured as wide as an `n` — so a
//! label is never shorter than its text — and the measurement says which
//! characters those were, so a caller can tell.

use craftkit_font::{Font, Metrics};

/// What a string measures.
#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    /// How wide the string is, in the caller's units.
    pub width: f64,
    /// The characters the typeface did not have, in the order they came.
    pub missing: Vec<char>,
}

/// How wide a string is at a size, and what the typeface could not
/// measure.
///
/// `None` when the size is not a number: a size that is not a number has
/// no measurement, and the caller is told so rather than being handed a
/// width of nothing.
pub fn measure(text: &str, size: f64) -> Option<Measurement> {
    let metrics = Metrics::new(size)?;
    let font = Font::builtin();
    let unit = metrics.unit();
    let mut width = 0.0;
    let mut missing: Vec<char> = Vec::new();
    for character in text.chars() {
        match font.advance(character) {
            Some(advance) => width += advance * unit,
            None => {
                if !missing.contains(&character) {
                    missing.push(character);
                }
                // The width of an 'n': the tree's typeface has one, and it
                // is an ordinary letter.
                width += font.advance('n').unwrap_or(1.0) * unit;
            }
        }
    }
    Some(Measurement { width, missing })
}
