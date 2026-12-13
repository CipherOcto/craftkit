//! The **symbol**: a reusable instance, and the instance is what is on
//! the canvas.
//!
//! A symbol is art that is not on the canvas, and a node that is. The
//! tests say which is which.

use craftkit_sdk::document::RecordingCanvas;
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
    session.document().node(id).expect("the node is there").data.clone()
}

/// The **id** of the instance of a symbol, if it is there.
fn the_instance(session: &Session) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.kind == "vector.symbol.instance")
        .map(|node| node.id)
        .expect("the instance is there")
}

/// A path becomes a **symbol**: it is named, it is of the kind
/// `vector.symbol`, and it has no place — it is not on the canvas.
#[test]
fn a_path_becomes_a_symbol() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    let node = session.document().node(path).expect("the symbol is there");
    assert_eq!(node.kind, "vector.symbol", "the path became the definition");
    assert_eq!(node.name, "Mark", "and it is named");
    assert!(node.rect.is_none(), "and it has no place: it is not on the canvas");
}

/// The **definition** is not drawn: what is on the canvas is the
/// instance.
#[test]
fn the_definition_is_not_drawn() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    assert!(canvas.drawn.is_empty(), "a symbol is not on the canvas: {:?}", canvas.drawn);
}

/// An **instance** is drawn, and it shows the art of the symbol.
#[test]
fn an_instance_is_drawn() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 50.0, "y": 50.0 }))
        .expect("the instance is placed");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 1, "the instance is drawn: {:?}", canvas.drawn);
    assert!(canvas.drawn[0].starts_with("path("), "and it is the art of the symbol: {:?}", canvas.drawn);
}

/// The instance **refers** to the symbol: it carries no copy of the art.
#[test]
fn the_instance_carries_no_copy_of_the_art() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 50.0, "y": 50.0 }))
        .expect("the instance is placed");
    let data = node_of(&session, the_instance(&session));
    assert_eq!(data["symbol"], json!("Mark"), "the instance names the symbol");
    assert!(data.get("path").is_none(), "and it carries no copy of the art: {data}");
}

/// The art is **where the instance says**: its centre is the point that
/// was named.
#[test]
fn the_art_is_where_the_instance_says() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 50.0, "y": 50.0 }))
        .expect("the instance is placed");
    let id = the_instance(&session);
    let node = session.document().node(id).expect("the instance is there");
    let place = session.place_of(node).expect("the instance is somewhere");
    assert!((place.x - 45.0).abs() < 0.001, "the art is centred across: {}", place.x);
    assert!((place.y - 45.0).abs() < 0.001, "and down: {}", place.y);
    assert!((place.w - 10.0).abs() < 0.001, "and it is as wide as the art: {}", place.w);
}

/// A symbol is **reusable**: two instances of one symbol, in two
/// places.
#[test]
fn a_symbol_is_reusable() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 50.0, "y": 50.0 }))
        .expect("the first instance is placed");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 100.0, "y": 50.0 }))
        .expect("the second instance is placed");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 2, "both instances are drawn: {:?}", canvas.drawn);
    let read = session.execute("vector.symbol.list", &json!({})).expect("the symbols are read");
    let data = read.data.clone();
    let symbols = data["symbols"].as_array().expect("the symbols are a list");
    assert_eq!(symbols.len(), 1, "and there is one symbol");
    assert_eq!(symbols[0]["instances"], json!(2), "with two instances of it");
}

/// The art belongs to the **symbol**, so a change to the symbol is a
/// change to every instance of it.
#[test]
fn changing_the_symbol_changes_every_instance() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 50.0, "y": 50.0 }))
        .expect("the instance is placed");
    let id = the_instance(&session);
    // The **symbol's** own art is moved, and the instance follows: the
    // art is looked up, and not copied.
    session
        .execute("vector.path.transform", &json!({ "path": path, "matrix": [1.0, 0.0, 0.0, 1.0, 10.0, 0.0] }))
        .expect("the symbol's art is moved");
    let node = session.document().node(id).expect("the instance is there");
    let place = session.place_of(node).expect("the instance is somewhere");
    assert!((place.x - 55.0).abs() < 0.001, "the instance followed the art: {}", place.x);
}

/// A symbol that is **not there** is refused by name, and so is a name
/// that is **already taken**.
#[test]
fn a_symbol_that_is_not_there_is_refused() {
    let mut session = session();
    let refused = session.execute("vector.symbol.instance", &json!({ "symbol": "Nope", "x": 0.0, "y": 0.0 }));
    let message = match refused {
        Ok(_) => panic!("a symbol that is not there is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("Nope"), "the refusal says the name: {message}");

    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    let other = a_rectangle(&mut session);
    let refused = session.execute("vector.symbol.define", &json!({ "path": other, "name": "Mark" }));
    let message = match refused {
        Ok(_) => panic!("a name that is taken is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("Mark"), "the refusal says the name: {message}");
}

/// The reader says what the document holds: the **symbols**, and the
/// **instances** of them.
#[test]
fn the_symbols_are_read() {
    let mut session = session();
    let path = a_rectangle(&mut session);
    session
        .execute("vector.symbol.define", &json!({ "path": path, "name": "Mark" }))
        .expect("the path is a symbol");
    session
        .execute("vector.symbol.instance", &json!({ "symbol": "Mark", "x": 50.0, "y": 50.0 }))
        .expect("the instance is placed");
    let read = session.execute("vector.symbol.list", &json!({})).expect("the symbols are read");
    let data = read.data.clone();
    let symbols = data["symbols"].as_array().expect("the symbols are a list");
    assert_eq!(symbols.len(), 1, "there is one symbol");
    assert_eq!(symbols[0]["name"], json!("Mark"), "and it is named");
    let instances = data["instances"].as_array().expect("the instances are a list");
    assert_eq!(instances.len(), 1, "and one instance");
    assert_eq!(instances[0]["symbol"], json!("Mark"), "of that symbol");
    assert_eq!(instances[0]["missing"], json!(false), "and it is not missing");
    let box_ = instances[0]["box"].as_object().expect("the instance has a box");
    assert!((box_["x"].as_f64().unwrap_or(0.0) - 45.0).abs() < 0.001, "and it is where it was put");
}
