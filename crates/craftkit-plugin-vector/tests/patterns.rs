//! The **pattern**: a fill that names another object.

use craftkit_sdk::document::RecordingCanvas;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

use craftkit_plugin_vector::MAX_PATTERN_TILES;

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

/// A shape is filled with a **pattern**, and the pattern names the tile.
#[test]
fn a_shape_is_filled_with_a_pattern() {
    let mut session = session();
    let tile = a_rectangle(&mut session, 50.0, 50.0);
    let shape = a_rectangle(&mut session, 100.0, 100.0);
    let read = session
        .execute("vector.fill.pattern", &json!({ "path": shape, "tile": tile }))
        .expect("the shape is filled with a pattern");
    assert_eq!(read.data["tiles"], json!(4), "the shape needs four tiles: {read:?}");
    let node = session.document().node(shape).expect("the shape is there");
    let pattern = node.data.get("pattern").expect("the shape has a pattern");
    assert_eq!(pattern["tile"], json!(tile), "the pattern names the tile: {pattern}");
    // The tile's **art** is not copied into the fill: only the id is.
    assert!(pattern.get("path").is_none(), "and nothing else is: {pattern}");
}

/// The tiles are **drawn**: the tile is drawn again and again across
/// the shape's place.
#[test]
fn the_tiles_are_drawn() {
    let mut session = session();
    let tile = a_rectangle(&mut session, 50.0, 50.0);
    let shape = a_rectangle(&mut session, 100.0, 100.0);
    session
        .execute("vector.fill.pattern", &json!({ "path": shape, "tile": tile }))
        .expect("the shape is filled with a pattern");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    let paths = canvas.drawn.iter().filter(|drawn| drawn.starts_with("path")).count();
    // The **tile** is drawn once for itself, and four times for the
    // pattern.
    assert_eq!(paths, 5, "the tile is drawn four times over: {:?}", canvas.drawn);
}

/// A tile that is **not on the canvas** is refused.
#[test]
fn a_tile_that_is_not_there_is_refused() {
    let mut session = session();
    let shape = a_rectangle(&mut session, 100.0, 100.0);
    let refused = session.execute("vector.fill.pattern", &json!({ "path": shape, "tile": 9999 }));
    let message = match refused {
        Ok(_) => panic!("a tile that is not there is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("to tile with"), "the refusal says why: {message}");
}

/// A shape that would need more tiles than the **bound** is refused.
#[test]
fn a_shape_over_the_tile_bound_is_refused() {
    let mut session = session();
    let tile = a_rectangle(&mut session, 1.0, 1.0);
    let shape = a_rectangle(&mut session, 1000.0, 1000.0);
    let refused = session.execute("vector.fill.pattern", &json!({ "path": shape, "tile": tile }));
    let message = match refused {
        Ok(_) => panic!("a shape over the bound is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains(&MAX_PATTERN_TILES.to_string()), "the refusal names the bound: {message}");
}

/// A shape with **no place** is refused: there is nowhere to put the
/// tiles.
#[test]
fn a_shape_with_no_place_is_refused() {
    let mut session = session();
    let tile = a_rectangle(&mut session, 50.0, 50.0);
    // A **symbol** is a node with no place: it is art that is not on
    // the canvas.
    let read = session
        .execute("vector.symbol.define", &json!({ "path": tile, "name": "a symbol" }))
        .expect("the symbol is defined");
    let symbol = read.data["id"].as_u64().expect("the symbol has an id");
    let refused = session.execute("vector.fill.pattern", &json!({ "path": symbol, "tile": tile }));
    let message = match refused {
        Ok(_) => panic!("a shape with no place is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no place"), "the refusal says why: {message}");
}
