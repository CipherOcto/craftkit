//! The **pre-roll**: a length of time the session plays before the
//! playhead, and a length that is not a length is refused.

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

/// The **pre-roll** is the length that was set, and the session says what
/// it is.
#[test]
fn the_preroll_is_the_length_that_was_set() {
    let mut session = session();
    assert_eq!(settings(&mut session)["pre_roll"], json!(0), "a session with no pre-roll plays none");
    let outcome =
        session.execute("sound.preroll.set", &json!({ "length": 4800 })).expect("the pre-roll is set");
    assert_eq!(outcome.data["pre_roll"], json!(4800), "the answer says how long it is");
    assert_eq!(settings(&mut session)["pre_roll"], json!(4800), "the session says it too");
    let settings_in_document = session.document().data["sound"]["pre_roll"].clone();
    assert_eq!(settings_in_document, json!(4800), "the document holds the pre-roll");
    session.execute("sound.session.set", &json!({ "metronome": true })).expect("the metronome is set");
    assert_eq!(settings(&mut session)["pre_roll"], json!(4800), "another setting keeps the pre-roll");
    let outcome =
        session.execute("sound.preroll.set", &json!({ "length": 0 })).expect("the pre-roll is cleared");
    assert_eq!(outcome.data["pre_roll"], json!(0), "no pre-roll is none");
}

/// A **length that is not a length** is refused, and the session keeps
/// the pre-roll it had.
#[test]
fn a_length_that_is_not_a_length_is_refused() {
    let mut session = session();
    session.execute("sound.preroll.set", &json!({ "length": 2400 })).expect("the pre-roll is set");
    let refused = session
        .execute("sound.preroll.set", &json!({ "length": -1 }))
        .expect_err("a negative pre-roll is refused");
    let message = refused.to_string();
    assert!(message.contains("not one"), "the refusal says why: {message}");
    let refused = session
        .execute("sound.preroll.set", &json!({ "length": 1.0e30 }))
        .expect_err("a pre-roll past the end of time is refused");
    assert!(refused.to_string().contains("past the end of time"), "the refusal says why: {refused}");
    assert_eq!(settings(&mut session)["pre_roll"], json!(2400), "the session keeps the pre-roll it had");
    let refused = session
        .execute("sound.preroll.set", &json!({ "length": "long" }))
        .expect_err("a length that is not a number is refused");
    assert!(!refused.to_string().is_empty(), "a length that is not a number is refused");
    assert_eq!(settings(&mut session)["pre_roll"], json!(2400), "the session keeps the pre-roll it had");
}
