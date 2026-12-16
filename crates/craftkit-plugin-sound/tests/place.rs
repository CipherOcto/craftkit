//! **Placing** a source: a source, a track and a place, made a clip.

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

/// A **mono** sound of a second, and its path.
fn a_sound(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-place-{name}")).expect("the directory is made");
    let path = path.to_string_lossy().to_string();
    let file = format!("{path}/{name}.wav");
    let samples: Vec<f32> = (0..48_000_u32).map(|frame| frame as f32 / 48_000.0).collect();
    std::fs::write(&file, craftkit_wav::write(1, 48_000, &samples)).expect("the file is on the disk");
    file
}

/// The **parent** of a node, if it has one.
fn parent_of(session: &Session, id: u64) -> Option<u64> {
    session
        .document()
        .walk()
        .find(|node| node.children.iter().any(|child| child.id == id))
        .map(|node| node.id)
}

/// A **placed source sits at the place asked for, on the track asked
/// for**.
#[test]
fn a_placed_source_sits_at_the_place_asked_for() {
    let mut session = session();
    let path = a_sound("placed");
    let source =
        session.execute("sound.source.import", &json!({ "path": path })).expect("the file is imported").data
            ["id"]
            .as_u64()
            .expect("the source has an id");
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    let outcome = session
        .execute("sound.clip.place", &json!({ "source": source, "track": track, "at": 12_000 }))
        .expect("the source is placed");
    let placed = outcome.data["id"].as_u64().expect("the placed clip has an id");
    let node = session.document().node(placed).expect("the clip is in the document");
    assert_eq!(node.kind, "sound.clip", "the place made a clip");
    assert_eq!(node.data.get("start").and_then(|start| start.as_i64()), Some(12_000), "it sits where asked");
    assert_eq!(
        node.data.get("length").and_then(|length| length.as_i64()),
        Some(48_000),
        "it takes the source's length"
    );
    assert_eq!(
        node.data.get("source").and_then(|source| source.as_u64()),
        Some(source),
        "and it plays the source"
    );
    let playlist = parent_of(&session, placed).expect("the clip has a playlist");
    assert_eq!(parent_of(&session, playlist), Some(track), "the playlist is the track's");
}

/// A **place that is not a place** is refused, and so is a source that
/// is not there.
#[test]
fn a_place_that_is_not_a_place_is_refused() {
    let mut session = session();
    let path = a_sound("refused");
    let source =
        session.execute("sound.source.import", &json!({ "path": path })).expect("the file is imported").data
            ["id"]
            .as_u64()
            .expect("the source has an id");
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    let before = session.document().walk().filter(|node| node.kind == "sound.clip").count();
    let negative = session
        .execute("sound.clip.place", &json!({ "source": source, "track": track, "at": -1 }))
        .expect_err("a place before the timeline is refused");
    assert!(negative.to_string().contains("before the beginning"), "the refusal says why: {negative}");
    let huge = session
        .execute("sound.clip.place", &json!({ "source": source, "track": track, "at": 1.0e300 }))
        .expect_err("a place past the end of time is refused");
    assert!(huge.to_string().contains("past the end of time"), "the refusal says why: {huge}");
    let missing = session
        .execute("sound.clip.place", &json!({ "source": 1_000_000_u64, "track": track, "at": 0 }))
        .expect_err("a missing source is refused");
    assert!(missing.to_string().contains("no source"), "the refusal names the source: {missing}");
    let after = session.document().walk().filter(|node| node.kind == "sound.clip").count();
    assert_eq!(after, before, "a refused place made no clip");
}
