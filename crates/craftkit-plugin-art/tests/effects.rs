//! The **effect stack** of an element.
//!
//! An element carries a stack of effects: each entry is a type, a table of
//! parameters and an enabled flag, and the order of the stack is the order
//! the effects are applied in.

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

/// A project with a video track holding a video element and an audio
/// track holding an audio element.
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
    let video = session
        .execute("art.track.video.add", &json!({ "scene": scene, "name": "V1" }))
        .expect("the video track is added")
        .data["id"]
        .as_u64()
        .expect("the video track has an id");
    let audio = session
        .execute("art.track.audio.add", &json!({ "scene": scene, "name": "A1" }))
        .expect("the audio track is added")
        .data["id"]
        .as_u64()
        .expect("the audio track has an id");
    let element = session
        .execute(
            "art.element.video.add",
            &json!({ "track": video, "name": "the shot", "start": 0, "duration": 100, "media": "m_1" }),
        )
        .expect("the video element is added")
        .data["id"]
        .as_u64()
        .expect("the video element has an id");
    let sound = session
        .execute(
            "art.element.audio.add",
            &json!({ "track": audio, "name": "the song", "start": 0, "duration": 100, "media": "m_2" }),
        )
        .expect("the audio element is added")
        .data["id"]
        .as_u64()
        .expect("the audio element has an id");
    (session, element, sound)
}

/// An added effect is at the **end of the stack**, with the default
/// parameters of its definition.
#[test]
fn an_effect_is_added_at_the_end_of_the_stack() {
    let (mut session, element, _) = a_project();
    let outcome = session
        .execute("art.effect.add", &json!({ "element": element, "effect_type": "blur" }))
        .expect("the effect is added");
    assert_eq!(outcome.data["effect"], json!(1), "the first effect takes the first number");
    let stack = session.document().node(element).map(|node| node.data["effects"].clone());
    assert_eq!(
        stack,
        Some(json!([{ "id": 1, "type": "blur", "enabled": true, "params": { "intensity": 15.0 } }])),
        "the effect is at the end of the stack with its default parameters"
    );
}

/// The effects are **in the order they were added**.
#[test]
fn the_effects_are_in_the_order_they_were_added() {
    let (mut session, element, _) = a_project();
    for _ in 0..3 {
        session
            .execute("art.effect.add", &json!({ "element": element, "effect_type": "blur" }))
            .expect("the effect is added");
    }
    let node = session.document().node(element).expect("the element is there");
    let ids: Vec<u64> = node.data["effects"]
        .as_array()
        .expect("the stack is an array")
        .iter()
        .filter_map(|effect| effect.get("id").and_then(|id| id.as_u64()))
        .collect();
    assert_eq!(ids, vec![1, 2, 3], "the stack is in the order the effects were added");
}

/// A **removed effect** is gone, and the others keep their order.
#[test]
fn a_removed_effect_is_gone() {
    let (mut session, element, _) = a_project();
    for _ in 0..3 {
        session
            .execute("art.effect.add", &json!({ "element": element, "effect_type": "blur" }))
            .expect("the effect is added");
    }
    session.execute("art.effect.remove", &json!({ "element": element, "effect": 2 })).expect("it is removed");
    let node = session.document().node(element).expect("the element is there");
    let ids: Vec<u64> = node.data["effects"]
        .as_array()
        .expect("the stack is an array")
        .iter()
        .filter_map(|effect| effect.get("id").and_then(|id| id.as_u64()))
        .collect();
    assert_eq!(ids, vec![1, 3], "the removed effect is gone and the others stay in order");
    let error = session
        .execute("art.effect.remove", &json!({ "element": element, "effect": 2 }))
        .expect_err("the effect is not on the stack any more");
    assert!(error.to_string().contains("no effect number 2"), "the refusal says what is wrong: {error}");
}

