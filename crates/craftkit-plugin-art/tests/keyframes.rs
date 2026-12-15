//! **Keyframes** on an element's animatable parameters.
//!
//! A parameter's channel is a list of keyframes, each a time inside the
//! element and a value, kept in order of time. The channel lives in the
//! element's payload under `animations`.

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

/// A project with one scene, one video track and one video element a
/// thousand ticks long.
fn a_project_with_an_element() -> (Session, u64, u64) {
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
            &json!({ "track": track, "name": "clip", "start": 0, "duration": 1000 }),
        )
        .expect("the element is added")
        .data["id"]
        .as_u64()
        .expect("the element has an id");
    (session, project, element)
}

/// A keyframe is **put on the parameter**, with the value asked for.
#[test]
fn a_keyframe_is_put_on_the_parameter() {
    let (mut session, _, element) = a_project_with_an_element();
    let outcome = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 0, "value": 0.5 }),
        )
        .expect("the keyframe is put");
    assert_eq!(outcome.data["keyframe"]["id"], json!(1), "the first keyframe is numbered one");
    assert_eq!(outcome.data["keyframe"]["time"], json!(0), "at the time it was given");
    assert_eq!(outcome.data["keyframe"]["value"], json!(0.5), "with the value it was given");
    assert_eq!(outcome.data["keyframe"]["interpolation"], json!("linear"), "linear by default");
    let node = session.document().node(element).expect("the element is there");
    assert_eq!(
        node.data["animations"]["opacity"]["keys"].as_array().map(Vec::len),
        Some(1),
        "and the element holds the channel"
    );
}

/// A keyframe at a time **that already has one replaces it**.
#[test]
fn a_keyframe_at_a_time_that_has_one_replaces_it() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 100, "value": 0.2 }),
        )
        .expect("the keyframe is put");
    let outcome = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 100, "value": 0.8 }),
        )
        .expect("the keyframe is put again");
    assert_eq!(outcome.data["keyframe"]["id"], json!(1), "the same keyframe took the new value");
    assert_eq!(outcome.data["keyframe"]["value"], json!(0.8), "with the new value");
    assert_eq!(outcome.data["keys"].as_array().map(Vec::len), Some(1), "and there is still one key");
}

/// The keys are **kept in order of time**, whichever way they came in.
#[test]
fn keys_are_kept_in_order_of_time() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 500, "value": 1.0 }),
        )
        .expect("the later keyframe is put");
    let outcome = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 100, "value": 0.0 }),
        )
        .expect("the earlier keyframe is put");
    let times: Vec<u64> = outcome.data["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|key| key["time"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(times, vec![100, 500], "the earlier key comes first");
}

/// A time **past the end of the element** is refused, and so is a
/// negative one.
#[test]
fn a_time_outside_the_element_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 1001, "value": 0.5 }),
        )
        .expect_err("the element is a thousand ticks long");
    assert!(error.to_string().contains("inside the element"), "the refusal says what is wrong: {error}");
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": -1, "value": 0.5 }),
        )
        .expect_err("a negative time is before the start");
    assert!(error.to_string().contains("whole number"), "the refusal says what is wrong: {error}");
}

/// A parameter the crate **does not know** is refused by name.
#[test]
fn a_parameter_that_is_unknown_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "gravity", "time": 0, "value": 1.0 }),
        )
        .expect_err("there is no animatable parameter gravity");
    assert!(error.to_string().contains("gravity"), "the refusal names the parameter: {error}");
}

/// A **numeric** parameter takes a number, and a **colour** parameter
/// takes a colour written `#rrggbb`.
#[test]
fn a_value_of_the_wrong_kind_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 0, "value": "half" }),
        )
        .expect_err("a word is not a number");
    assert!(error.to_string().contains("takes a number"), "the refusal says what was wanted: {error}");
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "color", "time": 0, "value": 5 }),
        )
        .expect_err("a number is not a colour");
    assert!(error.to_string().contains("takes a colour"), "the refusal says what was wanted: {error}");
    let outcome = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "color", "time": 0, "value": "#FF00AA" }),
        )
        .expect("the colour is put");
    assert_eq!(outcome.data["keyframe"]["value"], json!("#ff00aa"), "the colour is kept in lower case");
}

