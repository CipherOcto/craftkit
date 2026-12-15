//! The **settings file**, read and written.

use std::path::PathBuf;

use craftkit_settings::{
    Error, MAX_SETTINGS_BYTES, MAX_SETTINGS_KEY_LENGTH, MAX_SETTINGS_KEYS, MAX_SETTINGS_LINES,
    MAX_SETTINGS_VALUE_LENGTH, Settings, Value,
};

/// A **file** of this test's own, so that the files do not mix.
fn a_file(name: &str) -> PathBuf {
    craftkit_scratch::file(&format!("craftkit-v2-settings-{name}-{}", std::process::id()))
        .expect("the file is made")
}

/// A settings file is read: the keys, and the values under them.
#[test]
fn a_settings_file_is_read() {
    let text = "\
# the settings of the tree
name = \"craftkit\"
zoom = 1.25
dark = true
count = 42
";
    let settings = Settings::read(text.as_bytes()).expect("the file is read");
    assert_eq!(settings.len(), 4, "the file holds four settings");
    assert_eq!(settings.get_text("name"), Some("craftkit"), "the text is the text");
    assert_eq!(settings.get_number("zoom"), Some(1.25), "the number is the number");
    assert_eq!(settings.get_flag("dark"), Some(true), "the flag is the flag");
    assert_eq!(settings.get_number("count"), Some(42.0), "and the whole number is a number");
    assert_eq!(settings.keys(), vec!["name", "zoom", "dark", "count"], "and the keys are in order");
}

/// The four kinds of value are kept apart.
#[test]
fn the_kinds_of_value_are_kept_apart() {
    let text = "a = \"1\"\nb = 1\nc = 1.0\n";
    let settings = Settings::read(text.as_bytes()).expect("the file is read");
    assert_eq!(settings.get("a"), Some(&Value::Text("1".to_string())), "a text is a text");
    assert_eq!(settings.get("b"), Some(&Value::Whole(1)), "a whole number is a whole number");
    assert_eq!(settings.get("c"), Some(&Value::Number(1.0)), "and a number is a number");
}

/// A file that is **not** a settings file is refused, and the refusal
/// says which line it was.
#[test]
fn a_file_that_is_not_a_settings_file_is_refused() {
    let text = "name = \"craftkit\"\nthis is not a line\n";
    match Settings::read(text.as_bytes()) {
        Err(Error::Malformed { message, .. }) => {
            assert!(message.contains("there is no `=`"), "the refusal says why: {message}");
        }
        other => panic!("the file is refused, and it was {other:?}"),
    }
}

/// A **damaged** file is recovered: what is there is kept, and what is
/// not is said.
#[test]
fn a_damaged_file_is_recovered() {
    let text = "name = \"craftkit\"\nthis is not a line\nzoom = 1.25\n";
    let (settings, skipped) = Settings::recover(text.as_bytes()).expect("the file is recovered");
    assert_eq!(settings.len(), 2, "the good lines are kept");
    assert_eq!(settings.get_text("name"), Some("craftkit"), "and the first one is right");
    assert_eq!(settings.get_number("zoom"), Some(1.25), "and the last one is right");
    assert_eq!(skipped.len(), 1, "and the bad line is said");
    assert!(skipped[0].contains("the line 2"), "and it is the line it was: {skipped:?}");
}

/// A settings file **written out** is read back as the file that went
/// in.
#[test]
fn a_settings_file_written_out_is_read_back() {
    let mut settings = Settings::new();
    settings.set("name", Value::Text("craftkit".to_string()));
    settings.set("zoom", Value::Number(1.25));
    settings.set("dark", Value::Flag(false));
    settings.set("count", Value::Whole(7));
    settings.set("note", Value::Text("a \"quote\" and a \\ backslash".to_string()));
    let text = settings.to_text();
    let back = Settings::read(text.as_bytes()).expect("the file is read");
    assert_eq!(back, settings, "the file is the settings that went in");
}

/// A settings file is **saved** where it stands, and loaded back.
#[test]
fn a_settings_file_is_saved_and_loaded() {
    let path = a_file("save");
    let mut settings = Settings::new();
    settings.set("name", Value::Text("craftkit".to_string()));
    settings.save(&path).expect("the file is written");
    let back = Settings::load(&path).expect("the file is loaded");
    assert_eq!(back.get_text("name"), Some("craftkit"), "and it is the file that was written");
}

/// A file that is **not there** is an error, and the error says so.
#[test]
fn a_file_that_is_not_there_is_an_error() {
    let path = a_file("missing");
    match Settings::load(&path) {
        Err(Error::Missing(_)) => {}
        other => panic!("the file is refused, and it was {other:?}"),
    }
}

/// A key that is put again is **replaced**, and the answer says so.
#[test]
fn a_key_that_is_put_again_is_replaced() {
    let mut settings = Settings::new();
    assert!(!settings.set("name", Value::Text("one".to_string())), "the key was not there");
    assert!(settings.set("name", Value::Text("two".to_string())), "and now it is");
    assert_eq!(settings.len(), 1, "and there is still one key");
    assert_eq!(settings.get_text("name"), Some("two"), "with the new value");
    assert!(settings.remove("name"), "the key is taken away");
    assert!(settings.is_empty(), "and nothing is left");
}

/// The **bounds** of the crate are the bounds it says they are.
#[test]
fn the_bounds_of_the_crate_are_named() {
    let bytes = MAX_SETTINGS_BYTES;
    let lines = MAX_SETTINGS_LINES;
    let keys = MAX_SETTINGS_KEYS;
    let key_length = MAX_SETTINGS_KEY_LENGTH;
    let value_length = MAX_SETTINGS_VALUE_LENGTH;
    assert!(bytes > 0, "a file may hold something");
    assert!(lines > 0 && keys > 0, "and so may a line and a key");
    assert!(key_length > 0 && value_length > 0, "and a key and a value may be read");
}
