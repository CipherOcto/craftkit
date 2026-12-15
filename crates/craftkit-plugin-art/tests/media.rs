//! The **media library** of a project: its assets, added and removed.
//!
//! An asset is a token, not a file: the project holds a list of them, and
//! an element on the timeline plays one by its token.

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

/// A project with one scene, one video track and one video element that
/// plays the token `clip-1`.
fn a_project_with_a_clip() -> (Session, u64, u64) {
    let (mut session, project) = a_project();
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
            &json!({ "track": track, "name": "clip", "start": 0, "duration": 1000, "media": "clip-1" }),
        )
        .expect("the element is added")
        .data["id"]
        .as_u64()
        .expect("the element has an id");
    (session, project, element)
}

/// An asset is **what was asked for**, with the fields it was given.
#[test]
fn an_asset_is_added_with_its_fields() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute(
            "art.media.add",
            &json!({
                "project": project,
                "name": "clip one",
                "media_type": "video",
                "media": "clip-1",
                "width": 1920,
                "height": 1080,
                "duration": 5000000
            }),
        )
        .expect("the asset is added");
    assert_eq!(outcome.data["id"], json!(1), "the first asset is numbered one");
    let asset = &outcome.data["asset"];
    assert_eq!(asset["name"], json!("clip one"), "the name is what was given");
    assert_eq!(asset["type"], json!("video"), "the kind is what was given");
    assert_eq!(asset["media"], json!("clip-1"), "the token is what was given");
    assert_eq!(asset["width"], json!(1920), "and the width");
    assert_eq!(asset["height"], json!(1080), "and the height");
    assert_eq!(asset["duration"], json!(5000000), "and the duration");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["media"].as_array().map(Vec::len), Some(1), "the project holds the library");
}

/// A field that is **not given is not stored**.
#[test]
fn a_field_that_is_not_given_is_not_stored() {
    let (mut session, project) = a_project();
    let outcome = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "a photo", "media_type": "image", "media": "photo-1" }),
        )
        .expect("the asset is added");
    let asset = &outcome.data["asset"];
    assert!(asset.get("width").is_none(), "no width was given, so there is none");
    assert!(asset.get("height").is_none(), "no height was given, so there is none");
    assert!(asset.get("duration").is_none(), "no duration was given, so there is none");
}

/// Each asset takes **a number of its own**: one more than the largest.
#[test]
fn each_asset_takes_a_number_of_its_own() {
    let (mut session, project) = a_project();
    let first = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "one", "media_type": "image", "media": "tok-1" }),
        )
        .expect("the first asset is added");
    let second = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "two", "media_type": "audio", "media": "tok-2" }),
        )
        .expect("the second asset is added");
    assert_eq!(first.data["id"], json!(1), "the first is one");
    assert_eq!(second.data["id"], json!(2), "and the second is two");
    assert_eq!(second.data["assets"].as_array().map(Vec::len), Some(2), "and the library holds both");
}

/// A kind of media that the crate **does not know** is refused by name.
#[test]
fn a_kind_of_media_that_is_not_known_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "a scent", "media_type": "smell", "media": "tok-1" }),
        )
        .expect_err("there is no media of type smell");
    let message = error.to_string();
    assert!(message.contains("smell"), "the refusal names the kind: {message}");
    assert!(message.contains("image"), "and says what media is: {message}");
}

/// A token that an asset **already has** is refused by name.
#[test]
fn a_token_that_is_already_held_is_refused() {
    let (mut session, project) = a_project();
    session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "one", "media_type": "image", "media": "tok-1" }),
        )
        .expect("the first asset is added");
    let error = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "two", "media_type": "image", "media": "tok-1" }),
        )
        .expect_err("the token is already held");
    assert!(error.to_string().contains("tok-1"), "the refusal names the token: {error}");
}

/// A **name or a token that is empty** is refused by name.
#[test]
fn an_empty_name_or_token_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "  ", "media_type": "image", "media": "tok-1" }),
        )
        .expect_err("a blank name is not a name");
    assert!(error.to_string().contains("name"), "the refusal says what is wrong: {error}");
    let error = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "one", "media_type": "image", "media": " " }),
        )
        .expect_err("a blank token is not a token");
    assert!(error.to_string().contains("token"), "the refusal says what is wrong: {error}");
}

/// A width **of zero** is refused, not clamped.
#[test]
fn a_width_of_zero_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "one", "media_type": "image", "media": "tok-1", "width": 0 }),
        )
        .expect_err("a width of zero is not a size");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
}

/// Removing an asset takes it out of the library **and its elements with
/// it**, and counts them.
#[test]
fn removing_an_asset_takes_its_elements_with_it() {
    let (mut session, project, element) = a_project_with_a_clip();
    session
        .execute(
            "art.media.add",
            &json!({ "project": project, "name": "clip one", "media_type": "video", "media": "clip-1" }),
        )
        .expect("the asset is added");
    let outcome = session
        .execute("art.media.remove", &json!({ "project": project, "asset": 1 }))
        .expect("the asset is removed");
    assert_eq!(outcome.data["elements"], json!(1), "the element that played it went with it");
    assert_eq!(outcome.data["assets"], json!([]), "and the library is empty");
    assert!(session.document().node(element).is_none(), "the element is gone");
    let node = session.document().node(project).expect("the project is there");
    assert_eq!(node.data["media"], json!([]), "and the project says so too");
}

/// An asset that **is not there** is refused by name.
#[test]
fn an_asset_that_is_not_there_is_refused() {
    let (mut session, project) = a_project();
    let error = session
        .execute("art.media.remove", &json!({ "project": project, "asset": 7 }))
        .expect_err("there is no asset 7");
    assert!(error.to_string().contains("numbered 7"), "the refusal names the number: {error}");
}

/// The media of something that is **not a project** is refused.
#[test]
fn the_media_of_something_that_is_not_a_project_is_refused() {
    let (mut session, project) = a_project();
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let error = session
        .execute(
            "art.media.add",
            &json!({ "project": scene, "name": "one", "media_type": "image", "media": "tok-1" }),
        )
        .expect_err("a scene is not a project");
    assert!(error.to_string().contains("not a project"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.media.remove", &json!({ "project": scene, "asset": 1 }))
        .expect_err("a scene is not a project");
    assert!(error.to_string().contains("not a project"), "the refusal says what is wrong: {error}");
}
