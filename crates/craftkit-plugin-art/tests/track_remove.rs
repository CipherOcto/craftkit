//! The **removal** of a track.
//!
//! A removed track is gone, and its elements are gone with it: they are
//! under the track, and a track that is not there is not a track whose
//! elements are there either.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_art::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the art battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A project with a scene, two video tracks and one element on the first
/// of them.
fn a_project() -> (Session, u64, u64, u64) {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let project = session
        .execute("art.project.add", &json!({ "name": "the film" }))
        .expect("the project is added")
        .data["id"]
        .as_u64()
        .expect("the project has an id");
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let first = session
        .execute("art.track.video.add", &json!({ "scene": scene, "name": "V1" }))
        .expect("the first track is added")
        .data["id"]
        .as_u64()
        .expect("the first track has an id");
    let second = session
        .execute("art.track.video.add", &json!({ "scene": scene, "name": "V2" }))
        .expect("the second track is added")
        .data["id"]
        .as_u64()
        .expect("the second track has an id");
    let element = session
        .execute(
            "art.element.video.add",
            &json!({ "track": first, "name": "the shot", "start": 48, "duration": 100, "media": "m_1" }),
        )
        .expect("the element is added")
        .data["id"]
        .as_u64()
        .expect("the element has an id");
    (session, first, second, element)
}

/// A track is **removed**, and its elements are gone with it.
#[test]
fn a_track_is_removed_with_its_elements() {
    let (mut session, first, second, element) = a_project();
    let outcome =
        session.execute("art.track.remove", &json!({ "track": first })).expect("the track is removed");
    assert_eq!(outcome.data["elements"], json!(1), "the answer says how many elements went with it");
    assert!(session.document().node(first).is_none(), "the track is gone");
    assert!(session.document().node(element).is_none(), "and its element is gone with it");
    let scene = session.document().node(2).expect("the scene is there");
    assert_eq!(scene.children.len(), 1, "the scene keeps the other track");
    assert_eq!(scene.children[0].id, second, "which is the one it did not lose");
}

/// The **other** track is untouched, and so is its length.
#[test]
fn a_removal_leaves_the_other_tracks_as_they_were() {
    let (mut session, first, second, _) = a_project();
    session.execute("art.track.remove", &json!({ "track": first })).expect("the track is removed");
    let second = session.document().node(second).expect("the second track is there");
    assert_eq!(second.name, "V2", "the other track is the same track");
    assert!(second.children.is_empty(), "and it was empty before and after");
    let plan = session.evaluate();
    let timeline: Vec<_> = plan.items.iter().filter(|item| item.kind == "art.timeline").collect();
    assert!(timeline.iter().all(|item| item.value["end"] == json!(0)), "and the scene is empty now");
}

/// Removing a track that is **not there** is refused.
#[test]
fn a_removal_of_a_track_that_is_not_there_is_refused() {
    let (mut session, _, _, _) = a_project();
    let error =
        session.execute("art.track.remove", &json!({ "track": 999 })).expect_err("there is no track 999");
    assert!(error.to_string().contains("there is no track"), "the refusal says what is wrong: {error}");
}

/// Removing something that is **not a track** is refused.
#[test]
fn a_removal_of_something_that_is_not_a_track_is_refused() {
    let (mut session, _, _, element) = a_project();
    let error = session
        .execute("art.track.remove", &json!({ "track": element }))
        .expect_err("an element is not a track");
    assert!(error.to_string().contains("not a track"), "the refusal says what is wrong: {error}");
    assert!(session.document().node(element).is_some(), "and the element is still there");
}
