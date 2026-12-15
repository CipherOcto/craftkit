//! **Picture edits**: the background removed, the watermark removed.
//!
//! The work is a task of the session's registry, and the edit is a fact
//! about the picture kept in its payload. A picture that is not a picture
//! is refused by name, and so is an edit that is already there.

use craftkit_plugin_image::{ADD_PICTURE, PICTURE_KIND, REMOVE_BACKGROUND, REMOVE_WATERMARK};
use craftkit_sdk::Registry;
use craftkit_sdk::Session;
use craftkit_sdk::command::CommandSpec;
use craftkit_sdk::document::{Colour, NodeKindSpec};
use craftkit_sdk::serde_json::json;

/// A session with this battery's commands in it.
fn session() -> Session {
    let mut commands: Registry<CommandSpec> = Registry::new();
    commands.register(ADD_PICTURE.clone()).expect("the command is registered");
    commands.register(REMOVE_BACKGROUND.clone()).expect("the command is registered");
    commands.register(REMOVE_WATERMARK.clone()).expect("the command is registered");
    let mut kinds: Registry<NodeKindSpec> = Registry::new();
    kinds.register(PICTURE_KIND).expect("the kind is registered");
    Session::with_formats(
        commands,
        kinds,
        Registry::<craftkit_sdk::format::FormatSpec>::new(),
        Registry::<craftkit_sdk::format::MigrationSpec>::new(),
        Registry::<craftkit_sdk::evaluator::EvaluatorSpec>::new(),
    )
}

/// A PNG file written by the tree's own writer.
fn a_png_file(name: &str) -> String {
    let image = craftkit_raster::Image::new(2, 2, Colour::WHITE);
    let path = craftkit_scratch::file(&format!("craftkit-v2-edit-{name}.png")).expect("the scratch is made");
    std::fs::write(&path, image.to_png()).expect("the picture is written");
    path.to_string_lossy().to_string()
}

/// A session with one picture in it, and its node id.
fn a_picture(name: &str) -> (Session, u64) {
    let path = a_png_file(name);
    let mut session = session();
    let id = session
        .execute("image.add", &json!({ "path": path, "name": "square" }))
        .expect("the picture is added")
        .data["id"]
        .as_u64()
        .expect("the picture has an id");
    (session, id)
}

/// The **background** is removed: the picture records the edit, and the
/// work is a task of the session's registry.
#[test]
fn the_background_is_removed() {
    let (mut session, picture) = a_picture("background");
    let outcome = session
        .execute("image.background.remove", &json!({ "picture": picture }))
        .expect("the background is removed");
    assert_eq!(outcome.data["edit"], json!("background"), "the answer says what was removed");
    assert_eq!(outcome.data["edits"], json!(["background"]), "and what the picture carries");
    let task = outcome.data["task"].as_u64().expect("the work is a task");
    let found = session.tasks().task(task).expect("the task is in the registry");
    assert_eq!(found.kind, "image.background.remove", "the task says what kind of work it is");
    let node = session.document().node(picture).expect("the picture is there");
    assert_eq!(node.data["edits"], json!(["background"]), "the picture carries the edit");
}

/// A **provider's handle** is attached to the task, and it may come later.
#[test]
fn a_handle_is_attached_to_the_task() {
    let (mut session, picture) = a_picture("handle");
    let outcome = session
        .execute("image.watermark.remove", &json!({ "picture": picture, "handle": "provider-job-7" }))
        .expect("the watermark is removed");
    assert_eq!(outcome.data["handle"], json!("provider-job-7"), "the answer carries the handle");
    let task = outcome.data["task"].as_u64().expect("the work is a task");
    let found = session.tasks().task(task).expect("the task is in the registry");
    assert_eq!(found.handle.as_deref(), Some("provider-job-7"), "the task carries the provider's id");
}

/// The **watermark** is removed, and both edits are kept in the order of
/// their kinds.
#[test]
fn the_watermark_is_removed() {
    let (mut session, picture) = a_picture("watermark");
    session
        .execute("image.watermark.remove", &json!({ "picture": picture }))
        .expect("the watermark is removed");
    let outcome = session
        .execute("image.background.remove", &json!({ "picture": picture }))
        .expect("the background is removed");
    assert_eq!(
        outcome.data["edits"],
        json!(["background", "watermark"]),
        "the picture carries both edits, in the order of their kinds"
    );
}

/// An edit that is **already there** is refused by name.
#[test]
fn an_edit_that_is_already_there_is_refused() {
    let (mut session, picture) = a_picture("twice");
    session
        .execute("image.background.remove", &json!({ "picture": picture }))
        .expect("the background is removed");
    let error = session
        .execute("image.background.remove", &json!({ "picture": picture }))
        .expect_err("the background is already gone");
    assert!(error.to_string().contains("already removed"), "the refusal says what is wrong: {error}");
    let node = session.document().node(picture).expect("the picture is there");
    assert_eq!(node.data["edits"], json!(["background"]), "and the picture is not changed");
}

/// A node that is **not a picture**, and a picture that is not there, are
/// both refused by name.
#[test]
fn a_node_that_is_not_a_picture_is_refused() {
    let (mut session, _) = a_picture("notapicture");
    let error = session
        .execute("image.background.remove", &json!({ "picture": 999 }))
        .expect_err("there is no picture 999");
    assert!(error.to_string().contains("no picture"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("image.watermark.remove", &json!({ "picture": 999 }))
        .expect_err("there is no picture 999");
    assert!(error.to_string().contains("no picture"), "the refusal says what is wrong: {error}");
}
