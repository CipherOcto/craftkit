//! The **pathfinder** over a whole selection.
//!
//! The pathfinder takes the paths that are named, or the whole
//! selection, and it makes one path out of them.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, FormatValue, Session};

use craftkit_vector_geom as geom;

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

/// The **area** of a path, as the geometry says it.
fn area_of(session: &Session, id: u64) -> f64 {
    let node = session.document().node(id).expect("the path is there");
    let path = node.data.get("path").expect("the path has a path");
    let path = craftkit_sdk::Path::from_json(path).expect("the path is a path");
    geom::area(&path)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: craftkit_sdk::serde_json::Value) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// The pathfinder over a **selection of three paths** makes one path.
#[test]
fn the_pathfinder_over_a_selection_makes_one_path() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 5.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 10.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.unite", &json!({})).expect("the paths are united");
    let paths = paths(&session);
    assert_eq!(paths.len(), 1, "the paths are one now: {paths:?}");
    // Three squares in a row: they make one that is twenty wide.
    assert!((area_of(&session, paths[0]) - 200.0).abs() < 0.001, "and they are all of it");
}

/// **Two paths** still work: naming them is naming a selection of two.
#[test]
fn two_paths_still_work() {
    let mut session = session();
    let first = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let second = rectangle(&mut session, 5.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.path.unite", &json!({ "first": first, "second": second }))
        .expect("the paths are united");
    let paths = paths(&session);
    assert_eq!(paths.len(), 1, "the paths are one now: {paths:?}");
    assert_eq!(paths[0], first, "and the first path is the one that is left");
    assert!((area_of(&session, first) - 150.0).abs() < 0.001, "and it is both of them");
}

/// A **selection of one path** is refused.
#[test]
fn a_selection_of_one_path_is_refused() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the path is selected");
    let message = error(&mut session, "vector.path.unite", json!({}));
    assert!(message.contains("nothing selected"), "the error says why: {message}");
}

/// The **intersect** over a selection keeps what all of them cover.
#[test]
fn the_intersect_over_a_selection_keeps_what_all_of_them_cover() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 5.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 8.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.intersect", &json!({})).expect("the paths are intersected");
    let paths = paths(&session);
    assert_eq!(paths.len(), 1, "the paths are one now: {paths:?}");
    assert!((area_of(&session, paths[0]) - 20.0).abs() < 0.001, "and it is what all of them cover");
}

/// The **exclude** over a selection keeps what an odd number of them
/// cover.
#[test]
fn the_exclude_over_a_selection_keeps_what_an_odd_number_cover() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 5.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.exclude", &json!({})).expect("the paths are excluded");
    let paths = paths(&session);
    assert_eq!(paths.len(), 1, "the paths are one now: {paths:?}");
    // The overlap is taken away and the two ends are kept.
    assert!((area_of(&session, paths[0]) - 100.0).abs() < 0.001, "and it is what they do not share");
}

/// The **subtract** over a selection takes the paths in front away.
#[test]
fn the_subtract_over_a_selection_takes_the_front_away() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 20.0, 10.0);
    rectangle(&mut session, 5.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    session.execute("vector.path.subtract", &json!({})).expect("the front is taken away");
    let paths = paths(&session);
    assert_eq!(paths.len(), 1, "the paths are one now: {paths:?}");
    assert!((area_of(&session, paths[0]) - 100.0).abs() < 0.001, "and the back is what is left");
}

/// Paths that do **not meet** have nothing to keep.
#[test]
fn paths_that_do_not_meet_are_refused() {
    let mut session = session();
    rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    rectangle(&mut session, 50.0, 0.0, 10.0, 10.0);
    session.execute("select.all", &json!({})).expect("the paths are selected");
    let message = error(&mut session, "vector.path.intersect", json!({}));
    assert!(message.contains("do not meet"), "the error says why: {message}");
}
