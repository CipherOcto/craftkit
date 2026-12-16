//! What the **ruler** and the **counter** show: two facts of the session.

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

/// The **ruler** is the scale that was set, and a scale the battery does
/// not know is refused by name.
#[test]
fn the_ruler_is_the_scale_that_was_set() {
    let mut session = session();
    assert_eq!(settings(&mut session)["ruler"], json!("bars"), "the default ruler counts by bars");
    let outcome =
        session.execute("sound.ruler.set", &json!({ "scale": "seconds" })).expect("the ruler scale is set");
    assert_eq!(outcome.data["ruler"], json!("seconds"), "the ruler says what it counts by");
    assert_eq!(settings(&mut session)["ruler"], json!("seconds"), "the session says it too");
    let refused = session
        .execute("sound.ruler.set", &json!({ "scale": "furlongs" }))
        .expect_err("a scale the battery does not know is refused");
    let message = refused.to_string();
    assert!(message.contains("furlongs"), "the refusal names the scale: {message}");
    assert_eq!(settings(&mut session)["ruler"], json!("seconds"), "and the session keeps its ruler");
}

/// The **counter** is the format that was set, and a format the battery
/// does not know is refused by name.
#[test]
fn the_counter_is_the_format_that_was_set() {
    let mut session = session();
    assert_eq!(
        settings(&mut session)["counter"],
        json!("bars_beats"),
        "the default counter is bars and beats"
    );
    let outcome = session
        .execute("sound.counter.set", &json!({ "format": "timecode" }))
        .expect("the counter format is set");
    assert_eq!(outcome.data["format"], json!("timecode"), "the counter says what it writes with");
    assert_eq!(settings(&mut session)["counter"], json!("timecode"), "the session says it too");
    let refused = session
        .execute("sound.counter.set", &json!({ "format": "cubits" }))
        .expect_err("a format the battery does not know is refused");
    let message = refused.to_string();
    assert!(message.contains("cubits"), "the refusal names the format: {message}");
    assert_eq!(settings(&mut session)["counter"], json!("timecode"), "and the session keeps its counter");
}
