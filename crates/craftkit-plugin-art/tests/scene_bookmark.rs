//! The **bookmarks** of a scene.
//!
//! A bookmark is a point in time on a scene. A bookmarked time that has
//! none is added; the same command at a time that has one takes it away.
//! A bookmark outside the scene is refused.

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

/// A project with a scene and an element from 0 to 100 ticks.
fn a_project() -> (Session, u64) {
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
    session
        .execute(
            "art.element.video.add",
            &json!({ "track": track, "name": "the shot", "start": 0, "duration": 100, "media": "m_1" }),
        )
        .expect("the element is added");
    (session, scene)
}

/// A bookmark is **on its scene**, at the time it was set.
#[test]
fn a_bookmark_is_on_its_scene() {
    let (mut session, scene) = a_project();
    let outcome = session
        .execute("art.scene.bookmark", &json!({ "scene": scene, "at": 50, "note": "the cut" }))
        .expect("the bookmark is set");
    assert_eq!(outcome.data["bookmarked"], json!(true), "the answer says it was set");
    assert_eq!(
        outcome.data["bookmarks"],
        json!([{ "time": 50, "note": "the cut" }]),
        "the answer holds the bookmarks of the scene"
    );
    let node = session.document().node(scene).expect("the scene is there");
    assert_eq!(
        node.data["bookmarks"],
        json!([{ "time": 50, "note": "the cut" }]),
        "and the scene holds them too"
    );
}

/// Toggling the same bookmark **twice** leaves the scene as it was.
#[test]
fn toggling_a_bookmark_twice_leaves_it_as_it_was() {
    let (mut session, scene) = a_project();
    session.execute("art.scene.bookmark", &json!({ "scene": scene, "at": 50 })).expect("the bookmark is set");
    let outcome = session
        .execute("art.scene.bookmark", &json!({ "scene": scene, "at": 50 }))
        .expect("it is taken away");
    assert_eq!(outcome.data["bookmarked"], json!(false), "the second run takes it away");
    assert_eq!(outcome.data["bookmarks"], json!([]), "and the scene has none now");
    let node = session.document().node(scene).expect("the scene is there");
    assert_eq!(node.data["bookmarks"], json!([]), "the scene agrees");
}

/// The bookmarks of a scene are kept **in order of time**.
#[test]
fn the_bookmarks_of_a_scene_are_in_order_of_time() {
    let (mut session, scene) = a_project();
    session.execute("art.scene.bookmark", &json!({ "scene": scene, "at": 80 })).expect("the bookmark is set");
    session.execute("art.scene.bookmark", &json!({ "scene": scene, "at": 20 })).expect("the bookmark is set");
    session.execute("art.scene.bookmark", &json!({ "scene": scene, "at": 50 })).expect("the bookmark is set");
    let node = session.document().node(scene).expect("the scene is there");
    assert_eq!(
        node.data["bookmarks"],
        json!([{ "time": 20 }, { "time": 50 }, { "time": 80 }]),
        "the bookmarks are sorted by their time"
    );
}

/// A bookmark **outside the scene** is refused: before the start and past
/// the end.
#[test]
fn a_bookmark_outside_the_scene_is_refused() {
    let (mut session, scene) = a_project();
    let error = session
        .execute("art.scene.bookmark", &json!({ "scene": scene, "at": 150 }))
        .expect_err("the scene ends at 100 ticks");
    assert!(error.to_string().contains("past its end"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.scene.bookmark", &json!({ "scene": scene, "at": -5 }))
        .expect_err("a time before the start of the scene is not a time");
    assert!(!error.to_string().is_empty(), "a negative time is refused too: {error}");
    let node = session.document().node(scene).expect("the scene is there");
    assert!(node.data.get("bookmarks").is_none(), "and nothing was set");
}

/// A bookmark of something that is **not a scene** is refused.
#[test]
fn a_bookmark_of_something_that_is_not_a_scene_is_refused() {
    let (mut session, scene) = a_project();
    let track = session
        .document()
        .node(scene)
        .and_then(|scene| scene.children.first())
        .map(|track| track.id)
        .expect("the track is there");
    let error = session
        .execute("art.scene.bookmark", &json!({ "scene": track, "at": 10 }))
        .expect_err("a track is not a scene");
    assert!(error.to_string().contains("not a scene"), "the refusal says what is wrong: {error}");
}

/// A bookmark of a scene that is **not there** is refused.
#[test]
fn a_bookmark_of_a_scene_that_is_not_there_is_refused() {
    let (mut session, _) = a_project();
    let error = session
        .execute("art.scene.bookmark", &json!({ "scene": 999, "at": 10 }))
        .expect_err("there is no scene 999");
    assert!(error.to_string().contains("there is no scene"), "the refusal says what is wrong: {error}");
}
