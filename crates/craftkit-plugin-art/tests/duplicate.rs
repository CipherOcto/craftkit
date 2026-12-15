//! The **duplicate** of an element.
//!
//! A copy of an element is an element of its own: it has its own id, it
//! has its own place on the timeline, and changing it does not change the
//! element it was made from.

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

/// A project with a scene, two video tracks and one element on the
/// first of them.
fn a_project() -> Session {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    session.execute("art.project.add", &json!({ "name": "the film" })).expect("the project is added");
    session
        .execute("art.scene.add", &json!({ "project": 1, "name": "act one", "main": true }))
        .expect("the scene is added");
    session.execute("art.track.video.add", &json!({ "scene": 2, "name": "V1" })).expect("the track is added");
    session.execute("art.track.video.add", &json!({ "scene": 2, "name": "V2" })).expect("the track is added");
    session
        .execute(
            "art.element.video.add",
            &json!({ "track": 3, "name": "the shot", "start": 48, "duration": 100, "media": "m_1" }),
        )
        .expect("the element is added");
    session
}

/// An element is **duplicated**: the copy is on the track, and it is
/// named after the element it was made from.
#[test]
fn an_element_is_duplicated() {
    let mut session = a_project();
    let outcome = session
        .execute("art.element.duplicate", &json!({ "element": 5 }))
        .expect("the element is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let element = session.document().node(copy).expect("the copy is there");
    assert_eq!(element.name, "the shot (copy)", "the copy says it is a copy");
    assert_eq!(element.kind, "art.element.video", "and it is the same kind of element");
    assert_eq!(element.data["start"], json!(48), "and it starts where the original starts");
    assert_eq!(element.data["media"], json!("m_1"), "and it plays the same media");
    let track = session.document().node(3).expect("the track is there");
    let children: Vec<u64> = track.children.iter().map(|child| child.id).collect();
    assert_eq!(children, vec![5, copy], "and the copy is on the track of the original");
}

/// The copy carries the **payload** of the original whole: the media it
/// plays, its trim, its rate — and the animations of an element, which
/// are in the payload too.
#[test]
fn the_copy_carries_the_payload_of_the_original() {
    let mut session = a_project();
    let outcome = session
        .execute("art.element.duplicate", &json!({ "element": 5 }))
        .expect("the element is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let original = session.document().node(5).expect("the original is there");
    let copy = session.document().node(copy).expect("the copy is there");
    let mut original_data = original.data.clone();
    let copy_data = copy.data.clone();
    // The start is the one thing the copy may be given, so it is the one
    // thing that is not the same.
    original_data["start"] = copy_data["start"].clone();
    assert_eq!(copy_data, original_data, "the copy carries the payload of the original whole");
    assert_eq!(copy.data["trim_start"], json!(0), "and the trim of the original");
    assert_eq!(copy.data["trim_end"], json!(100), "and the end of its trim");
    assert_eq!(copy.data["rate"], json!(1.0), "and the rate it plays at");
}

/// The copy has its **own identity**: its own id, and editing it does
/// not edit the element it was made from.
#[test]
fn the_copy_of_an_element_is_an_element_of_its_own() {
    let mut session = a_project();
    let outcome = session
        .execute("art.element.duplicate", &json!({ "element": 5 }))
        .expect("the element is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    assert_ne!(copy, 5, "the copy is not the element it was made from");
    session.execute("art.element.move", &json!({ "element": copy, "to": 900 })).expect("the copy is moved");
    let original = session.document().node(5).expect("the original is there");
    assert_eq!(original.data["start"], json!(48), "the original did not move");
    let copy = session.document().node(copy).expect("the copy is there");
    assert_eq!(copy.data["start"], json!(900), "the copy moved");
}

/// A copy may be put **somewhere else**: on another track, and at another
/// place on the timeline.
#[test]
fn a_copy_may_be_put_somewhere_else() {
    let mut session = a_project();
    let outcome = session
        .execute("art.element.duplicate", &json!({ "element": 5, "track": 4, "start": 300 }))
        .expect("the element is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let element = session.document().node(copy).expect("the copy is there");
    assert_eq!(element.data["start"], json!(300), "the copy starts where it was told to");
    let track = session.document().node(4).expect("the second track is there");
    let children: Vec<u64> = track.children.iter().map(|child| child.id).collect();
    assert_eq!(children, vec![copy], "and the copy is on the track it was told to");
}

/// A duplicate of something that is **not there** is refused.
#[test]
fn a_duplicate_of_something_that_is_not_there_is_refused() {
    let mut session = a_project();
    let error = session
        .execute("art.element.duplicate", &json!({ "element": 999 }))
        .expect_err("there is no element 999");
    assert!(error.to_string().contains("there is no element"), "the refusal says what is wrong: {error}");
}

/// A duplicate of something that is **not an element** is refused.
#[test]
fn a_duplicate_of_something_that_is_not_an_element_is_refused() {
    let mut session = a_project();
    let error = session
        .execute("art.element.duplicate", &json!({ "element": 3 }))
        .expect_err("a track is not an element");
    assert!(error.to_string().contains("not an element"), "the refusal says what is wrong: {error}");
}

/// A copy on a track that is **not there** is refused.
#[test]
fn a_copy_on_a_track_that_is_not_there_is_refused() {
    let mut session = a_project();
    let error = session
        .execute("art.element.duplicate", &json!({ "element": 5, "track": 999 }))
        .expect_err("there is no track 999");
    assert!(error.to_string().contains("there is no track"), "the refusal says what is wrong: {error}");
}
