//! The **clip's own facts**: its colour, a range captured as a clip and a
//! regroup that moves clips between groups.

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

/// A track called `drums`, and its id.
fn a_track(session: &mut Session) -> u64 {
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    session.document().node_by_name("drums").expect("the track is there").id
}

/// A clip on a track, and its id.
fn a_clip(session: &mut Session, track: u64, start: i64, length: i64) -> u64 {
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": start, "length": length }))
        .expect("the clip is added")
        .data["id"]
        .as_u64()
        .expect("the clip has an id")
}

/// A clip's `start`, `length` and `offset`.
fn place_of(session: &Session, clip: u64) -> (i64, i64, i64) {
    let node = session.document().node(clip).expect("the clip is there");
    let get = |key: &str| node.data.get(key).and_then(|value| value.as_i64()).unwrap_or(0);
    (get("start"), get("length"), get("offset"))
}

/// A clip's **colour**, read from its appearance as four channels.
fn colour_of(session: &Session, clip: u64) -> Option<[f32; 4]> {
    let document = session.document();
    let node = document.node(clip)?;
    document.appearance_of(node).map(|appearance| appearance.fill.colour().0)
}

/// The name of the group a clip is in, if it is in one.
fn group_of(session: &mut Session, clip: u64) -> Option<String> {
    let outcome =
        session.execute("sound.clip.group.read", &json!({ "clip": clip })).expect("the group is read");
    outcome.data.get("name").and_then(|name| name.as_str()).map(|name| name.to_string())
}

/// A clip's **colour is what was set**, and a text that is not a colour is
/// refused.
#[test]
fn a_clips_colour_is_what_was_set() {
    let mut session = session();
    let track = a_track(&mut session);
    let clip = a_clip(&mut session, track, 0, 1_000);
    session
        .execute("sound.clip.color", &json!({ "clip": clip, "color": "#ff8800" }))
        .expect("the colour is set");
    let colour = colour_of(&session, clip).expect("the clip has a colour");
    assert!((colour[0] - 1.0).abs() < 0.001, "the red channel is full: {}", colour[0]);
    assert!(
        (colour[1] - 0.533_333_3).abs() < 0.001,
        "the green channel is the colour asked for: {}",
        colour[1]
    );
    assert!(colour[2].abs() < 0.001, "the blue channel is empty: {}", colour[2]);
    let refused = session
        .execute("sound.clip.color", &json!({ "clip": clip, "color": "orange" }))
        .expect_err("orange is not a colour");
    assert!(refused.to_string().contains("not a colour"), "the refusal says what a colour is: {refused}");
    let missing = session
        .execute("sound.clip.color", &json!({ "clip": 1_000_000_u64, "color": "#ff8800" }))
        .expect_err("a missing clip is refused");
    assert!(missing.to_string().contains("no node"), "the refusal names the missing clip: {missing}");
}

/// A **capture** makes a clip of the range's material and leaves the range
/// as it was.
#[test]
fn a_capture_makes_a_clip_of_the_range_and_leaves_it_as_it_was() {
    let mut session = session();
    let track = a_track(&mut session);
    let original = a_clip(&mut session, track, 0, 48_000);
    let outcome = session
        .execute("sound.clip.capture", &json!({ "track": track, "start": 12_000, "end": 36_000 }))
        .expect("the range is captured");
    let made = outcome.data["clips"].as_array().expect("the clips are there");
    assert_eq!(made.len(), 1, "one clip is captured");
    let captured = made[0].as_u64().expect("the clip has an id");
    assert_eq!(
        place_of(&session, captured),
        (12_000, 24_000, 12_000),
        "the capture holds the range's material"
    );
    assert_eq!(place_of(&session, original), (0, 48_000, 0), "the range it came from is as it was");
    let empty = session
        .execute("sound.clip.capture", &json!({ "track": track, "start": 100_000, "end": 110_000 }))
        .expect_err("a range with no material is refused");
    assert!(empty.to_string().contains("no material"), "the refusal says why: {empty}");
}

/// A **regroup** moves the clips from one group into another and empties
/// the first.
#[test]
fn a_regroup_moves_the_clips_and_empties_the_first_group() {
    let mut session = session();
    let track = a_track(&mut session);
    let a = a_clip(&mut session, track, 0, 1_000);
    let b = a_clip(&mut session, track, 1_000, 1_000);
    let c = a_clip(&mut session, track, 2_000, 1_000);
    let d = a_clip(&mut session, track, 3_000, 1_000);
    session
        .execute("sound.clip.group", &json!({ "name": "One", "clips": [a, b] }))
        .expect("the first group is made");
    session
        .execute("sound.clip.group", &json!({ "name": "Two", "clips": [c, d] }))
        .expect("the second group is made");
    assert_eq!(group_of(&mut session, a).as_deref(), Some("One"), "the first clip starts in the first group");
    session
        .execute("sound.clip.regroup", &json!({ "clips": [a, b, c], "name": "Two" }))
        .expect("the clips are regrouped");
    assert_eq!(group_of(&mut session, a).as_deref(), Some("Two"), "the clip moved into the second group");
    assert_eq!(group_of(&mut session, b).as_deref(), Some("Two"), "and so did the other");
    assert_eq!(group_of(&mut session, c).as_deref(), Some("Two"), "and the one that was already there");
    let emptied =
        session.document().walk().filter(|node| node.kind == "sound.group").any(|node| node.name == "One");
    assert!(!emptied, "the first group is emptied and gone");
    // Without a name, the group most of the clips are in is the one chosen.
    let e = a_clip(&mut session, track, 4_000, 1_000);
    session
        .execute("sound.clip.group", &json!({ "name": "Three", "clips": [e, c] }))
        .expect("a third group is made");
    session
        .execute("sound.clip.regroup", &json!({ "clips": [a, b, e] }))
        .expect("the clips are regrouped without a name");
    assert_eq!(group_of(&mut session, a).as_deref(), Some("Two"), "the group most of them were in is chosen");
}
