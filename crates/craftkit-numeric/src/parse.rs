//! Real-world lengths typed as a drawing writes them: `55 5/8"`,
//! `4'-7 1/2"`, `12'`, `1200mm`, `1.2 m`, or a bare `55.625` in
//! millimetres.
//!
//! The notation picks the unit, so someone copying `55 5/8"` off a plan
//! does not convert it to `55.625` and pick inches by hand. Anything
//! not read in full is refused with the reason, never guessed at: a
//! misread length shows as confidently wrong numbers rather than as an
//! error.
//!
//! # The rules
//!
//! - Typographic primes and curly quotes count as `'` and `"`, since
//!   text copied out of a drawing usually has them.
//! - The hyphen in `4'-7 1/2"` separates feet from inches; it is not a
//!   sign.
//! - Commas are thousands separators only in whole groups of three.
//! - A length must be greater than zero, and an inch part of twelve or
//!   more is refused rather than carried.
//! - An unknown notation is refused **by name**, carrying the input.

use crate::{Length, MAX_MILLIMETRES};

/// The longest text read as a length, in characters.
pub const MAX_LENGTH_TEXT: usize = 64;

/// Why a typed length could not be read.
#[derive(Debug, Clone, PartialEq)]
pub enum LengthError {
    /// The text was empty.
    Empty,
    /// The text was longer than [`MAX_LENGTH_TEXT`].
    TooLong,
    /// The text was not a length notation this reads.
    Unrecognised {
        /// The text that was refused.
        input: String,
    },
    /// A fraction was divided by zero.
    ZeroDenominator {
        /// The text that was refused.
        input: String,
    },
    /// The length was zero, negative or not finite.
    NotPositive {
        /// The text that was refused.
        input: String,
    },
    /// An inch part after the feet was twelve or more.
    InchesOutOfRange {
        /// The text that was refused.
        input: String,
        /// The inch part that was out of range.
        inches: f64,
    },
    /// The length was longer than any drawing measures.
    TooLarge {
        /// The text that was refused.
        input: String,
    },
}

impl std::fmt::Display for LengthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LengthError::Empty => write!(f, "type the real length, for example 55 5/8\" or 4'-7 1/2\""),
            LengthError::TooLong => write!(f, "a length is at most {MAX_LENGTH_TEXT} characters"),
            LengthError::Unrecognised { input } => write!(
                f,
                "couldn't read {input:?} as a length; try 55 5/8\", 4'-7 1/2\", 12', 1200mm, or a plain \
                 number like 55.625"
            ),
            LengthError::ZeroDenominator { input } => write!(f, "{input:?} has a fraction divided by zero"),
            LengthError::NotPositive { input } => {
                write!(f, "a length must be greater than zero, and {input:?} is not")
            }
            LengthError::InchesOutOfRange { input, inches } => {
                write!(f, "{input:?} has {inches} inches after the feet; that part should be under 12")
            }
            LengthError::TooLarge { input } => write!(
                f,
                "{input:?} is longer than any drawing measures; the most is {MAX_MILLIMETRES} millimetres"
            ),
        }
    }
}

impl std::error::Error for LengthError {}

/// The unit a length notation named.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Millimetre,
    Centimetre,
    Metre,
    Kilometre,
    Inch,
    Foot,
    /// Feet and inches together (`4'-7 1/2"`); the value is in feet.
    FeetInches,
    Yard,
    Mile,
}

/// A value in its unit, before it is turned into millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Typed {
    value: f64,
    unit: Option<Unit>,
}

/// Unit words after a number, longest first within a family so `mm` is
/// not read as `m`.
const METRIC: [(&str, Unit); 4] =
    [("km", Unit::Kilometre), ("mm", Unit::Millimetre), ("cm", Unit::Centimetre), ("m", Unit::Metre)];
const IMPERIAL: [(&str, Unit); 8] = [
    ("feet", Unit::Foot),
    ("ft", Unit::Foot),
    ("yards", Unit::Yard),
    ("yard", Unit::Yard),
    ("yd", Unit::Yard),
    ("miles", Unit::Mile),
    ("mile", Unit::Mile),
    ("mi", Unit::Mile),
];

