//! The **settings** of a project: one record, edited.
//!
//! The record holds the frame rate, the time base, the canvas size, the
//! background and the guides. The command edits the time base; the record
//! it gives back is the whole of what the project says.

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

/// A project, with the default frame rate and time base.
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

/// The settings record **holds what was set**, and the frame rate and the
/// time base the battery already carried are still there.
#[test]
fn the_settings_record_holds_what_was_set() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute("art.project.settings", &json!({ "project": project, "fps": 60 }))
        .expect("the settings are edited");
    let settings = &outcome.data["settings"];
    assert_eq!(settings["fps"], json!(60), "the frame rate is what it was set to");
    assert_eq!(
        settings["ticks_per_second"],
        json!(1_000_000),
        "and the time base the battery already carried is still there"
    );
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["fps"], json!(60), "and the project holds the record");
    assert_eq!(node.data["ticks_per_second"], json!(1_000_000), "with both settings in it");
}

/// A setting that is **not given is not changed**.
#[test]
fn a_setting_that_is_not_given_is_not_changed() {
    let (mut session, project) = a_project();
    session
        .execute("art.project.settings", &json!({ "project": project, "fps": 24, "ticks_per_second": 48000 }))
        .expect("both settings are set");
    let outcome = session
        .execute("art.project.settings", &json!({ "project": project, "fps": 30 }))
        .expect("only the frame rate is set");
    assert_eq!(outcome.data["settings"]["ticks_per_second"], json!(48000), "the time base is as it was");
    let outcome = session
        .execute("art.project.settings", &json!({ "project": project, "ticks_per_second": 96000 }))
        .expect("only the time base is set");
    assert_eq!(outcome.data["settings"]["fps"], json!(30), "and the frame rate is as it was");
}

/// The record is **one record**: what the canvas, the background and the
/// guides say is in it too.
#[test]
fn the_settings_record_is_the_whole_record() {
    let (mut session, project) = a_project();
    session
        .execute("art.canvas.size", &json!({ "project": project, "width": 1080, "height": 1920 }))
        .expect("the canvas size is set");
    session
        .execute("art.background.color", &json!({ "project": project, "color": "#102030" }))
        .expect("the background is set");
    session
        .execute("art.guides.set", &json!({ "project": project, "guide": "thirds", "on": true }))
        .expect("the guide is set");
    let outcome = session
        .execute("art.project.settings", &json!({ "project": project }))
        .expect("the record is given back");
    let settings = &outcome.data["settings"];
    assert_eq!(settings["canvas"], json!({ "width": 1080, "height": 1920 }), "the canvas is in the record");
    assert_eq!(
        settings["background"],
        json!({ "type": "color", "color": "#102030" }),
        "and the background is in the record"
    );
    assert_eq!(settings["guides"], json!(["thirds"]), "and the guides are in the record");
}

/// A frame rate that is **not above zero** is refused.
#[test]
fn a_frame_rate_of_zero_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute("art.project.settings", &json!({ "project": project, "fps": 0 }))
        .expect_err("a frame rate of zero is not a frame rate");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.project.settings", &json!({ "project": project, "ticks_per_second": 0 }))
        .expect_err("a tick rate of zero is not a tick rate");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
}

/// The settings of something that is **not a project** are refused.
#[test]
fn the_settings_of_something_that_is_not_a_project_are_refused() {
    let (mut session, project) = a_project();
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let error = session
        .execute("art.project.settings", &json!({ "project": scene, "fps": 24 }))
        .expect_err("a scene is not a project");
    assert!(error.to_string().contains("not a project"), "the refusal says what is wrong: {error}");
}