/// A **reordered** stack is the order asked for.
#[test]
fn a_reordered_stack_is_the_order_asked_for() {
    let (mut session, element, _) = a_project();
    for _ in 0..3 {
        session
            .execute("art.effect.add", &json!({ "element": element, "effect_type": "blur" }))
            .expect("the effect is added");
    }
    session
        .execute("art.effect.reorder", &json!({ "element": element, "from": 2, "to": 0 }))
        .expect("the stack is reordered");
    let node = session.document().node(element).expect("the element is there");
    let ids: Vec<u64> = node.data["effects"]
        .as_array()
        .expect("the stack is an array")
        .iter()
        .filter_map(|effect| effect.get("id").and_then(|id| id.as_u64()))
        .collect();
    assert_eq!(ids, vec![3, 1, 2], "the last effect is now the first, and the others follow");
    let error = session
        .execute("art.effect.reorder", &json!({ "element": element, "from": 0, "to": 9 }))
        .expect_err("there is no effect at place 9");
    assert!(error.to_string().contains("counted from zero"), "the refusal says what is wrong: {error}");
}

/// A **toggled effect** is off, and the same command turns it back on.
#[test]
fn a_toggled_effect_is_off() {
    let (mut session, element, _) = a_project();
    session
        .execute("art.effect.add", &json!({ "element": element, "effect_type": "blur" }))
        .expect("the effect is added");
    let outcome = session
        .execute("art.effect.toggle", &json!({ "element": element, "effect": 1 }))
        .expect("it is toggled");
    assert_eq!(outcome.data["enabled"], json!(false), "the answer says it is off");
    let node = session.document().node(element).expect("the element is there");
    assert_eq!(node.data["effects"][0]["enabled"], json!(false), "and the stack says so too");
    let outcome = session
        .execute("art.effect.toggle", &json!({ "element": element, "effect": 1 }))
        .expect("it is toggled");
    assert_eq!(outcome.data["enabled"], json!(true), "and the same command turns it back on");
}

/// A **parameter** is set, and one the effect does not have is refused.
#[test]
fn a_parameter_that_the_effect_does_not_have_is_refused() {
    let (mut session, element, _) = a_project();
    session
        .execute("art.effect.add", &json!({ "element": element, "effect_type": "blur" }))
        .expect("the effect is added");
    session
        .execute(
            "art.effect.set",
            &json!({ "element": element, "effect": 1, "param": "intensity", "value": 40.0 }),
        )
        .expect("the parameter is set");
    let node = session.document().node(element).expect("the element is there");
    assert_eq!(
        node.data["effects"][0]["params"]["intensity"],
        json!(40.0),
        "the parameter is what it was set to"
    );
    let error = session
        .execute(
            "art.effect.set",
            &json!({ "element": element, "effect": 1, "param": "radius", "value": 4.0 }),
        )
        .expect_err("the blur effect has no radius parameter");
    assert!(error.to_string().contains("no parameter `radius`"), "the refusal says what is wrong: {error}");
    let error = session
        .execute(
            "art.effect.set",
            &json!({ "element": element, "effect": 1, "param": "intensity", "value": 400.0 }),
        )
        .expect_err("the intensity is from 0 to 100");
    assert!(error.to_string().contains("from 0 to 100"), "a value out of the range is refused: {error}");
}

/// An effect of a type the crate **does not know** is refused by name.
#[test]
fn an_effect_of_an_unknown_type_is_refused() {
    let (mut session, element, _) = a_project();
    let error = session
        .execute("art.effect.add", &json!({ "element": element, "effect_type": "swirl" }))
        .expect_err("there is no effect of type swirl");
    assert!(
        error.to_string().contains("no effect of type `swirl`"),
        "the refusal says what is wrong: {error}"
    );
}

/// An element that is **not visual** has no effect stack, and asking one
/// is refused by name.
#[test]
fn a_non_visual_element_has_no_effect_stack() {
    let (mut session, _, sound) = a_project();
    let error = session
        .execute("art.effect.add", &json!({ "element": sound, "effect_type": "blur" }))
        .expect_err("an audio element has no effect stack");
    assert!(error.to_string().contains("no effect stack"), "the refusal says what is wrong: {error}");
}

/// An effect on something that is **not an element** is refused.
#[test]
fn an_effect_on_something_that_is_not_an_element_is_refused() {
    let (mut session, element, _) = a_project();
    let track = session
        .document()
        .node(element)
        .and_then(|element| session.document().parent_of(element.id).flatten())
        .expect("the element is on a track");
    let error = session
        .execute("art.effect.add", &json!({ "element": track, "effect_type": "blur" }))
        .expect_err("a track is not an element");
    assert!(error.to_string().contains("not an element"), "the refusal says what is wrong: {error}");
}
