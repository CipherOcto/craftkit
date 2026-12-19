//! The **layer's own facts**: its name, its colour, its copies and which
//! one is active.
//!
//! A layer's name and colour are read back as they were set; a duplicated
//! layer holds copies of the items that were on it; setting a second
//! active layer makes it the active one and the other is not; and a layer
//! that is not in the document is refused.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked
/// into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_layout::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the layout battery.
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

/// A document with a spread and two layers.
fn a_document(session: &mut Session) -> (u64, u64, Vec<u64>) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    let mut layers = Vec::new();
    for name in ["the first layer", "the second layer"] {
        let outcome = session
            .execute("layout.layer.add", &json!({ "document": document, "name": name }))
            .expect("the layer is added");
        layers.push(outcome.data["id"].as_u64().expect("the layer has an id"));
    }
    (document, spread, layers)
}

/// Add an item to a spread and put it on a layer.
fn an_item_on(session: &mut Session, spread: u64, layer: u64, name: &str) -> u64 {
    let outcome = session
        .execute("layout.item.add", &json!({ "spread": spread, "name": name }))
        .expect("the item is added");
    let item = outcome.data["id"].as_u64().expect("the item has an id");
    session
        .execute("layout.item.layer", &json!({ "item": item, "layer": layer }))
        .expect("the item is on the layer");
    item
}

/// What the layer's kind **evaluates** to.
fn evaluated(session: &Session, layer: u64) -> craftkit_sdk::serde_json::Value {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == layer).expect("the layer is evaluated").value.clone()
}

/// The **active** layer among a document's layers, as the kinds report it.
fn active_layers(session: &Session, layers: &[u64]) -> Vec<u64> {
    layers
        .iter()
        .copied()
        .filter(|layer| evaluated(session, *layer)["active"].as_bool() == Some(true))
        .collect()
}

/// The network of **items on a layer**: the edges that say so.
fn items_on(session: &Session, layer: u64) -> Vec<u64> {
    session
        .document()
        .relations
        .iter()
        .filter(|relation| relation.kind == craftkit_sdk::layer::ON_LAYER && relation.to == layer)
        .map(|relation| relation.from)
        .collect()
}

/// The layer's **name and colour** are read back as they were set.
#[test]
fn the_name_and_colour_are_read_back_as_they_were_set() {
    let mut session = session();
    let (document, _spread, layers) = a_document(&mut session);
    let outcome = session
        .execute("layout.layer.set", &json!({ "layer": layers[0], "name": "renamed", "color": "#3366cc" }))
        .expect("the layer is set");
    assert_eq!(outcome.data["name"], json!("renamed"));
    assert_eq!(outcome.data["color"], json!("#3366cc"));
    let node = session.document().node(layers[0]).expect("the layer is there");
    assert_eq!(node.name, "renamed", "the node's name is the name that was set");
    assert_eq!(node.data["color"], json!("#3366cc"), "and its colour");
    let value = evaluated(&session, layers[0]);
    assert_eq!(value["name"], json!("renamed"), "the layer reports the name: {value}");
    assert_eq!(value["color"], json!("#3366cc"), "and the colour");
    // A fact that is not said keeps what it had.
    session
        .execute("layout.layer.set", &json!({ "layer": layers[0], "color": "red" }))
        .expect("the colour is set");
    let node = session.document().node(layers[0]).expect("the layer is there");
    assert_eq!(node.name, "renamed", "the name is kept");
    // A name held by another layer is refused, and so is an empty one.
    let error = session
        .execute("layout.layer.set", &json!({ "layer": layers[0], "name": "the second layer" }))
        .expect_err("that name is taken");
    assert!(error.to_string().contains("already there"), "the refusal says why: {error}");
    let error = session
        .execute("layout.layer.set", &json!({ "layer": layers[0], "name": "  " }))
        .expect_err("a layer has a name");
    assert!(error.to_string().contains("a layer has a name"), "the refusal says why: {error}");
    // The document id is not a layer.
    let error = session
        .execute("layout.layer.set", &json!({ "layer": document, "name": "x" }))
        .expect_err("a document is not a layer");
    assert!(error.to_string().contains("not a layer"), "the refusal says why: {error}");
}

/// A **duplicated** layer holds copies of the items that were on it.
#[test]
fn a_duplicated_layer_holds_copies_of_the_items_that_were_on_it() {
    let mut session = session();
    let (document, spread, layers) = a_document(&mut session);
    let item = an_item_on(&mut session, spread, layers[0], "the item");
    let outcome = session
        .execute("layout.layer.duplicate", &json!({ "layer": layers[0] }))
        .expect("the layer is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the answer names the copy");
    assert_eq!(outcome.data["name"], json!("the first layer (copy)"));
    assert_ne!(copy, layers[0], "the copy is a node of its own");
    assert_eq!(session.document().parent_of(copy), Some(Some(document)), "the copy is in the document");
    let copies: Vec<u64> = outcome.data["items"]
        .as_array()
        .expect("the answer lists the items")
        .iter()
        .filter_map(|id| id.as_u64())
        .collect();
    assert_eq!(copies.len(), 1, "the copy holds the item that was on the layer");
    assert_ne!(copies[0], item, "the item of the copy is a copy");
    assert_eq!(items_on(&session, layers[0]), vec![item], "the original keeps its item");
    assert_eq!(items_on(&session, copy), vec![copies[0]], "and the copy's item is on the copy");
    // Editing the copy's item leaves the original alone.
    session
        .execute("layout.item.opacity", &json!({ "item": copies[0], "opacity": 25 }))
        .expect("the copy's item is edited");
    let original = session.document().node(item).expect("the original item is there");
    let edited = session.document().node(copies[0]).expect("the copy is there");
    assert_ne!(
        original.data.get("opacity"),
        edited.data.get("opacity"),
        "the copy was edited and the original was not"
    );
}

/// Setting a **second active layer** makes it the active one, and the
/// other is not.
#[test]
fn a_second_active_layer_replaces_the_first() {
    let mut session = session();
    let (_document, _spread, layers) = a_document(&mut session);
    assert!(active_layers(&session, &layers).is_empty(), "no layer is active to begin with");
    session
        .execute("layout.layer.active", &json!({ "layer": layers[0] }))
        .expect("the first layer is active");
    assert_eq!(active_layers(&session, &layers), vec![layers[0]], "the first layer is the active one");
    session
        .execute("layout.layer.active", &json!({ "layer": layers[1] }))
        .expect("the second layer is active");
    assert_eq!(active_layers(&session, &layers), vec![layers[1]], "the second layer is the active one now");
    let first = session.document().node(layers[0]).expect("the first layer is there");
    assert_eq!(first.data["active"], json!(false), "the first layer is not active");
}

/// A layer that is **not in the document** is refused.
#[test]
fn a_layer_that_is_not_in_the_document_is_refused() {
    let mut session = session();
    let (_document, _spread, _layers) = a_document(&mut session);
    for (command, params) in [
        ("layout.layer.set", json!({ "layer": 999_999, "name": "x" })),
        ("layout.layer.duplicate", json!({ "layer": 999_999 })),
        ("layout.layer.active", json!({ "layer": 999_999 })),
    ] {
        let error = session.execute(command, &params).expect_err("there is no such layer");
        assert!(error.to_string().contains("there is no layer"), "the refusal says why: {error}");
    }
    let error = session
        .execute("layout.layer.active", &json!({ "layer": 999_999 }))
        .expect_err("there is no such layer");
    assert!(error.to_string().contains("999999"), "the refusal names the layer: {error}");
}
