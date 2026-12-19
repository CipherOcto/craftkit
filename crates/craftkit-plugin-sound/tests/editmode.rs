//! The **edit mode**: how the edits are made, and a mode the battery does
//! not know is refused by name.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_sound::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the sound battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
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

/// The session's own settings, as the battery says them.
fn settings(session: &mut Session) -> craftkit_sdk::serde_json::Value {
    session.execute("sound.session.set", &json!({})).expect("the session is read").data
}

/// The **edit mode** is the mode that was set, and the session says what
/// it is.
#[test]
fn the_edit_mode_is_the_one_that_was_set() {
    let mut session = session();
    assert_eq!(settings(&mut session)["edit_mode"], json!("slip"), "a session starts in slip");
    let outcome =
        session.execute("sound.edit.mode.set", &json!({ "mode": "grid" })).expect("the mode is set");
    assert_eq!(outcome.data["mode"], json!("grid"), "the answer says which mode it is");
    assert_eq!(settings(&mut session)["edit_mode"], json!("grid"), "the session says it too");
    let in_document = session.document().data["sound"]["edit_mode"].clone();
    assert_eq!(in_document, json!("grid"), "the document holds the edit mode");
    session.execute("sound.session.set", &json!({ "metronome": true })).expect("the metronome is set");
    assert_eq!(settings(&mut session)["edit_mode"], json!("grid"), "another setting keeps the edit mode");
    for mode in ["shuffle", "slip", "spot", "grid", "relative_grid"] {
        session
            .execute("sound.edit.mode.set", &json!({ "mode": mode }))
            .expect("the mode is one of the five");
        assert_eq!(settings(&mut session)["edit_mode"], json!(mode), "the mode is `{mode}`");
    }
}

/// A **mode the battery does not know** is refused by name, and the
/// session keeps the mode it had.
#[test]
fn a_mode_the_battery_does_not_know_is_refused() {
    let mut session = session();
    session.execute("sound.edit.mode.set", &json!({ "mode": "grid" })).expect("the mode is set");
    let refused = session
        .execute("sound.edit.mode.set", &json!({ "mode": "trim" }))
        .expect_err("trim is not an edit mode");
    let message = refused.to_string();
    assert!(message.contains("not one"), "the refusal says why: {message}");
    assert!(message.contains("relative_grid"), "and names the modes: {message}");
    let refused = session
        .execute("sound.edit.mode.set", &json!({ "mode": "  " }))
        .expect_err("an empty mode is not a mode");
    assert!(refused.to_string().contains("not one"), "the refusal says why: {refused}");
    assert_eq!(settings(&mut session)["edit_mode"], json!("grid"), "the session keeps the mode it had");
}
