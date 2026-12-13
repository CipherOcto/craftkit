//! The **align** of objects to one another.
//!
//! The objects of a selection are lined up on the key object's line, and
//! the key object is the first of the selection.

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

/// The **place** of a path.
fn place(session: &Session, id: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(id).expect("the path is there");
    let rect = node.rect.expect("the path has a place");
    (rect.x, rect.y, rect.w, rect.h)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: craftkit_sdk::serde_json::Value) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// Two objects may be lined up on each other's **left edge**.
#[test]
fn two_objects_may_be_lined_up_on_the_left_edge() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.align.objects", &json!({ "align": "left" })).expect("the paths are aligned");
    let (x, _, _, _) = place(&session, second);
    let (key_x, _, _, _) = place(&session, first);
    assert!((x - key_x).abs() < 0.001, "the left edges are level: {x} and {key_x}");
}

/// The **key** — the first of the selection — stays put.
#[test]
fn the_key_object_stays_put() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.align.objects", &json!({ "align": "left" })).expect("the paths are aligned");
    let (x, y, _, _) = place(&session, first);
    assert!((x - 0.0).abs() < 0.001, "the key is where it was: {x}");
    assert!((y - 0.0).abs() < 0.001, "and it has not moved down: {y}");
}

/// The **centres** may be lined up.
#[test]
fn the_centres_may_be_lined_up() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 20.0);
    let second = rectangle(&mut session, 40.0, 30.0, 30.0, 20.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.align.objects", &json!({ "align": "centre" })).expect("the paths are aligned");
    let (x, _, w, _) = place(&session, second);
    let (key_x, _, key_w, _) = place(&session, first);
    assert!((x + w / 2.0 - (key_x + key_w / 2.0)).abs() < 0.001, "the centres are level");
}

/// The **selection's** own line is the common box of the set.
#[test]
fn the_selection_line_is_the_common_box() {
    let mut session = session();
    let first = rectangle(&mut session, 10.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session
        .execute("vector.align.objects", &json!({ "align": "left", "line": "selection" }))
        .expect("the paths are aligned");
    let (x, _, _, _) = place(&session, second);
    let (key_x, _, _, _) = place(&session, first);
    assert!((x - key_x).abs() < 0.001, "the left edges are on the common box: {x} and {key_x}");
}

/// An alignment that is **not one** is refused by name.
#[test]
fn an_alignment_that_is_not_one_is_refused() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 40.0, 30.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message = error(&mut session, "vector.align.objects", json!({ "align": "sideways" }));
    assert!(message.contains("sideways"), "the error names it: {message}");
}

/// One path has **nothing** to be lined up with.
#[test]
fn one_path_has_nothing_to_be_lined_up_with() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the path is selected");
    let message = error(&mut session, "vector.align.objects", json!({ "align": "left" }));
    assert!(message.contains("nothing to align"), "the error says why: {message}");
}
