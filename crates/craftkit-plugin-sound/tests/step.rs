//! The **step input**: writing notes on the session's grid, and refusing
//! a tick where no grid line is.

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

/// The **notes** of a clip, as `(pitch, velocity, start, length)`.
fn notes_of(session: &Session, clip: u64) -> Vec<(u8, u8, i64, i64)> {
    let node = session.document().node(clip).expect("the clip is there");
    node.data["midi"]["notes"]
        .as_array()
        .expect("the notes are there")
        .iter()
        .map(|note| {
            (
                note["pitch"].as_u64().unwrap_or(0) as u8,
                note["velocity"].as_u64().unwrap_or(0) as u8,
                note["start"].as_i64().unwrap_or(0),
                note["length"].as_i64().unwrap_or(0),
            )
        })
        .collect()
}

/// **The notes step input writes are on the grid**: a note starts at a
/// grid line, is one step long, and goes into the track's MIDI clip —
/// which is made when the track has none there.
#[test]
fn the_notes_step_input_writes_are_on_the_grid() {
    let mut session = session();
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    session.execute("sound.grid.set", &json!({ "value": "1/4" })).expect("the grid is set");
    let first = session
        .execute("sound.step.input", &json!({ "track": track, "at": 0, "pitch": 64, "velocity": 90 }))
        .expect("the first note is written");
    let clip = first.data["clip"].as_u64().expect("the clip has an id");
    assert_eq!(first.data["tick"], json!(0));
    assert_eq!(first.data["start"], json!(0));
    assert_eq!(first.data["length"], json!(960), "a quarter-note grid makes a quarter-note step");
    assert_eq!(first.data["pitch"], json!(64));
    assert_eq!(first.data["velocity"], json!(90));
    // A second note at the next grid line goes into the same clip.
    let second = session
        .execute("sound.step.input", &json!({ "track": track, "at": 960 }))
        .expect("the second note is written");
    assert_eq!(second.data["clip"].as_u64(), Some(clip), "the second note joins the clip that ends there");
    assert_eq!(second.data["start"], json!(960));
    assert_eq!(second.data["length"], json!(960));
    assert_eq!(second.data["pitch"], json!(60), "middle C without a pitch");
    assert_eq!(second.data["velocity"], json!(100), "a velocity of a hundred without one");
    assert_eq!(
        notes_of(&session, clip),
        vec![(64, 90, 0, 960), (60, 100, 960, 960)],
        "the notes are one step long and fall on the grid lines"
    );
}

/// **A grid that is not there is refused**, and so is every other part
/// of step input that is not a note: nothing is written.
#[test]
fn a_grid_that_is_not_there_is_refused() {
    let mut session = session();
    session.execute("sound.track.add", &json!({ "name": "piano" })).expect("the track is added");
    let track = session.document().node_by_name("piano").expect("the track is there").id;
    session.execute("sound.grid.set", &json!({ "value": "1/4" })).expect("the grid is set");
    let refused = session
        .execute("sound.step.input", &json!({ "track": track, "at": 100 }))
        .expect_err("a tick between two grid lines is not a grid line");
    assert!(refused.to_string().contains("no grid line"), "the error says why: {refused}");
    let refused = session
        .execute("sound.step.input", &json!({ "track": track, "at": 0, "pitch": 128 }))
        .expect_err("a pitch past a hundred and twenty-seven is not a pitch");
    assert!(refused.to_string().contains("the pitch"), "the error says why: {refused}");
    let refused = session
        .execute("sound.step.input", &json!({ "track": track, "at": 0, "velocity": 0 }))
        .expect_err("a velocity of zero is not a velocity");
    assert!(refused.to_string().contains("the velocity"), "the error says why: {refused}");
    let refused = session
        .execute("sound.step.input", &json!({ "track": 999_999, "at": 0 }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the error says why: {refused}");
    assert!(
        session.document().walk().all(|node| node.kind != "sound.clip"),
        "no clip and no note is written by any refusal"
    );
}