/// An **interpolation** the crate does not know is refused; `hold` is
/// kept.
#[test]
fn an_interpolation_that_is_unknown_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({
                "element": element, "path": "opacity", "time": 0, "value": 1.0, "interpolation": "bounce"
            }),
        )
        .expect_err("there is no interpolation bounce");
    let message = error.to_string();
    assert!(message.contains("bounce"), "the refusal names the interpolation: {message}");
    assert!(message.contains("linear"), "and says what interpolation is: {message}");
    let outcome = session
        .execute(
            "art.keyframe.upsert",
            &json!({
                "element": element, "path": "opacity", "time": 0, "value": 1.0, "interpolation": "hold"
            }),
        )
        .expect("the keyframe is put");
    assert_eq!(outcome.data["keyframe"]["interpolation"], json!("hold"), "hold is kept");
}

/// A keyframe is **moved** to another time, and keeps the order.
#[test]
fn a_keyframe_is_moved() {
    let (mut session, _, element) = a_project_with_an_element();
    for time in [100, 300] {
        session
            .execute(
                "art.keyframe.upsert",
                &json!({ "element": element, "path": "opacity", "time": time, "value": 0.5 }),
            )
            .expect("the keyframe is put");
    }
    let outcome = session
        .execute(
            "art.keyframe.retime",
            &json!({ "element": element, "path": "opacity", "keyframe": 1, "time": 400 }),
        )
        .expect("the keyframe is moved");
    assert_eq!(outcome.data["keyframe"]["time"], json!(400), "the keyframe is at its new time");
    let times: Vec<u64> = outcome.data["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|key| key["time"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(times, vec![300, 400], "and the keys are still in order of time");
}

/// A keyframe is **not moved onto another keyframe's time**.
#[test]
fn a_keyframe_is_not_moved_onto_another() {
    let (mut session, _, element) = a_project_with_an_element();
    for time in [100, 300] {
        session
            .execute(
                "art.keyframe.upsert",
                &json!({ "element": element, "path": "opacity", "time": time, "value": 0.5 }),
            )
            .expect("the keyframe is put");
    }
    let error = session
        .execute(
            "art.keyframe.retime",
            &json!({ "element": element, "path": "opacity", "keyframe": 1, "time": 300 }),
        )
        .expect_err("a keyframe is already at 300");
    assert!(error.to_string().contains("already has a keyframe"), "the refusal says what is wrong: {error}");
}

/// A keyframe **that is not there** is refused by name.
#[test]
fn a_keyframe_that_is_not_there_is_refused() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 0, "value": 1.0 }),
        )
        .expect("the keyframe is put");
    let error = session
        .execute(
            "art.keyframe.retime",
            &json!({ "element": element, "path": "opacity", "keyframe": 9, "time": 10 }),
        )
        .expect_err("there is no keyframe 9");
    assert!(error.to_string().contains("numbered 9"), "the refusal names the keyframe: {error}");
    let error = session
        .execute("art.keyframe.remove", &json!({ "element": element, "path": "opacity", "keyframe": 9 }))
        .expect_err("there is no keyframe 9");
    assert!(error.to_string().contains("numbered 9"), "the refusal names the keyframe: {error}");
}

/// **Removing** the last keyframe of a channel takes the channel away.
#[test]
fn removing_the_last_keyframe_takes_the_channel_away() {
    let (mut session, _, element) = a_project_with_an_element();
    session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 100, "value": 0.5 }),
        )
        .expect("the first keyframe is put");
    session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": element, "path": "opacity", "time": 200, "value": 1.0 }),
        )
        .expect("the second keyframe is put");
    let outcome = session
        .execute("art.keyframe.remove", &json!({ "element": element, "path": "opacity", "keyframe": 1 }))
        .expect("the first keyframe is removed");
    assert_eq!(outcome.data["keys"].as_array().map(Vec::len), Some(1), "one key is left");
    let outcome = session
        .execute("art.keyframe.remove", &json!({ "element": element, "path": "opacity", "keyframe": 2 }))
        .expect("the last keyframe is removed");
    assert_eq!(outcome.data["keys"], json!([]), "and no key is left");
    let node = session.document().node(element).expect("the element is there");
    assert!(node.data["animations"].get("opacity").is_none(), "and the channel is gone from the element");
}

/// A keyframe on something that is **not an element** is refused.
#[test]
fn a_keyframe_on_something_that_is_not_an_element_is_refused() {
    let (mut session, project, _) = a_project_with_an_element();
    let error = session
        .execute(
            "art.keyframe.upsert",
            &json!({ "element": project, "path": "opacity", "time": 0, "value": 1.0 }),
        )
        .expect_err("a project is not an element");
    assert!(error.to_string().contains("not an element"), "the refusal says what is wrong: {error}");
}