impl Length {
    /// Read `input` as a **positive** real-world length.
    ///
    /// A bare number is in millimetres, the tree's unit; a suffix or a
    /// feet-and-inches notation names its own unit and is converted.
    pub fn parse(input: &str) -> Result<Length, LengthError> {
        if input.chars().count() > MAX_LENGTH_TEXT {
            return Err(LengthError::TooLong);
        }
        let norm: String = input
            .chars()
            .map(|character| match character {
                '\u{2032}' | '\u{2018}' | '\u{2019}' => '\'',
                '\u{2033}' | '\u{201C}' | '\u{201D}' => '"',
                other => other,
            })
            .collect();
        let text = norm.trim();
        if text.is_empty() {
            return Err(LengthError::Empty);
        }
        let parsed =
            read(text, input).ok_or_else(|| LengthError::Unrecognised { input: input.to_owned() })??;
        if !parsed.value.is_finite() || parsed.value <= 0.0 {
            return Err(LengthError::NotPositive { input: input.to_owned() });
        }
        to_millimetres(parsed, input)
    }
}

/// Turn a value in its named unit into a `Length`.
fn to_millimetres(typed: Typed, input: &str) -> Result<Length, LengthError> {
    let factor = match typed.unit {
        None | Some(Unit::Millimetre) => 1.0,
        Some(Unit::Centimetre) => 10.0,
        Some(Unit::Metre) => 1000.0,
        Some(Unit::Kilometre) => 1_000_000.0,
        Some(Unit::Inch) => 25.4,
        Some(Unit::Foot) | Some(Unit::FeetInches) => 304.8,
        Some(Unit::Yard) => 914.4,
        Some(Unit::Mile) => 1_609_344.0,
    };
    Length::millimetres(typed.value * factor).map_err(|_| LengthError::TooLarge { input: input.to_owned() })
}

/// The value and unit of `text`, or `None` when it has no shape this
/// reads.
fn read(text: &str, input: &str) -> Option<Result<Typed, LengthError>> {
    let named = |value: Result<f64, LengthError>, unit: Unit| {
        Some(value.map(|value| Typed { value, unit: Some(unit) }))
    };
    for (suffix, unit) in METRIC {
        if let Some(head) = strip_suffix_ci(text, suffix) {
            let value = decimal(head.trim(), input);
            return named(value, unit);
        }
    }
    if let Some(index) = text.find('\'') {
        return Some(feet_inches(text, index, input));
    }
    if let Some(head) = strip_inch_marker(text) {
        let value = mixed(head.trim(), input);
        return named(value, Unit::Inch);
    }
    for (suffix, unit) in IMPERIAL {
        if let Some(head) = strip_suffix_ci(text, suffix) {
            let value = mixed(head.trim(), input);
            return named(value, unit);
        }
    }
    let value = mixed(text, input);
    Some(value.map(|value| Typed { value, unit: None }))
}

/// Feet before the first `'`, inches after it. One hyphen may separate
/// them, and needs inches after it; with inches present neither part
/// takes a sign, since `-0'-6"` would otherwise read as half a foot.
fn feet_inches(text: &str, index: usize, input: &str) -> Result<Typed, LengthError> {
    let unrecognised = || LengthError::Unrecognised { input: input.to_owned() };
    let feet_txt = text.get(..index).ok_or_else(unrecognised)?.trim();
    let rest = text.get(index.saturating_add(1)..).ok_or_else(unrecognised)?.trim_start();
    let (separated, rest) = match rest.strip_prefix('-') {
        Some(after) => (true, after.trim()),
        None => (false, rest.trim()),
    };
    let feet = mixed(feet_txt, input)?;
    if rest.is_empty() {
        if separated {
            return Err(unrecognised());
        }
        return Ok(Typed { value: feet, unit: Some(Unit::Foot) });
    }
    if [feet_txt, rest].iter().any(|part| part.starts_with(['-', '+'])) {
        return Err(unrecognised());
    }
    let inches = mixed(strip_inch_marker(rest).unwrap_or(rest).trim(), input)?;
    if !(0.0..12.0).contains(&inches) {
        return Err(LengthError::InchesOutOfRange { input: input.to_owned(), inches });
    }
    Ok(Typed { value: feet + inches / 12.0, unit: Some(Unit::FeetInches) })
}

