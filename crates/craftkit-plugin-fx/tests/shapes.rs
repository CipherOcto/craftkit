//! The **content** of a shape layer.
//!
//! A shape layer is a layer whose content is a path.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_fx::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the fx battery.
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

/// A **composition** with a **layer** in it, and the layer's id.
fn a_layer(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 100, "height": 100, "duration": 10 }))
        .expect("the composition is added");
    let comp = outcome.data["id"].as_u64().expect("the composition has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    (comp, layer)
}

/// The value at a path on a layer.
fn at(session: &mut Session, layer: u64, path: &str) -> Option<craftkit_sdk::serde_json::Value> {
    let outcome = session
        .execute("fx.prop.get", &json!({ "layer": layer, "path": path }))
        .expect("the property is read");
    let value = outcome.data["value"].clone();
    if value.is_null() { None } else { Some(value) }
}

/// The shape layer **holds the path it was given**.
#[test]
fn the_shape_layer_holds_the_path_it_was_given() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute(
            "fx.layer.shape",
            &json!({ "layer": layer, "vertices": [[0, 0], [10, 0], [10, 10]], "closed": true }),
        )
        .expect("the shape is put on the layer");
    assert_eq!(
        at(&mut session, layer, "contents/path/vertices"),
        Some(json!([[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]])),
        "the path is the one it was given"
    );
    assert_eq!(at(&mut session, layer, "contents/path/closed"), Some(json!(true)), "and it is closed");
}

/// The path of a shape is a group in the layer's property tree, so
/// every point of it is addressable.
#[test]
fn a_point_of_the_shape_is_addressable() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.shape", &json!({ "layer": layer, "vertices": [[0, 0], [10, 0], [10, 10]] }))
        .expect("the shape is put on the layer");
    assert_eq!(
        at(&mut session, layer, "contents/path/vertices/#2"),
        Some(json!([10.0, 0.0])),
        "the second point"
    );
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "contents/path/vertices/#2", "value": [12, 0] }),
        )
        .expect("the point is moved");
    assert_eq!(at(&mut session, layer, "contents/path/vertices/#2"), Some(json!([12, 0])), "and it moved");
}

/// A path of **no** vertices is refused: a shape is made of vertices.
#[test]
fn a_path_of_no_vertices_is_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.shape", &json!({ "layer": layer, "vertices": [] }))
        .expect_err("the shape is refused");
    assert!(error.to_string().contains("made of none"), "the error says so: {error}");
}

/// Vertices that are **not points** are refused.
#[test]
fn vertices_that_are_not_points_are_refused() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.shape", &json!({ "layer": layer, "vertices": [[0, 0], [10]] }))
        .expect_err("the shape is refused");
    assert!(error.to_string().contains("two numbers"), "the error says so: {error}");
}

/// A node that is **not a layer** is refused.
#[test]
fn a_node_that_is_not_a_layer_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.shape", &json!({ "layer": comp, "vertices": [[0, 0]] }))
        .expect_err("the shape is refused");
    assert!(error.to_string().contains("not a layer"), "the error says so: {error}");
}
