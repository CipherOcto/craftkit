//! The **playlist a track plays**: selecting one of its takes, and
//! promoting a take into the one it plays.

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

/// The playlist of a track named `name`, and its id.
fn playlist_named(session: &Session, track: u64, name: &str) -> u64 {
    session
        .document()
        .node(track)
        .expect("the track is there")
        .children
        .iter()
        .find(|child| child.kind == "sound.playlist" && child.name == name)
        .unwrap_or_else(|| panic!("the playlist `{name}` is there"))
        .id
}

/// The clips of a playlist, as `(name, start, length)`, in start order.
fn clips_in(session: &Session, playlist: u64) -> Vec<(String, i64, i64)> {
    let document = session.document();
    let mut clips: Vec<(String, i64, i64)> = document
        .walk()
        .filter(|node| node.kind == "sound.clip" && document.parent_of(node.id) == Some(Some(playlist)))
        .map(|node| {
            let start = node.data.get("start").and_then(|start| start.as_i64()).unwrap_or(0);
            let length = node.data.get("length").and_then(|length| length.as_i64()).unwrap_or(0);
            (node.name.clone(), start, length)
        })
        .collect();
    clips.sort_by_key(|(_, start, _)| *start);
    clips
}

/// The **playlist a track selects** is the one that is played, and a
/// playlist the track does not have is refused.
#[test]
fn the_playlist_a_track_selects_is_the_one_that_is_played() {
    let mut session = session();
    let track = a_track(&mut session);
    session
        .execute("sound.playlist.add", &json!({ "track": track, "name": "B" }))
        .expect("the second take is added");
    let outcome = session
        .execute("sound.track.playlist.select", &json!({ "track": track, "playlist": "B" }))
        .expect("the playlist is selected");
    assert_eq!(outcome.data["playlist"], json!("B"), "the outcome names the playlist selected");
    let active = session
        .document()
        .node(track)
        .and_then(|node| node.data.get("active_playlist").and_then(|name| name.as_str()).map(str::to_string));
    assert_eq!(active.as_deref(), Some("B"), "the track plays the playlist that was selected");
    let refused = session
        .execute("sound.track.playlist.select", &json!({ "track": track, "playlist": "C" }))
        .expect_err("a playlist the track does not have is refused");
    assert!(
        refused.to_string().contains("no playlist called `C`"),
        "the refusal names the playlist: {refused}"
    );
}

/// **Promoting a playlist** copies its range into the track's active
/// playlist and leaves it as it was; a playlist the track does not have
/// and the active playlist itself are refused.
#[test]
fn promoting_a_playlist_makes_it_the_tracks() {
    let mut session = session();
    let track = a_track(&mut session);
    session
        .execute("sound.playlist.add", &json!({ "track": track, "name": "B" }))
        .expect("the second take is added");
    for (start, length, name) in [(0, 1_000, "verse"), (5_000, 500, "tag")] {
        session
            .execute(
                "sound.clip.add",
                &json!({
                    "track": track,
                    "playlist": "B",
                    "start": start,
                    "length": length,
                    "name": name,
                }),
            )
            .expect("the clip is added");
    }
    let active = playlist_named(&session, track, "A");
    let alternate = playlist_named(&session, track, "B");
    assert!(clips_in(&session, active).is_empty(), "the active playlist starts empty");

    let outcome = session
        .execute("sound.track.playlist.promote", &json!({ "track": track, "playlist": "B" }))
        .expect("the playlist is promoted");
    assert_eq!(outcome.data["from"], json!(alternate), "the promotion names the playlist it came from");
    assert_eq!(outcome.data["to"], json!(active), "and the playlist it went into");
    assert_eq!(outcome.data["clips"].as_array().map(Vec::len), Some(2), "both clips were promoted");
    assert_eq!(
        clips_in(&session, active),
        vec![("verse".to_string(), 0, 1_000), ("tag".to_string(), 5_000, 500),],
        "the active playlist holds the promoted clips at their places"
    );
    assert_eq!(
        clips_in(&session, alternate),
        vec![("verse".to_string(), 0, 1_000), ("tag".to_string(), 5_000, 500),],
        "the playlist promoted is left as it was"
    );

    let outcome = session
        .execute(
            "sound.track.playlist.promote",
            &json!({ "track": track, "playlist": "B", "start": 0, "end": 1_000 }),
        )
        .expect("a range of the playlist is promoted");
    assert_eq!(outcome.data["clips"].as_array().map(Vec::len), Some(1), "one clip is in the range");
    assert_eq!(clips_in(&session, active).len(), 3, "the range's material is added");

    let refused = session
        .execute("sound.track.playlist.promote", &json!({ "track": track, "playlist": "A" }))
        .expect_err("the active playlist is refused");
    assert!(refused.to_string().contains("already"), "the refusal says why: {refused}");
    let refused = session
        .execute("sound.track.playlist.promote", &json!({ "track": track, "playlist": "Z" }))
        .expect_err("a playlist the track does not have is refused");
    assert!(refused.to_string().contains("no playlist called `Z`"), "the refusal names it: {refused}");
}
