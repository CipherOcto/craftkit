//! The **track's own facts**: the phase, the input trim, the comment and
//! the colour.
//!
//! The tree's mixer and track menu each keep these on the track; here
//! each is a command of its own.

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

/// A session with a track called `drums`.
fn a_track(session: &mut Session) -> u64 {
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    session.document().node_by_name("drums").expect("the track is there").id
}

/// A track's **phase**, as its payload carries it.
fn phase_of(session: &Session, track: u64) -> bool {
    session
        .document()
        .node(track)
        .and_then(|node| node.data.get("phase_invert").and_then(|phase| phase.as_bool()))
        .expect("the track has a phase")
}

/// A track's **trim**, in decibels.
fn trim_of(session: &Session, track: u64) -> f64 {
    session
        .document()
        .node(track)
        .and_then(|node| node.data.get("trim_db").and_then(|trim| trim.as_f64()))
        .expect("the track has a trim")
}

/// A track's **comment**.
fn comment_of(session: &Session, track: u64) -> Option<String> {
    session
        .document()
        .node(track)
        .and_then(|node| node.data.get("comment").and_then(|comment| comment.as_str()))
        .map(|comment| comment.to_string())
}

/// The **colour** of a track: the fill of the node's appearance.
fn colour_of(session: &Session, track: u64) -> Option<[f32; 4]> {
    let document = session.document();
    let node = document.node(track)?;
    document.appearance_of(node).map(|appearance| appearance.fill.colour().0)
}

/// A track's **phase**, **trim**, **comment** and **colour** are what was
/// set.
#[test]
fn a_tracks_own_facts_are_what_was_set() {
    let mut session = session();
    let track = a_track(&mut session);
    session.execute("sound.track.phase", &json!({ "track": track, "phase": -1 })).expect("the phase is set");
    session.execute("sound.track.trim", &json!({ "track": track, "db": -6.0 })).expect("the trim is set");
    session
        .execute("sound.track.comment", &json!({ "track": track, "comment": "takes one and two" }))
        .expect("the comment is set");
    session
        .execute("sound.track.color", &json!({ "track": track, "color": "#ff8800" }))
        .expect("the colour is set");
    assert!(phase_of(&session, track), "the phase is inverted");
    assert_eq!(trim_of(&session, track), -6.0, "the trim is minus six decibels");
    assert_eq!(
        comment_of(&session, track).as_deref(),
        Some("takes one and two"),
        "the comment is the one asked for"
    );
    let colour = colour_of(&session, track).expect("the track has a colour");
    assert!((colour[0] - 1.0).abs() < 0.001, "the red channel is full: {}", colour[0]);
    assert!(
        (colour[1] - 0.533_333_3).abs() < 0.001,
        "the green channel is the colour asked for: {}",
        colour[1]
    );
    assert!(colour[2].abs() < 0.001, "the blue channel is empty: {}", colour[2]);
    // The phase goes back the other way, and an empty comment takes the
    // comment away.
    session.execute("sound.track.phase", &json!({ "track": track, "phase": 1 })).expect("the phase is set");
    session
        .execute("sound.track.comment", &json!({ "track": track, "comment": "" }))
        .expect("the comment is cleared");
    assert!(!phase_of(&session, track), "the phase is ordinary again");
    assert_eq!(comment_of(&session, track), None, "the track has no comment");
}

/// A phase that is **not a sign** is refused: zero has no sign and two is
/// not a polarity.
#[test]
fn a_phase_that_is_not_a_sign_is_refused() {
    let mut session = session();
    let track = a_track(&mut session);
    let refused = session
        .execute("sound.track.phase", &json!({ "track": track, "phase": 0 }))
        .expect_err("zero is not a sign");
    assert!(refused.to_string().contains("sign"), "the refusal says what a phase is: {refused}");
    assert!(!phase_of(&session, track), "the phase did not move");
    let refused = session
        .execute("sound.track.phase", &json!({ "track": track, "phase": 2 }))
        .expect_err("two is not a sign");
    assert!(refused.to_string().contains("sign"), "the refusal says what a phase is: {refused}");
    assert!(!phase_of(&session, track), "the phase did not move");
    // And the trim and the colour are refused the same way when they are
    // not a trim and not a colour.
    let refused = session
        .execute("sound.track.trim", &json!({ "track": track, "db": 40.0 }))
        .expect_err("forty decibels is past the top of the trim");
    assert!(refused.to_string().contains("decibels"), "the refusal says what a trim is: {refused}");
    assert_eq!(trim_of(&session, track), 0.0, "the trim did not move");
    let refused = session
        .execute("sound.track.color", &json!({ "track": track, "color": "orange" }))
        .expect_err("orange is not a colour");
    assert!(refused.to_string().contains("not a colour"), "the refusal says what a colour is: {refused}");
    assert!(colour_of(&session, track).is_none(), "the track was not given a colour");
}

/// A **track that is not there** is refused, by every one of the four
/// commands.
#[test]
fn a_track_that_is_not_there_is_refused() {
    let mut session = session();
    let missing = 1_000_000_u64;
    for (command, params) in [
        ("sound.track.phase", json!({ "track": missing, "phase": -1 })),
        ("sound.track.trim", json!({ "track": missing, "db": -6.0 })),
        ("sound.track.comment", json!({ "track": missing, "comment": "ghost" })),
        ("sound.track.color", json!({ "track": missing, "color": "#ff8800" })),
    ] {
        let refused = session.execute(command, &params).expect_err("a missing track is refused");
        assert!(refused.to_string().contains("no track"), "{command} names the missing track: {refused}");
    }
}
