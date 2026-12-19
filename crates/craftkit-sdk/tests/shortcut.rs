//! **The keyboard shortcuts**: a key names a command.
//!
//! A shortcut is a mapping from a key to a command the tree has. The
//! command is named by its id and the registry is the list of the
//! commands the tree has, so a shortcut that names a command the tree
//! does not have is refused by that name.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The ecosystem: the SDK's own commands.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the SDK's contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A shortcut that names a command the tree **has** is bound.
#[test]
fn a_shortcut_that_names_a_command_the_tree_has_is_bound() {
    let mut session = session();
    let outcome = session
        .execute("sdk.shortcut.bind", &json!({ "key": " Space ", "command": "view.save" }))
        .expect("the shortcut is bound");
    assert_eq!(outcome.data["key"], json!("Space"), "the key is trimmed: {outcome:?}");
    assert_eq!(outcome.data["command"], json!("view.save"), "the command is named");
    let table = session.document().data["craftkit/shortcuts"].clone();
    assert_eq!(table["Space"], json!("view.save"), "the document holds the binding: {table}");
}

/// A shortcut that names a command the tree **does not have** is refused
/// by that name.
#[test]
fn a_shortcut_that_names_a_command_the_tree_does_not_have_is_refused() {
    let mut session = session();
    let error = session
        .execute("sdk.shortcut.bind", &json!({ "key": "Space", "command": "nothing.here" }))
        .expect_err("there is no such command");
    let text = error.to_string();
    assert!(text.contains("nothing.here"), "the refusal names the command: {text}");
    assert!(
        session.document().data.get("craftkit/shortcuts").is_none(),
        "nothing was written before the check"
    );
}

/// A key **bound twice** is refused, and the refusal names the command it
/// is bound to already.
#[test]
fn a_key_bound_twice_is_refused() {
    let mut session = session();
    session
        .execute("sdk.shortcut.bind", &json!({ "key": "Space", "command": "view.save" }))
        .expect("the shortcut is bound");
    let error = session
        .execute("sdk.shortcut.bind", &json!({ "key": "Space", "command": "view.restore" }))
        .expect_err("the key is bound already");
    let text = error.to_string();
    assert!(text.contains("view.save"), "the refusal names the command that holds the key: {text}");
    assert_eq!(
        session.document().data["craftkit/shortcuts"]["Space"],
        json!("view.save"),
        "the first binding is untouched"
    );
}

/// A key **over the cap** is refused, and the cap is the tree's own.
#[test]
fn a_key_over_the_cap_is_refused() {
    let mut session = session();
    let key = "k".repeat(craftkit_sdk::shortcut::MAX_SHORTCUT_CHARS + 1);
    let error = session
        .execute("sdk.shortcut.bind", &json!({ "key": key, "command": "view.save" }))
        .expect_err("the key is longer than the cap");
    let text = error.to_string();
    assert!(text.contains("characters"), "the refusal says the cap: {text}");
    assert!(
        session.document().data.get("craftkit/shortcuts").is_none(),
        "nothing was written before the check"
    );
}
