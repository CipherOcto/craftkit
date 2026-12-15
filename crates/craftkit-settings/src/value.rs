//! The **value** of a setting: a text, a whole number, a number, or a
//! flag.
//!
//! The four are kept apart, because a file that says `1` and a file that
//! says `1.0` say different things: the first is a whole number and the
//! second is a number, and a reader that mixed them would lose the
//! difference.

use std::fmt;

/// One **value** of a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A text, in quotes.
    Text(String),
    /// A whole number.
    Whole(i64),
    /// A number with a point in it.
    Number(f64),
    /// A flag: `true` or `false`.
    Flag(bool),
}

impl Value {
    /// **Read** a value from the text of a line.
    ///
    /// The text of a value is a text in quotes, a whole number, a
    /// number, or one of the two words `true` and `false`. Anything else
    /// is an error, and the error says what was read.
    pub fn parse(text: &str) -> Result<Value, String> {
        if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
            return Ok(Value::Text(unquote(&text[1..text.len() - 1])?));
        }
        match text {
            "true" => return Ok(Value::Flag(true)),
            "false" => return Ok(Value::Flag(false)),
            _ => {}
        }
        if let Ok(value) = text.parse::<i64>() {
            return Ok(Value::Whole(value));
        }
        if let Ok(value) = text.parse::<f64>() {
            if value.is_finite() {
                return Ok(Value::Number(value));
            }
            return Err(format!("`{text}` is not a number a file can hold"));
        }
        Err(format!("`{text}` is not a value"))
    }

    /// The value as the **file** writes it.
    pub fn to_text(&self) -> String {
        match self {
            Value::Text(text) => quote(text),
            Value::Whole(value) => value.to_string(),
            Value::Number(value) => {
                let mut text = format!("{value}");
                if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                    text.push_str(".0");
                }
                text
            }
            Value::Flag(value) => value.to_string(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_text())
    }
}

/// A **text** in quotes, with the escapes a file holds.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// The **text** inside the quotes, with the escapes read back.
fn unquote(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        let Some(escape) = characters.next() else {
            return Err("the text ends with a backslash".to_string());
        };
        match escape {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            other => return Err(format!("`\\{other}` is not an escape")),
        }
    }
    Ok(out)
}