/// `text` without a case-insensitive `suffix`.
fn strip_suffix_ci<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let head_len = text.len().checked_sub(suffix.len())?;
    let tail = text.get(head_len..)?;
    if tail.eq_ignore_ascii_case(suffix) { text.get(..head_len) } else { None }
}

/// `text` without a trailing inch marker (`"`, `in`, `inch`, `inches`),
/// when it has one.
fn strip_inch_marker(text: &str) -> Option<&str> {
    if let Some(head) = text.strip_suffix('"') {
        return Some(head);
    }
    ["inches", "inch", "in"].into_iter().find_map(|suffix| strip_suffix_ci(text, suffix))
}

/// `55 5/8`, `5/8` or `55.625`. Only a lone fraction's numerator may
/// carry a sign.
fn mixed(text: &str, input: &str) -> Result<f64, LengthError> {
    let unrecognised = || LengthError::Unrecognised { input: input.to_owned() };
    if text.is_empty() {
        return Err(unrecognised());
    }
    let Some(slash) = text.find('/') else {
        return decimal(text, input);
    };
    let head = text.get(..slash).ok_or_else(unrecognised)?;
    let start = head
        .char_indices()
        .rfind(|(_, character)| character.is_whitespace())
        .map_or(0, |(index, character)| index.saturating_add(character.len_utf8()));
    let whole_txt = text.get(..start).ok_or_else(unrecognised)?.trim();
    let (num, den) = text.get(start..).ok_or_else(unrecognised)?.split_once('/').ok_or_else(unrecognised)?;
    let (num, den) = (num.trim(), den.trim());
    // A sign belongs only on a lone numerator: `-0 1/2` or `-1/-2`
    // would otherwise turn positive.
    let signed = |part: &str| part.starts_with(['-', '+']);
    if signed(den) || (!whole_txt.is_empty() && (signed(whole_txt) || signed(num))) {
        return Err(unrecognised());
    }
    let num = decimal(num, input)?;
    let den = decimal(den, input)?;
    if den == 0.0 {
        return Err(LengthError::ZeroDenominator { input: input.to_owned() });
    }
    let whole = if whole_txt.is_empty() { 0.0 } else { decimal(whole_txt, input)? };
    Ok(whole + num / den)
}

/// A plain decimal; `inf` and `nan`, which Rust's float parser takes,
/// are not lengths. Commas are read only as thousands separators in
/// whole groups of three (`1,200`).
fn decimal(text: &str, input: &str) -> Result<f64, LengthError> {
    let unrecognised = || LengthError::Unrecognised { input: input.to_owned() };
    if !grouped(text.trim()) {
        return Err(unrecognised());
    }
    let cleaned: String = text.chars().filter(|character| *character != ',').collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty()
        || !cleaned
            .chars()
            .all(|character| character.is_ascii_digit() || matches!(character, '.' | '-' | '+' | 'e' | 'E'))
    {
        return Err(unrecognised());
    }
    let value = cleaned.parse::<f64>().map_err(|_| unrecognised())?;
    if !value.is_finite() {
        return Err(unrecognised());
    }
    Ok(value)
}

/// Whether every comma in `text` separates a whole group of three digits
/// in its integer part.
fn grouped(text: &str) -> bool {
    if !text.contains(',') {
        return true;
    }
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let int_end = unsigned.find(['.', 'e', 'E']).unwrap_or(unsigned.len());
    let (int, tail) = unsigned.split_at(int_end);
    if tail.contains(',') {
        return false;
    }
    let mut groups = int.split(',');
    let first_ok = groups.next().is_some_and(|group| {
        (1..=3).contains(&group.len()) && group.bytes().all(|byte| byte.is_ascii_digit())
    });
    first_ok && groups.all(|group| group.len() == 3 && group.bytes().all(|byte| byte.is_ascii_digit()))
}
