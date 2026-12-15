//! The **removal** of a scene.
//!
//! A removed scene is gone, and its tracks are gone with it: they are
//! under the scene, and a scene that is not there is not a scene whose
//! tracks are there either. The main scene is not removed, because the
//! project's length is the length of its main scene.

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

/// A project with two scenes: a main one with a track and an element, and
/// another one with a track of its own.
fn a_project() -> (Session, u64, u64, u64, u64) {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let project = session
        .execute("art.project.add", &json!({ "name": "the film" }))
        .expect("the project is added")
        .data["id"]
        .as_u64()
        .expect("the project has an id");
    let main = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the main scene is added")
        .data["id"]
        .as_u64()
        .expect("the main scene has an id");
    let other = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act two" }))
        .expect("the other scene is added")
        .data["id"]
        .as_u64()
        .expect("the other scene has an id");
    let track = session
        .execute("art.track.video.add", &json!({ "scene": main, "name": "V1" }))
        .expect("the main track is added")
        .data["id"]
        .as_u64()
        .expect("the main track has an id");
    let other_track = session
        .execute("art.track.audio.add", &json!({ "scene": other, "name": "A1" }))
        .expect("the other track is added")
        .data["id"]
        .as_u64()
        .expect("the other track has an id");
    session
        .execute(
            "art.element.video.add",
            &json!({ "track": track, "name": "the shot", "start": 0, "duration": 100, "media": "m_1" }),
        )
        .expect("the element is added");
    (session, project, main, other, other_track)
}

/// A scene is **removed**, and its tracks are gone with it.
#[test]
fn a_scene_is_removed_with_its_tracks() {
    let (mut session, project, main, other, other_track) = a_project();
    let outcome =
        session.execute("art.scene.remove", &json!({ "scene": other })).expect("the scene is removed");
    assert_eq!(outcome.data["tracks"], json!(1), "the answer says how many tracks went with it");
    assert!(session.document().node(other).is_none(), "the scene is gone");
    assert!(session.document().node(other_track).is_none(), "and its track is gone with it");
    let project = session.document().node(project).expect("the project is there");
    let scenes: Vec<u64> = project.children.iter().map(|child| child.id).collect();
    assert_eq!(scenes, vec![main], "the project keeps the main scene");
    let plan = session.evaluate();
    let project_plan = plan.items.iter().find(|item| item.node == project.id && item.kind == "art.timeline");
    assert_eq!(
        project_plan.map(|item| item.value["end"].clone()),
        Some(json!(100)),
        "and the project is still as long as its main scene"
    );
}

/// Removing a **main** scene is refused: the project's length is the
/// length of its main scene.
#[test]
fn a_removal_of_the_main_scene_is_refused() {
    let (mut session, _, main, _, _) = a_project();
    let error = session
        .execute("art.scene.remove", &json!({ "scene": main }))
        .expect_err("the main scene is not removed");
    assert!(error.to_string().contains("main scene"), "the refusal says what is wrong: {error}");
    assert!(session.document().node(main).is_some(), "and the main scene is still there");
}

/// Removing a scene that is **not there** is refused.
#[test]
fn a_removal_of_a_scene_that_is_not_there_is_refused() {
    let (mut session, _, _, _, _) = a_project();
    let error =
        session.execute("art.scene.remove", &json!({ "scene": 999 })).expect_err("there is no scene 999");
    assert!(error.to_string().contains("there is no scene"), "the refusal says what is wrong: {error}");
}

/// Removing something that is **not a scene** is refused.
#[test]
fn a_removal_of_something_that_is_not_a_scene_is_refused() {
    let (mut session, _, _, _, other_track) = a_project();
    let error = session
        .execute("art.scene.remove", &json!({ "scene": other_track }))
        .expect_err("a track is not a scene");
    assert!(error.to_string().contains("not a scene"), "the refusal says what is wrong: {error}");
}
