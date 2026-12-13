//! The **duplicate** of a path: a copy that is a path of its own.
//!
//! The copy is the same shape with the same paint, and changing it does
//! not change the path it was made from.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A **rectangle**, and its id.
fn rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    outcome.data["id"].as_u64().expect("the rectangle has an id")
}

/// The **paths** in the document, in order.
fn paths(session: &Session) -> Vec<u64> {
    session.document().walk().filter(|node| node.kind == "vector.path").map(|node| node.id).collect()
}

/// The **payload** of a path, as the document holds it.
fn payload(session: &Session, id: u64) -> craftkit_sdk::serde_json::Value {
    session.document().node(id).expect("the path is there").data.clone()
}

/// A path may be **duplicated**, and the copy is a path of its own.
#[test]
fn a_path_may_be_duplicated() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let outcome =
        session.execute("vector.path.duplicate", &json!({ "path": path })).expect("the path is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let paths = paths(&session);
    assert_eq!(paths.len(), 2, "there are two paths now: {paths:?}");
    assert!(paths.contains(&copy), "and the copy is one of them");
    assert_ne!(copy, path, "and the copy is not the path it was made from");
}

/// The copy is the **same shape with the same paint**.
#[test]
fn the_copy_is_the_same_shape_with_the_same_paint() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.path.fill", &json!({ "path": path, "colour": "#ff0000" }))
        .expect("the path is filled");
    let outcome =
        session.execute("vector.path.duplicate", &json!({ "path": path })).expect("the path is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let one = payload(&session, path);
    let two = payload(&session, copy);
    assert_eq!(one["path"], two["path"], "the shape is the same: {one} {two}");
    assert_eq!(one["fill"], two["fill"], "and the paint is the same");
}

/// Changing the copy does not change the path it was made from.
#[test]
fn changing_the_copy_does_not_change_the_original() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let outcome =
        session.execute("vector.path.duplicate", &json!({ "path": path })).expect("the path is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let before = payload(&session, path);
    session
        .execute("vector.path.duplicate", &json!({ "path": copy, "dx": 5.0, "dy": 5.0 }))
        .expect("the copy is moved");
    let after = payload(&session, path);
    assert_eq!(before["path"], after["path"], "the original is where it was");
    assert_eq!(before["transform"], after["transform"], "and it is put where it was");
}

/// The copy is **moved** by the offset it is given.
#[test]
fn the_copy_is_moved_by_the_offset() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let outcome = session
        .execute("vector.path.duplicate", &json!({ "path": path, "dx": 20.0, "dy": 5.0 }))
        .expect("the path is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the copy has an id");
    let node = session.document().node(copy).expect("the copy is there");
    let rect = node.rect.expect("the copy has a place");
    assert!((rect.x - 20.0).abs() < 0.001, "the copy is moved across: {rect:?}");
    assert!((rect.y - 5.0).abs() < 0.001, "and down: {rect:?}");
}

/// A path that is **not a path** is refused.
#[test]
fn a_path_that_is_not_a_path_is_refused() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let failure = session
        .execute("vector.path.duplicate", &json!({ "path": path + 100 }))
        .expect_err("the command is refused");
    let message = failure.to_string();
    assert!(message.contains("there is no node"), "the error says why: {message}");
}
