//! `craftkit-settings` — the **settings file**, read and written.
//!
//! # What this is
//!
//! A settings file is the handful of facts a program remembers between
//! one run and the next: the name it is called by, the zoom it opens at,
//! the colour it draws with. It is a **file of key and value**, and the
//! format is the **flat** half of TOML:
//!
//! ```text
//! # the settings of the tree
//! name = "craftkit"
//! zoom = 1.25
//! dark = true
//! ```
//!
//! A line is a **comment**, a **blank**, or a **key** and a **value**.
//! The value is a text in quotes, a whole number, a number with a point
//! in it, or one of the two words `true` and `false`.
//!
//! # The two readings
//!
//! - **Reading it** is strict: a file with a line the reader does not
//!   understand is **refused**, and the reader says which line it was.
//!   A settings file that is half read is a settings file that is half
//!   the user's.
//! - **Recovering it** is kind: the reader keeps every line it
//!   understands and **says what it skipped**, so a file that a program
//!   damaged can still be opened — and the caller can tell the user
//!   that half of it was lost.
//!
//! # What the port found
//!
//! - **The upstream's settings file is not one file.** It is a store of
//!   several: the settings of the program, the **profiles**, the
//!   **presets** and the paths they live at. This crate is one file of
//!   key and value, and the rest is a later arc: a settings file that
//!   holds a document is a different thing from a settings file that
//!   holds a name and a zoom.
//! - **The upstream keeps a copy of the last good file.** This crate
//!   does not write a copy, and it does not restore one: the file is
//!   written where it stands. Replacing a file so that it is never half
//!   written is the **atomic** crate's work, and it is the next arc.
//!
//! # What is not here
//!
//! - **The file is replaced, not written where it stands.** The
//!   replacement is the tree's own **atomic** library: the new
//!   contents go to a stage file beside the file, and the stage is
//!   renamed over the file.
//! - **There is no place of its own.** The tree has no opinion about
//!   where a settings file lives, and this crate takes a path.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod file;
mod value;

pub use value::Value;

use std::fmt;
use std::path::Path;

/// The most **bytes** one settings file may hold.
pub const MAX_SETTINGS_BYTES: usize = 1024 * 1024;

/// The most **lines** one settings file may hold.
pub const MAX_SETTINGS_LINES: usize = 10_000;

/// The most **keys** one settings file may hold.
pub const MAX_SETTINGS_KEYS: usize = 1_000;

/// The most **characters** in the key of a setting.
pub const MAX_SETTINGS_KEY_LENGTH: usize = 128;

/// The most **characters** in the value of a setting.
pub const MAX_SETTINGS_VALUE_LENGTH: usize = 8_192;

