//! The **timeline clipboard**: copy elements and paste them somewhere else.
//!
//! A copy of an element is a snapshot of it, and a paste puts the snapshot
//! back as an element of its own, at the point on the timeline that is
//! asked for.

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

/// A project with a scene, two video tracks, and two elements on the
/// first track: one at 48 and one at 200.
fn a_project() -> (Session, u64, u64, u64, u64) {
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
    let one = session
        .execute(
            "art.element.video.add",
            &json!({ "track": first, "name": "the shot", "start": 48, "duration": 100, "media": "m_1" }),
        )
        .expect("the first element is added")
        .data["id"]
        .as_u64()
        .expect("the first element has an id");
    let two = session
        .execute(
            "art.element.video.add",
            &json!({ "track": first, "name": "the cut", "start": 200, "duration": 50, "media": "m_2" }),
        )
        .expect("the second element is added")
        .data["id"]
        .as_u64()
        .expect("the second element has an id");
    (session, first, second, one, two)
}

/// A copied element **pastes** as an element of its own, with the payload
/// it had — its media, its effects, its animations.
#[test]
fn a_copied_element_pastes_with_its_animations() {
    let (mut session, _, second, one, _) = a_project();
    session
        .execute("art.effect.add", &json!({ "element": one, "effect_type": "blur" }))
        .expect("the effect is added");
    session.execute("art.clipboard.copy", &json!({ "elements": [one] })).expect("the element is copied");
    let outcome = session
        .execute("art.clipboard.paste", &json!({ "track": second, "at": 400 }))
        .expect("the element is pasted");
    let pasted = outcome.data["pasted"][0].as_u64().expect("the pasted element has an id");
    assert_ne!(pasted, one, "the pasted element is an element of its own");
    let original = session.document().node(one).expect("the original is there");
    let paste = session.document().node(pasted).expect("the paste is there");
    assert_eq!(paste.name, "the shot", "the paste keeps the name it was copied with");
    assert_eq!(paste.kind, "art.element.video", "and the kind");
    assert_eq!(paste.data["media"], json!("m_1"), "and the media");
    assert_eq!(
        paste.data["effects"][0]["type"], original.data["effects"][0]["type"],
        "and the effect stack it had"
    );
    assert_eq!(paste.data["effects"][0]["params"]["intensity"], json!(15.0), "with its parameters");
}

/// A paste goes to the **track** it is told to, and a paste with no track
/// goes back to the track the element was copied from.
#[test]
fn a_paste_goes_to_the_track_it_is_told_to() {
    let (mut session, first, second, one, _) = a_project();
    session.execute("art.clipboard.copy", &json!({ "elements": [one] })).expect("the element is copied");
    let outcome = session
        .execute("art.clipboard.paste", &json!({ "track": second, "at": 400 }))
        .expect("the element is pasted");
    let pasted = outcome.data["pasted"][0].as_u64().expect("the pasted element has an id");
    let on_second =
        session.document().node(second).map(|track| track.children.iter().any(|child| child.id == pasted));
    assert_eq!(on_second, Some(true), "the paste is on the track it was told to");
    let on_first =
        session.document().node(first).map(|track| track.children.iter().any(|child| child.id == pasted));
    assert_eq!(on_first, Some(false), "and not on the track the copy came from");
    let outcome =
        session.execute("art.clipboard.paste", &json!({ "at": 500 })).expect("the element is pasted again");
    let pasted = outcome.data["pasted"][0].as_u64().expect("the pasted element has an id");
    let on_first =
        session.document().node(first).map(|track| track.children.iter().any(|child| child.id == pasted));
    assert_eq!(on_first, Some(true), "with no track, the paste goes back on the track it was copied from");
}

/// A paste **starts where it is told to**, and the copied elements keep
/// their distance from each other.
#[test]
fn a_paste_pastes_at_the_point_asked_for() {
    let (mut session, _, second, one, two) = a_project();
    session
        .execute("art.clipboard.copy", &json!({ "elements": [one, two] }))
        .expect("the elements are copied");
    let outcome = session
        .execute("art.clipboard.paste", &json!({ "track": second, "at": 1000 }))
        .expect("the elements are pasted");
    assert_eq!(outcome.data["count"], json!(2), "both elements are pasted");
    let pasted: Vec<u64> = outcome.data["pasted"]
        .as_array()
        .expect("the answer holds the ids")
        .iter()
        .filter_map(|id| id.as_u64())
        .collect();
    let first = session.document().node(pasted[0]).expect("the first paste is there");
    let second_paste = session.document().node(pasted[1]).expect("the second paste is there");
    assert_eq!(first.data["start"], json!(1000), "the earliest copied element starts at the point asked for");
    assert_eq!(
        second_paste.data["start"],
        json!(1152),
        "and the other keeps its distance from it: 1000 + 200 - 48"
    );
}

/// A **copy of nothing** is refused.
#[test]
fn a_copy_of_nothing_is_refused() {
    let (mut session, _, _, _, _) = a_project();
    let error = session
        .execute("art.clipboard.copy", &json!({ "elements": [] }))
        .expect_err("there is nothing to copy");
    assert!(error.to_string().contains("nothing"), "the refusal says what is wrong: {error}");
}

/// A **paste** of an empty clipboard is refused.
#[test]
fn a_paste_of_an_empty_clipboard_is_refused() {
    let (mut session, _, second, _, _) = a_project();
    let error = session
        .execute("art.clipboard.paste", &json!({ "track": second, "at": 0 }))
        .expect_err("the clipboard is empty");
    assert!(error.to_string().contains("clipboard is empty"), "the refusal says what is wrong: {error}");
}

/// A copy of something that is **not an element** is refused.
#[test]
fn a_copy_of_something_that_is_not_an_element_is_refused() {
    let (mut session, first, _, _, _) = a_project();
    let error = session
        .execute("art.clipboard.copy", &json!({ "elements": [first] }))
        .expect_err("a track is not an element");
    assert!(error.to_string().contains("not an element"), "the refusal says what is wrong: {error}");
}

/// A paste onto a track that is **not there** is refused.
#[test]
fn a_paste_onto_a_track_that_is_not_there_is_refused() {
    let (mut session, _, _, one, _) = a_project();
    session.execute("art.clipboard.copy", &json!({ "elements": [one] })).expect("the element is copied");
    let error = session
        .execute("art.clipboard.paste", &json!({ "track": 999, "at": 0 }))
        .expect_err("there is no track 999");
    assert!(error.to_string().contains("there is no track"), "the refusal says what is wrong: {error}");
}

/// The clipboard is in the **document's own data**, the way the view is.
#[test]
fn the_clipboard_is_in_the_documents_own_data() {
    let (mut session, _, _, one, _) = a_project();
    assert!(session.document().data.get("art.clipboard").is_none(), "there is no clipboard before a copy");
    session.execute("art.clipboard.copy", &json!({ "elements": [one] })).expect("the element is copied");
    let clipboard = session.document().data["art.clipboard"]["elements"].as_array().cloned();
    assert_eq!(clipboard.map(|elements| elements.len()), Some(1), "and one element after it");
}
