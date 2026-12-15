//! What is **drawn around the composition**: the background and the guides.
//!
//! The background is either a colour or a blur, and the command that sets
//! one sets the other away. A guide is a kind — thirds, grid or the safe
//! area — set on or off, or flipped when the command is not told which.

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

/// A background colour is **the colour asked for**, written in lower case.
#[test]
fn the_background_is_the_colour_asked_for() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute("art.background.color", &json!({ "project": project, "color": "#1A2B3C" }))
        .expect("the background colour is set");
    assert_eq!(
        outcome.data["background"],
        json!({ "type": "color", "color": "#1a2b3c" }),
        "the answer says the background is a colour"
    );
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(
        node.data["background"],
        json!({ "type": "color", "color": "#1a2b3c" }),
        "and the project says so too"
    );
}

/// A colour that is **not a colour** is refused by name.
#[test]
fn a_colour_that_is_not_a_colour_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute("art.background.color", &json!({ "project": project, "color": "not-a-colour" }))
        .expect_err("a word is not a colour");
    assert!(error.to_string().contains('#'), "the refusal says what it wanted: {error}");
    let node = session.document().node(project).expect("the project is there");
    assert!(node.data.get("background").is_none(), "and the project was not changed");
}

/// A background **blur** is the intensity asked for.
#[test]
fn the_background_is_the_blur_asked_for() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute("art.background.blur", &json!({ "project": project, "intensity": 200 }))
        .expect("the background blur is set");
    assert_eq!(
        outcome.data["background"],
        json!({ "type": "blur", "intensity": 200.0 }),
        "the answer says the background is a blur"
    );
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(
        node.data["background"],
        json!({ "type": "blur", "intensity": 200.0 }),
        "and the project says so too"
    );
}

/// A blur **below zero** is refused.
#[test]
fn a_blur_below_zero_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute("art.background.blur", &json!({ "project": project, "intensity": -1 }))
        .expect_err("a blur below zero is not a blur");
    assert!(error.to_string().contains("from zero up"), "the refusal says what is wrong: {error}");
}

/// The background is **one of two things, not both**: the command that
/// sets the blur sets the colour away, and the other way round.
#[test]
fn the_background_is_either_a_colour_or_a_blur() {
    let (mut session, project) = a_project();
    session
        .execute("art.background.color", &json!({ "project": project, "color": "#000000" }))
        .expect("the background colour is set");
    session
        .execute("art.background.blur", &json!({ "project": project, "intensity": 100 }))
        .expect("the background blur is set");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(
        node.data["background"],
        json!({ "type": "blur", "intensity": 100.0 }),
        "the blur replaced the colour"
    );
    session
        .execute("art.background.color", &json!({ "project": project, "color": "#ffffff" }))
        .expect("the background colour is set again");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(
        node.data["background"],
        json!({ "type": "color", "color": "#ffffff" }),
        "and the colour replaced the blur"
    );
}

/// A guide is **set on and off**, and the guides are kept in the order of
/// their kinds.
#[test]
fn a_guide_is_set_on_and_off() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute("art.guides.set", &json!({ "project": project, "guide": "safe", "on": true }))
        .expect("the safe guide is set on");
    assert_eq!(outcome.data["on"], json!(true), "the answer says the guide is on");
    session
        .execute("art.guides.set", &json!({ "project": project, "guide": "thirds", "on": true }))
        .expect("the thirds guide is set on");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["guides"], json!(["thirds", "safe"]), "the guides are in the order of their kinds");
    session
        .execute("art.guides.set", &json!({ "project": project, "guide": "thirds", "on": false }))
        .expect("the thirds guide is set off");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["guides"], json!(["safe"]), "the thirds guide is gone");
}

/// A guide that is **not told whether it is on flips**.
#[test]
fn a_guide_that_is_not_told_flips() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute("art.guides.set", &json!({ "project": project, "guide": "grid" }))
        .expect("the grid guide is flipped on");
    assert_eq!(outcome.data["on"], json!(true), "a guide that was off is now on");
    let outcome = session
        .execute("art.guides.set", &json!({ "project": project, "guide": "grid" }))
        .expect("the grid guide is flipped off");
    assert_eq!(outcome.data["on"], json!(false), "a guide that was on is now off");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["guides"], json!([]), "and no guide is left");
}

/// A guide **of a kind the crate does not know** is refused by name.
#[test]
fn a_guide_of_an_unknown_kind_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute("art.guides.set", &json!({ "project": project, "guide": "ticks", "on": true }))
        .expect_err("there is no guide called ticks");
    let message = error.to_string();
    assert!(message.contains("ticks"), "the refusal names the kind: {message}");
    assert!(message.contains("thirds"), "and says what a guide is: {message}");
}

/// A background or a guide of something that is **not a project** is
/// refused.
#[test]
fn a_background_of_something_that_is_not_a_project_is_refused() {
    let (mut session, project) = a_project();
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let error = session
        .execute("art.background.color", &json!({ "project": scene, "color": "#000000" }))
        .expect_err("a scene is not a project");
    assert!(error.to_string().contains("not a project"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.guides.set", &json!({ "project": scene, "guide": "thirds", "on": true }))
        .expect_err("a scene is not a project");
    assert!(error.to_string().contains("not a project"), "the refusal says what is wrong: {error}");
}
