//! The **lines** of a settings file, and the **entries** they hold.
//!
//! A line of a settings file is a comment, a blank, or a key and a
//! value. The reader here is the strict one: a line it does not
//! understand is an error, and the error says what it did not
//! understand.

use crate::{
    Error, MAX_SETTINGS_BYTES, MAX_SETTINGS_KEY_LENGTH, MAX_SETTINGS_KEYS, MAX_SETTINGS_LINES,
    MAX_SETTINGS_VALUE_LENGTH, Value,
};

/// The **lines** of a file, without their ends.
pub fn lines(bytes: &[u8]) -> Result<Vec<String>, Error> {
    if bytes.len() > MAX_SETTINGS_BYTES {
        return Err(Error::TooLarge { what: "bytes", limit: MAX_SETTINGS_BYTES });
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::Malformed { line: 0, message: "the file is not text".to_string() })?;
    let mut out = Vec::new();
    for line in text.lines() {
        if out.len() >= MAX_SETTINGS_LINES {
            return Err(Error::TooLarge { what: "lines", limit: MAX_SETTINGS_LINES });
        }
        out.push(line.trim().to_string());
    }
    Ok(out)
}

/// One **entry** of a file: a key and a value.
///
/// A line that is a comment or a blank holds nothing, and the answer is
/// `None`. A line that is not a line of a settings file is an error.
pub fn entry(line: &str) -> Result<Option<(String, Value)>, String> {
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let Some((key, rest)) = line.split_once('=') else {
        return Err("there is no `=` in it".to_string());
    };
    let key = key.trim();
    if key.is_empty() {
        return Err("there is no key before the `=`".to_string());
    }
    if key.len() > MAX_SETTINGS_KEY_LENGTH {
        return Err(format!("the key is longer than {MAX_SETTINGS_KEY_LENGTH} characters"));
    }
    if !key.chars().all(|character| {
        character.is_ascii_alphanumeric() || character == '_' || character == '-' || character == '.'
    }) {
        return Err(format!("the key `{key}` holds a character a key does not hold"));
    }
    let rest = rest.trim();
    if rest.len() > MAX_SETTINGS_VALUE_LENGTH {
        return Err(format!("the value is longer than {MAX_SETTINGS_VALUE_LENGTH} characters"));
    }
    let value = Value::parse(rest)?;
    Ok(Some((key.to_string(), value)))
}

/// Whether the file holds more **keys** than the bound allows.
pub fn too_many_keys(count: usize) -> bool {
    count > MAX_SETTINGS_KEYS
}
