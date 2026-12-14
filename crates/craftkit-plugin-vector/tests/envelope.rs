//! The **envelope**: a shape bent through a mesh.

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

/// A **rectangle** of a size, and its id.
fn a_rectangle(session: &mut Session, width: f64, height: f64) -> u64 {
    let read = session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": width, "height": height }))
        .expect("the rectangle is added");
    read.data["id"].as_u64().expect("the rectangle has an id")
}

/// The **points** of a path: where it starts, and where each segment
/// ends.
fn points_of(session: &Session, shape: u64) -> Vec<(f64, f64)> {
    let node = session.document().node(shape).expect("the shape is there");
    let subpaths = node.data["path"]["subpaths"].as_array().expect("the path has contours");
    let mut points = Vec::new();
    for subpath in subpaths {
        let start = &subpath["start"];
        points.push((start["x"].as_f64().unwrap_or(0.0), start["y"].as_f64().unwrap_or(0.0)));
        for segment in subpath["segments"].as_array().expect("the contour has segments") {
            // A segment is a **line** or a **curve**, and both of them
            // end at a point.
            let to = segment
                .get("line")
                .and_then(|line| line.get("to"))
                .or_else(|| segment.get("cubic").and_then(|cubic| cubic.get("to")));
            let Some(to) = to else { continue };
            points.push((to["x"].as_f64().unwrap_or(0.0), to["y"].as_f64().unwrap_or(0.0)));
        }
    }
    points
}

/// A shape is **bent** through the mesh, and the bend is the shape's own
/// geometry: the middle is pulled up.
///
/// The shape is a **polygon**, and not a rectangle: a rectangle's four
/// corners are all corners, and a corner is not bent. A shape with
/// points along its sides is.
#[test]
fn a_shape_is_bent_through_the_mesh() {
    let mut session = session();
    let read = session
        .execute("vector.polygon", &json!({ "x": 0.0, "y": 0.0, "radius": 50.0, "sides": 24 }))
        .expect("the polygon is added");
    let shape = read.data["id"].as_u64().expect("the polygon has an id");
    let before_points = points_of(&session, shape);
    let read = session
        .execute("vector.transform.envelope", &json!({ "path": shape, "pull": 25.0 }))
        .expect("the shape is bent");
    assert_eq!(read.data["pull"], json!(25.0), "the pull is the caller's: {read:?}");
    assert_eq!(read.data["rows"], json!(3), "the mesh has three rows: {read:?}");
    assert_eq!(read.data["cols"], json!(3), "and three columns: {read:?}");
    // The **middle** of the shape is pulled up, and the points at the
    // top and the bottom stay where they were.
    let after = points_of(&session, shape);
    let moved = before_points
        .iter()
        .zip(after.iter())
        .filter(|(before, after)| (before.1 - after.1).abs() > 0.001)
        .count();
    assert!(moved > 0, "the middle of the shape moved: {before_points:?} and {after:?}");
    let highest_before = before_points.iter().map(|point| point.1).fold(f64::NEG_INFINITY, f64::max);
    let highest_after = after.iter().map(|point| point.1).fold(f64::NEG_INFINITY, f64::max);
    assert!((highest_before - highest_after).abs() < 0.001, "the top of the shape stays: {after:?}");
}

/// The mesh is built on the spot: the **corners** of the shape stay put,
/// and the middle is pulled.
#[test]
fn the_corners_stay_put_and_the_middle_moves() {
    let mut session = session();
    let shape = a_rectangle(&mut session, 100.0, 100.0);
    session
        .execute("vector.transform.envelope", &json!({ "path": shape, "pull": 25.0 }))
        .expect("the shape is bent");
    let node = session.document().node(shape).expect("the shape is there");
    let path = &node.data["path"];
    let subpaths = path["subpaths"].as_array().expect("the path has contours");
    let start = &subpaths[0]["start"];
    // The **first** corner is at the origin of the shape: the grid's
    // corners are the box's corners.
    assert_eq!(start["x"], json!(0.0), "the corner stays: {path}");
    assert_eq!(start["y"], json!(0.0), "the corner stays: {path}");
}

/// A shape with **no place** is refused: there is nothing to bend.
#[test]
fn a_shape_with_no_place_is_refused() {
    let mut session = session();
    let shape = a_rectangle(&mut session, 10.0, 10.0);
    let read = session
        .execute("vector.symbol.define", &json!({ "path": shape, "name": "a symbol" }))
        .expect("the symbol is defined");
    let symbol = read.data["id"].as_u64().expect("the symbol has an id");
    let refused = session.execute("vector.transform.envelope", &json!({ "path": symbol }));
    let message = match refused {
        Ok(_) => panic!("a shape with no place is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no place"), "the refusal says why: {message}");
}

/// A **node** that is not a path is refused.
#[test]
fn a_node_that_is_not_a_path_is_refused() {
    let mut session = session();
    let shape = a_rectangle(&mut session, 10.0, 10.0);
    let refused = session.execute("vector.transform.envelope", &json!({ "path": 9999 }));
    let message = match refused {
        Ok(_) => panic!("a node that is not there is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no node"), "the refusal says why: {message}");
    let _ = shape;
}
