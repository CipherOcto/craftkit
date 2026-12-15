//! The **split** of an element at a point in time.
//!
//! A split divides one element into two that meet at the split point: the
//! left half keeps the id of the original and the right half is an element
//! of its own, and neither half plays more media than the original did.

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

/// A project with a scene, a track and one element on it: the element
/// starts at 48 and plays 100 ticks of media.
fn a_project() -> (Session, u64, u64) {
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
    let track = session
        .execute("art.track.video.add", &json!({ "scene": scene, "name": "V1" }))
        .expect("the track is added")
        .data["id"]
        .as_u64()
        .expect("the track has an id");
    let element = session
        .execute(
            "art.element.video.add",
            &json!({ "track": track, "name": "the shot", "start": 48, "duration": 100, "media": "m_1" }),
        )
        .expect("the element is added")
        .data["id"]
        .as_u64()
        .expect("the element has an id");
    (session, track, element)
}

/// Splitting an element at a point makes **two halves that meet** at that
/// point.
#[test]
fn an_element_is_split_into_two_that_meet() {
    let (mut session, track, element) = a_project();
    let outcome = session
        .execute("art.element.split", &json!({ "element": element, "at": 88 }))
        .expect("the element is split");
    let right = outcome.data["right"].as_u64().expect("the right half has an id");
    assert_eq!(outcome.data["left_duration"], json!(40), "the left half is 40 ticks long");
    assert_eq!(outcome.data["right_duration"], json!(60), "and the right half is 60");
    let left = session.document().node(element).expect("the left half is the original");
    assert_eq!(left.name, "the shot (left)", "the left half says which half it is");
    assert_eq!(left.data["trim_start"], json!(0), "the left half plays from the start of the media");
    assert_eq!(left.data["trim_end"], json!(40), "and ends at the split");
    let right = session.document().node(right).expect("the right half is there");
    assert_eq!(right.name, "the shot (right)", "and the right half says which half it is");
    assert_eq!(right.data["start"], json!(88), "the right half starts at the split");
    assert_eq!(right.data["trim_start"], json!(40), "and plays where the left half stopped");
    assert_eq!(right.data["trim_end"], json!(100), "to the end of the media");
    assert_eq!(right.kind, "art.element.video", "the right half is the same kind of element");
    assert_eq!(right.data["media"], json!("m_1"), "and plays the same media");
    let track = session.document().node(track).expect("the track is there");
    let children: Vec<u64> = track.children.iter().map(|child| child.id).collect();
    assert_eq!(children, vec![element, right.id], "both halves are on the track");
}

/// The **length of the timeline** does not change: the two halves cover
/// the span the element covered.
#[test]
fn a_split_does_not_change_the_length_of_the_track() {
    let (mut session, _, element) = a_project();
    let before = session.evaluate();
    let before_end =
        before.items.iter().find(|item| item.kind == "art.timeline").map(|item| item.value["end"].clone());
    session
        .execute("art.element.split", &json!({ "element": element, "at": 88 }))
        .expect("the element is split");
    let after = session.evaluate();
    let after_end =
        after.items.iter().find(|item| item.kind == "art.timeline").map(|item| item.value["end"].clone());
    assert_eq!(after_end, before_end, "the track is as long as it was");
}

/// A split point **outside the element** is refused.
#[test]
fn a_split_outside_the_element_is_refused() {
    let (mut session, _, element) = a_project();
    let error = session
        .execute("art.element.split", &json!({ "element": element, "at": 10 }))
        .expect_err("the element has not started at 10");
    assert!(error.to_string().contains("inside it"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.element.split", &json!({ "element": element, "at": 200 }))
        .expect_err("the element has ended by 200");
    assert!(error.to_string().contains("inside it"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.element.split", &json!({ "element": element, "at": 48 }))
        .expect_err("the start of the element is not inside it");
    assert!(error.to_string().contains("inside it"), "a split at the start is refused too: {error}");
}

/// A split of something that is **not an element** is refused.
#[test]
fn a_split_of_something_that_is_not_an_element_is_refused() {
    let (mut session, track, _) = a_project();
    let error = session
        .execute("art.element.split", &json!({ "element": track, "at": 60 }))
        .expect_err("a track is not an element");
    assert!(error.to_string().contains("not an element"), "the refusal says what is wrong: {error}");
}

/// A split of an element that is **not there** is refused.
#[test]
fn a_split_of_something_that_is_not_there_is_refused() {
    let (mut session, _, _) = a_project();
    let error = session
        .execute("art.element.split", &json!({ "element": 999, "at": 60 }))
        .expect_err("there is no element 999");
    assert!(error.to_string().contains("there is no element"), "the refusal says what is wrong: {error}");
}

/// A split of an element that plays at a **rate** splits the media by the
/// rate as well: half of the timeline is half of the media at a rate of
/// two.
#[test]
fn a_split_of_a_retimed_element_scales_by_the_rate() {
    let (mut session, _, element) = a_project();
    session
        .execute("art.element.retime", &json!({ "element": element, "rate": 2.0 }))
        .expect("the element is retimed");
    // The element is from 48 to 98 on the timeline: 50 ticks, 100 of media.
    let outcome = session
        .execute("art.element.split", &json!({ "element": element, "at": 73 }))
        .expect("the element is split");
    let right = outcome.data["right"].as_u64().expect("the right half has an id");
    let left = session.document().node(element).expect("the left half is the original");
    let right = session.document().node(right).expect("the right half is there");
    assert_eq!(left.data["trim_end"], json!(50), "the left half plays half of the media");
    assert_eq!(right.data["trim_start"], json!(50), "and the right half plays the other half");
    assert_eq!(outcome.data["left_duration"], json!(25), "the left half is 25 ticks long");
    assert_eq!(outcome.data["right_duration"], json!(25), "and the right half is 25");
}
