//! The **folder of tracks**: a group of tracks that the session names, and
//! the name is the fact.
//!
//! A folder is a node of its own kind; the tracks in it point at it and
//! stay on their own rows. A track is in one folder.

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

/// Two tracks, and their ids.
fn two_tracks(session: &mut Session) -> Vec<u64> {
    let mut tracks = Vec::new();
    for name in ["kick", "snare"] {
        session.execute("sound.track.add", &json!({ "name": name })).expect("the track is added");
        let id = session.document().node_by_name(name).expect("the track is there").id;
        tracks.push(id);
    }
    tracks
}

/// The folder named `name`, if it is there.
fn folder_named(session: &Session, name: &str) -> Option<u64> {
    session
        .document()
        .walk()
        .find(|node| node.kind == "sound.folder" && node.name == name)
        .map(|node| node.id)
}

/// The tracks in a folder, in id order.
fn members(session: &Session, folder: u64) -> Vec<u64> {
    let mut members: Vec<u64> = session
        .document()
        .relations_to(folder, Some("sound.foldered"))
        .into_iter()
        .map(|relation| relation.from)
        .collect();
    members.sort_unstable();
    members
}

/// A **folder holds the tracks put into it**, and the name is the fact.
#[test]
fn a_folder_holds_the_tracks_put_into_it() {
    let mut session = session();
    let tracks = two_tracks(&mut session);
    let outcome = session
        .execute("sound.track.folder", &json!({ "name": "drums", "tracks": tracks }))
        .expect("the tracks are put in a folder");
    let folder = outcome.data["folder"].as_u64().expect("the folder has an id");
    assert_eq!(outcome.data["name"], json!("drums"), "the outcome names the folder");
    assert_eq!(outcome.data["tracks"], json!(2), "and counts the tracks put in it");
    let node = session.document().node(folder).expect("the folder is in the document");
    assert_eq!(node.kind, "sound.folder", "the folder is a folder node");
    assert_eq!(node.name, "drums", "and its name is the fact");
    assert_eq!(folder_named(&session, "drums"), Some(folder), "the folder is found by its name");
    assert_eq!(members(&session, folder), vec![tracks[0], tracks[1]], "the folder holds both tracks");

    // The same name is the same folder, and a track is in one folder.
    let outcome = session
        .execute("sound.track.folder", &json!({ "name": "drums", "tracks": [tracks[0]] }))
        .expect("the same folder is used again");
    assert_eq!(outcome.data["folder"], json!(folder), "the folder is not made twice");
    let outcome = session
        .execute("sound.track.folder", &json!({ "name": "low", "tracks": [tracks[0]] }))
        .expect("the track moves to another folder");
    let low = outcome.data["folder"].as_u64().expect("the second folder has an id");
    assert_ne!(low, folder, "a new name is a new folder");
    assert_eq!(members(&session, folder), vec![tracks[1]], "the track left the folder it was in");
    assert_eq!(members(&session, low), vec![tracks[0]], "and is in the one it was put in");
}

/// A **folder with no name** and a **track that is not there** are refused
/// by name, and nothing is written before the check.
#[test]
fn a_track_that_is_not_there_and_a_folder_with_no_name_are_refused() {
    let mut session = session();
    let tracks = two_tracks(&mut session);
    let before = session.document().walk().count();
    let refused = session
        .execute("sound.track.folder", &json!({ "name": "   ", "tracks": tracks }))
        .expect_err("a folder with no name is refused");
    assert!(refused.to_string().contains("needs a name"), "the refusal says why: {refused}");
    let refused = session
        .execute("sound.track.folder", &json!({ "name": "drums", "tracks": [999_999] }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the refusal names the track: {refused}");
    let bus =
        session.execute("sound.bus.add", &json!({ "name": "verb" })).expect("the bus is added").data["id"]
            .as_u64()
            .expect("the bus has an id");
    let refused = session
        .execute("sound.track.folder", &json!({ "name": "drums", "tracks": [bus] }))
        .expect_err("a node that is not a track is refused");
    assert!(refused.to_string().contains("not a track"), "the refusal says what it is: {refused}");
    let refused = session
        .execute("sound.track.folder", &json!({ "name": "drums", "tracks": "kick" }))
        .expect_err("a list that is not a list is refused");
    assert!(refused.to_string().contains("list"), "the refusal says why: {refused}");
    assert!(folder_named(&session, "drums").is_none(), "no folder was made by a refusal");
    assert_eq!(session.document().walk().count(), before + 1, "only the bus was added");
}
