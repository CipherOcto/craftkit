//! The **gradient mesh**: a gradient that is a node of its own.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

use craftkit_plugin_vector::{MAX_MESH_ROWS, Mesh};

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

/// A **shape** with a gradient across it: a rectangle filled with a
/// gradient from black to white.
fn a_shape(session: &mut Session) -> u64 {
    let read = session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 }))
        .expect("the rectangle is added");
    let id = read.data["id"].as_u64().expect("the rectangle has an id");
    session
        .execute(
            "vector.path.gradient",
            &json!({
                "path": id,
                "kind": "linear",
                "from": { "x": 0.0, "y": 0.0 },
                "to": { "x": 100.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.0, "colour": "#000000" },
                    { "offset": 1.0, "colour": "#ffffff" }
                ]
            }),
        )
        .expect("the gradient is set");
    id
}

/// The **mesh** a shape was filled with, and its id.
fn the_mesh(session: &mut Session, shape: u64) -> (u64, craftkit_sdk::serde_json::Value) {
    let read = session
        .execute("vector.fill.gradientmesh", &json!({ "path": shape }))
        .expect("the shape is filled with a mesh");
    let data = read.data.clone();
    let id = data["id"].as_u64().expect("the mesh has an id");
    let node = session.document().node(id).expect("the mesh is there");
    (id, node.data.clone())
}

/// A shape is filled with a **mesh**, and the mesh is a node of its own.
#[test]
fn a_shape_is_filled_with_a_mesh() {
    let mut session = session();
    let shape = a_shape(&mut session);
    let (id, data) = the_mesh(&mut session, shape);
    let node = session.document().node(id).expect("the mesh is there");
    assert_eq!(node.kind, "vector.mesh", "the mesh is a node of its own");
    // The mesh is in the **shape's place**.
    let shape_node = session.document().node(shape).expect("the shape is there");
    assert_eq!(node.rect, shape_node.rect, "and it is where the shape was");
    assert_eq!(data["rows"], json!(4), "the mesh has four rows: {data}");
    assert_eq!(data["cols"], json!(4), "and four columns: {data}");
    let colours = data["colours"].as_array().expect("the mesh has colours");
    assert_eq!(colours.len(), 16, "and sixteen points: {data}");
}

/// The gradient is put down **on the grid**: the points of the mesh take
/// the gradient's colour where they stand.
#[test]
fn the_gradient_is_put_down_on_the_grid() {
    let mut session = session();
    let shape = a_shape(&mut session);
    let (_, data) = the_mesh(&mut session, shape);
    let colours = data["colours"].as_array().expect("the mesh has colours");
    assert_eq!(colours.len(), 16, "one colour a point: {data}");
    // The **first** point is at the start of the gradient and the
    // **last** is at its end: the gradient runs from black to white.
    let first = &colours[0]["r"];
    let last = &colours[15]["r"];
    assert_eq!(first, &json!(0.0), "the first point is black: {data}");
    assert_eq!(last, &json!(1.0), "and the last is white: {data}");
}

/// The colour **between** the points is mixed from the four points that
/// surround it, and it is mixed again every time it is drawn.
#[test]
fn the_colour_between_the_points_is_mixed() {
    let mesh = Mesh {
        rows: 2,
        cols: 2,
        colours: vec![
            craftkit_sdk::Colour::BLACK,
            craftkit_sdk::Colour::WHITE,
            craftkit_sdk::Colour::WHITE,
            craftkit_sdk::Colour::BLACK,
        ],
    };
    let middle = mesh.colour_between(0.5, 0.5);
    assert!((middle.0[0] - 0.5).abs() < 0.001, "the middle is the mix: {middle:?}");
    let corner = mesh.colour_between(0.0, 0.0);
    assert_eq!(corner, craftkit_sdk::Colour::BLACK, "and a corner is its own point");
}

/// A mesh with fewer than **two rows** is refused.
#[test]
fn a_mesh_with_one_row_is_refused() {
    let mut session = session();
    let shape = a_shape(&mut session);
    let refused = session.execute("vector.fill.gradientmesh", &json!({ "path": shape, "rows": 1 }));
    let message = match refused {
        Ok(_) => panic!("a mesh of one row is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("rows"), "the refusal says why: {message}");
}

/// A mesh with fewer than **two columns** is refused.
#[test]
fn a_mesh_with_one_column_is_refused() {
    let mut session = session();
    let shape = a_shape(&mut session);
    let refused = session.execute("vector.fill.gradientmesh", &json!({ "path": shape, "cols": 1 }));
    let message = match refused {
        Ok(_) => panic!("a mesh of one column is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("columns"), "the refusal says why: {message}");
}

/// A mesh with more rows than the battery's **bound** is refused: a grid
/// of a million points is a million points to mix and to draw.
#[test]
fn a_mesh_over_the_bound_is_refused() {
    let mut session = session();
    let shape = a_shape(&mut session);
    let too_many = (MAX_MESH_ROWS + 1) as f64;
    let refused = session.execute("vector.fill.gradientmesh", &json!({ "path": shape, "rows": too_many }));
    let message = match refused {
        Ok(_) => panic!("a mesh over the bound is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains(&MAX_MESH_ROWS.to_string()), "the refusal names the bound: {message}");
}

/// A shape with **no place** is refused: a mesh is somewhere.
#[test]
fn a_shape_with_no_place_is_refused() {
    let mut session = session();
    // A **symbol** is a node with no place: it is art that is not on
    // the canvas.
    let read = session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
    let path = read.data["id"].as_u64().expect("the rectangle has an id");
    let read = session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "a symbol" }))
        .expect("the symbol is defined");
    let symbol = read.data["id"].as_u64().expect("the symbol has an id");
    let refused = session.execute("vector.fill.gradientmesh", &json!({ "path": symbol }));
    let message = match refused {
        Ok(_) => panic!("a shape with no place is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no place"), "the refusal says why: {message}");
}
