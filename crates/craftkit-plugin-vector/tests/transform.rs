//! The **transform** of a path: where the path is put.
//!
//! A path is drawn once and placed somewhere: the six numbers of a
//! matrix say where. The path in the payload is the path as it was
//! drawn, and the transform says where that path is.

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

/// A **rectangle** of ten by ten, and its id.
fn a_rectangle(session: &mut Session) -> u64 {
    session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
    session
        .document()
        .walk()
        .filter(|node| node.kind == "vector.path")
        .last()
        .map(|node| node.id)
        .expect("the rectangle is there")
}

/// The **node** of a path, as the document holds it.
fn node_of(session: &Session, id: u64) -> craftkit_sdk::serde_json::Value {
    session.document().node(id).expect("the path is there").data.clone()
}

/// The **box** of a path: where it is.
fn box_of(session: &Session, id: u64) -> craftkit_sdk::Rect {
    session.document().node(id).expect("the path is there").rect.expect("the path has a box")
}

/// A path may be **placed** with a transform, and the transform is
/// kept in the payload.
#[test]
fn a_path_may_be_placed() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    session
        .execute("vector.path.transform", &json!({ "path": id, "matrix": [2.0, 0.0, 0.0, 2.0, 10.0, 5.0] }))
        .expect("the path is placed");
    let node = node_of(&session, id);
    assert_eq!(node["transform"], json!([2.0, 0.0, 0.0, 2.0, 10.0, 5.0]), "the transform is kept");
}

/// The path is **drawn** where the transform says, and its box moves
/// with it.
#[test]
fn a_placed_path_is_where_the_transform_says() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    let before = box_of(&session, id);
    session
        .execute("vector.path.transform", &json!({ "path": id, "matrix": [1.0, 0.0, 0.0, 1.0, 100.0, 50.0] }))
        .expect("the path is placed");
    let after = box_of(&session, id);
    assert_eq!(after.x, before.x + 100.0, "the box moves across");
    assert_eq!(after.y, before.y + 50.0, "the box moves up");
}

/// A transform that is **not a transform** is refused by name, and so
/// is one that collapses the plane.
#[test]
fn a_transform_that_cannot_be_used_is_refused() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    let refused = session.execute("vector.path.transform", &json!({ "path": id, "matrix": [1.0, 0.0, 0.0] }));
    let message = match refused {
        Ok(_) => panic!("a transform of the wrong size is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("six"), "the refusal says why: {message}");
    let refused = session
        .execute("vector.path.transform", &json!({ "path": id, "matrix": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }));
    assert!(refused.is_err(), "a transform that cannot be undone is refused");
}

// ---------------------------------------------------------------------------
// The transform **about a point**.
// ---------------------------------------------------------------------------

/// A path is **turned** about a point, and the point is where it turns.
#[test]
fn a_path_is_turned_about_a_point() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    session
        .execute("vector.transform.rotate", &json!({ "path": id, "angle": 90.0, "cx": 0.0, "cy": 0.0 }))
        .expect("the path is turned");
    let after = box_of(&session, id);
    assert_eq!(after.x, -10.0, "the box turns to the left of the point");
    assert_eq!(after.y, 0.0, "the box keeps its place down");
    assert_eq!(after.w, 10.0, "the box is as wide as it was");
    assert_eq!(after.h, 10.0, "the box is as tall as it was");
}

/// The turn is **about the point given**, and not about the origin.
#[test]
fn the_turn_is_about_the_point_given() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    session
        .execute("vector.transform.rotate", &json!({ "path": id, "angle": 180.0, "cx": 5.0, "cy": 5.0 }))
        .expect("the path is turned");
    let after = box_of(&session, id);
    assert!(after.x.abs() < 0.001, "the box is where it was: {}", after.x);
    assert!(after.y.abs() < 0.001, "the box is where it was: {}", after.y);
    let node = node_of(&session, id);
    let matrix = node["transform"].as_array().expect("the transform is six numbers").clone();
    let numbers: Vec<f64> = matrix.iter().map(|number| number.as_f64().unwrap_or(f64::NAN)).collect();
    for (at, wanted) in [-1.0, 0.0, 0.0, -1.0, 10.0, 10.0].iter().enumerate() {
        assert!((numbers[at] - wanted).abs() < 0.001, "the half turn is kept: {numbers:?}");
    }
}

