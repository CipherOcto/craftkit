//! The **canvas size** of a project.
//!
//! The composition has a size — its width and its height, in pixels — and
//! that size is a setting of the project. A size that is not a whole
//! number above zero is refused rather than clamped.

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

/// A project, and nothing else.
fn a_project() -> (Session, u64) {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let project = session
        .execute("art.project.add", &json!({ "name": "the film" }))
        .expect("the project is added")
        .data["id"]
        .as_u64()
        .expect("the project has an id");
    (session, project)
}

/// The canvas size is **the size asked for**.
#[test]
fn the_canvas_size_is_the_size_asked_for() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute("art.canvas.size", &json!({ "project": project, "width": 1920, "height": 1080 }))
        .expect("the canvas size is set");
    assert_eq!(outcome.data["width"], json!(1920), "the answer says how wide");
    assert_eq!(outcome.data["height"], json!(1080), "and how tall");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["canvas"], json!({ "width": 1920, "height": 1080 }), "and the project says so too");
}

/// A size that is **not positive** is refused.
#[test]
fn a_size_that_is_not_positive_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute("art.canvas.size", &json!({ "project": project, "width": 0, "height": 1080 }))
        .expect_err("a width of zero is not a size");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.canvas.size", &json!({ "project": project, "width": 1920, "height": -1 }))
        .expect_err("a negative height is not a size");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.canvas.size", &json!({ "project": project, "width": 19.5, "height": 1080 }))
        .expect_err("half a pixel is not a size");
    assert!(error.to_string().contains("whole number"), "the refusal says what is wrong: {error}");
    let node = session.document().node(project).expect("the project is there");
    assert!(node.data.get("canvas").is_none(), "and the project was not changed");
}

/// A canvas size of something that is **not a project** is refused.
#[test]
fn a_canvas_size_of_something_that_is_not_a_project_is_refused() {
    let (mut session, project) = a_project();
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let error = session
        .execute("art.canvas.size", &json!({ "project": scene, "width": 100, "height": 100 }))
        .expect_err("a scene is not a project");
    assert!(error.to_string().contains("not a project"), "the refusal says what is wrong: {error}");
}

/// A canvas size of a project that is **not there** is refused.
#[test]
fn a_canvas_size_of_a_project_that_is_not_there_is_refused() {
    let (mut session, _) = a_project();
    let error = session
        .execute("art.canvas.size", &json!({ "project": 999, "width": 100, "height": 100 }))
        .expect_err("there is no project 999");
    assert!(error.to_string().contains("there is no project"), "the refusal says what is wrong: {error}");
}