/// Why a settings file could not be read, or not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A line of the file is not a line this reader understands.
    Malformed {
        /// The line the reader stopped at, counting from one.
        line: usize,
        /// What was wrong with it.
        message: String,
    },
    /// A bound of this crate was reached.
    TooLarge {
        /// What was too large.
        what: &'static str,
        /// The bound that was reached.
        limit: usize,
    },
    /// The file is not there.
    Missing(String),
    /// The file could not be read, or written.
    Io(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed { line, message } => {
                write!(f, "the line {line} of the file is not a line of a settings file: {message}")
            }
            Error::TooLarge { what, limit } => {
                write!(f, "the file holds more than {limit} {what}")
            }
            Error::Missing(message) => write!(f, "the file is not there: {message}"),
            Error::Io(message) => write!(f, "the file could not be read or written: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// The **settings** of a program: the facts it remembers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    entries: Vec<(String, Value)>,
}

impl Settings {
    /// Settings that hold nothing.
    pub fn new() -> Settings {
        Settings::default()
    }

    /// **Read** a settings file, and refuse a file that is not one.
    ///
    /// The reader is strict: a line it does not understand is an error,
    /// and the error says which line it was.
    pub fn read(bytes: &[u8]) -> Result<Settings, Error> {
        let mut settings = Settings::new();
        let mut skipped = Vec::new();
        let lines = file::lines(bytes)?;
        for (number, line) in lines.iter().enumerate() {
            match file::entry(line) {
                Ok(Some((key, value))) => {
                    if settings.get(&key).is_some() {
                        return Err(Error::Malformed {
                            line: number + 1,
                            message: format!("the key `{key}` is in the file twice"),
                        });
                    }
                    if file::too_many_keys(settings.len() + 1) {
                        return Err(Error::TooLarge { what: "keys", limit: MAX_SETTINGS_KEYS });
                    }
                    settings.set(&key, value);
                }
                Ok(None) => {}
                Err(message) => {
                    skipped.push(format!("the line {}: {message}", number + 1));
                }
            }
        }
        if skipped.is_empty() {
            Ok(settings)
        } else {
            Err(Error::Malformed { line: 0, message: skipped.join("; ") })
        }
    }

    /// **Recover** a settings file: keep what is there, and say what is
    /// not.
    ///
    /// The answer is the settings, and the lines that were skipped.
    pub fn recover(bytes: &[u8]) -> Result<(Settings, Vec<String>), Error> {
        let mut settings = Settings::new();
        let mut skipped = Vec::new();
        let lines = file::lines(bytes)?;
        for (number, line) in lines.iter().enumerate() {
            match file::entry(line) {
                Ok(Some((key, value))) => {
                    if settings.get(&key).is_some() {
                        skipped
                            .push(format!("the line {}: the key `{key}` is in the file twice", number + 1));
                        continue;
                    }
                    if file::too_many_keys(settings.len() + 1) {
                        return Err(Error::TooLarge { what: "keys", limit: MAX_SETTINGS_KEYS });
                    }
                    settings.set(&key, value);
                }
                Ok(None) => {}
                Err(message) => {
                    skipped.push(format!("the line {}: {message}", number + 1));
                }
            }
        }
        Ok((settings, skipped))
    }

    /// **Load** a settings file from a path.
    ///
    /// A file that is not there is an error, and a file that is damaged
    /// is an error: the caller may recover it by hand, and the file's
    /// own bytes are the only truth about it.
    pub fn load(path: &Path) -> Result<Settings, Error> {
        let bytes = std::fs::read(path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Error::Missing(path.display().to_string()),
            _ => Error::Io(format!("`{}`: {error}", path.display())),
        })?;
        Settings::read(&bytes)
    }

    /// **Save** the settings to a path.
    ///
    /// The file is **replaced** and not written where it stands: the
    /// new contents go to a stage file beside it, and the stage is
    /// renamed over the file. A machine that stops in the middle of the
    /// write leaves the file that was there, and not a file that is
    /// half a settings file.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let text = self.to_text();
        craftkit_atomic::replace(path, text.as_bytes())
            .map_err(|error| Error::Io(format!("`{}`: {error}", path.display())))
    }

    /// The **value** of a key, when the file has one.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(held, _)| held == key).map(|(_, value)| value)
    }

    /// The **text** of a key, when the file has one and it is a text.
    pub fn get_text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// The **number** of a key, when the file has one and it is a
    /// number.
    pub fn get_number(&self, key: &str) -> Option<f64> {
        match self.get(key) {
            Some(Value::Whole(value)) => Some(*value as f64),
            Some(Value::Number(value)) => Some(*value),
            _ => None,
        }
    }

    /// The **flag** of a key, when the file has one and it is a flag.
    pub fn get_flag(&self, key: &str) -> Option<bool> {
        match self.get(key) {
            Some(Value::Flag(value)) => Some(*value),
            _ => None,
        }
    }

    /// **Put** a value under a key, and say whether the key was there.
    ///
    /// A key that is there is **replaced**, and the answer says so; a
    /// key that is not there is added, and the answer says that too.
    pub fn set(&mut self, key: &str, value: Value) -> bool {
        for (held, slot) in self.entries.iter_mut() {
            if held == key {
                *slot = value;
                return true;
            }
        }
        self.entries.push((key.to_string(), value));
        false
    }

    /// **Take** a key away, and say whether it was there.
    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|(held, _)| held != key);
        before != self.entries.len()
    }

    /// How many **keys** the settings hold.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the settings hold **nothing**.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The **keys** of the settings, in order.
    pub fn keys(&self) -> Vec<&str> {
        self.entries.iter().map(|(key, _)| key.as_str()).collect()
    }

    /// The settings as the **file** writes them.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (key, value) in &self.entries {
            out.push_str(key);
            out.push_str(" = ");
            out.push_str(&value.to_text());
            out.push('\n');
        }
        out
    }
}