/// A path is **reflected** about a point: the half turn, and the art
/// is put the other side of the point.
#[test]
fn a_path_is_reflected_about_a_point() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    session
        .execute("vector.transform.reflect", &json!({ "path": id, "cx": 5.0, "cy": 5.0 }))
        .expect("the path is reflected");
    let node = node_of(&session, id);
    assert_eq!(
        node["transform"],
        json!([-1.0, 0.0, 0.0, -1.0, 10.0, 10.0]),
        "the reflection is the half turn about the point"
    );
}

/// A path is **sheared**: the art slides across as it goes down, and
/// the box is wider for it.
#[test]
fn a_path_is_sheared_about_a_point() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    session
        .execute("vector.transform.shear", &json!({ "path": id, "angle": 45.0, "cx": 0.0, "cy": 0.0 }))
        .expect("the path is sheared");
    let after = box_of(&session, id);
    assert!((after.x + 10.0).abs() < 0.001, "the top of the path slides to the left: {}", after.x);
    assert!((after.w - 20.0).abs() < 0.001, "the box is wider for the slant: {}", after.w);
    assert!((after.h - 10.0).abs() < 0.001, "the box is as tall as it was: {}", after.h);
}

/// The shear may slide the art along a **vertical** axis instead, and
/// then the horizontal edges are the ones that slant.
#[test]
fn a_shear_may_slide_along_a_vertical_axis() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    session
        .execute(
            "vector.transform.shear",
            &json!({ "path": id, "angle": 45.0, "axis": "vertical", "cx": 0.0, "cy": 0.0 }),
        )
        .expect("the path is sheared");
    let after = box_of(&session, id);
    assert_eq!(after.x, 0.0, "the box keeps its place across");
    assert_eq!(after.y, 0.0, "the box keeps its place down");
    assert_eq!(after.w, 10.0, "the box is as wide as it was");
    assert_eq!(after.h, 20.0, "the box is taller for the slant");
}

/// A shear of **ninety degrees** has no slant — the edge lands on the
/// axis — and it is **refused** rather than made into something else.
#[test]
fn a_shear_of_ninety_degrees_is_refused() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    let refused = session
        .execute("vector.transform.shear", &json!({ "path": id, "angle": 90.0, "cx": 0.0, "cy": 0.0 }));
    let message = match refused {
        Ok(_) => panic!("a shear of ninety degrees is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no shear"), "the refusal says why: {message}");
}

/// A shear angle **out of range** is refused, and so is an axis that is
/// not one of the tree's.
#[test]
fn a_shear_out_of_range_or_on_a_strange_axis_is_refused() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    let refused = session
        .execute("vector.transform.shear", &json!({ "path": id, "angle": 400.0, "cx": 0.0, "cy": 0.0 }));
    let message = match refused {
        Ok(_) => panic!("a shear angle out of range is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("-359"), "the refusal says the range: {message}");
    let refused = session.execute(
        "vector.transform.shear",
        &json!({ "path": id, "angle": 45.0, "axis": "diagonal", "cx": 0.0, "cy": 0.0 }),
    );
    let message = match refused {
        Ok(_) => panic!("an axis that is not one of the tree's is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("diagonal"), "the refusal says the name: {message}");
}

/// A point that is **not a place** is refused: the transform would have
/// nowhere to happen.
#[test]
fn a_point_that_is_not_a_place_is_refused() {
    let mut session = session();
    let id = a_rectangle(&mut session);
    let refused = session
        .execute("vector.transform.rotate", &json!({ "path": id, "angle": 45.0, "cx": "here", "cy": 0.0 }));
    assert!(refused.is_err(), "a point that is not a number is refused");
}

/// A **mask** is not a path: the transform commands do not touch it.
#[test]
fn a_mask_is_not_reflected() {
    let mut session = session();
    let mask = a_rectangle(&mut session);
    let art = a_rectangle(&mut session);
    session.execute("vector.mask.clip", &json!({ "mask": mask, "target": art })).expect("the path is a mask");
    let refused = session.execute("vector.transform.reflect", &json!({ "path": mask, "cx": 0.0, "cy": 0.0 }));
    assert!(refused.is_err(), "a mask is not a path and is not turned");
}
