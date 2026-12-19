//! The **swap** of an item's fill and stroke.
//!
//! The colour of the fill goes to the stroke and the colour of the stroke
//! goes to the fill; the weight of the stroke stays with the stroke. An
//! item with no stroke is refused rather than given one.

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

/// A **document** with a **spread** in it.
fn a_spread(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    (document, spread)
}

/// An **item** on a spread.
fn an_item(session: &mut Session, spread: u64) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": "the shape",
                "kind": "layout.item.graphic",
                "shape": "rectangle",
                "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 50.0 },
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// The **own paint** of an item, as the plan reports it.
fn own_paint_of(session: &Session, item: u64) -> craftkit_sdk::serde_json::Value {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == item).expect("the item is in the plan");
    entry.value.clone()
}

/// The fill and the stroke are exchanged, and the weight stays with the
/// stroke.
#[test]
fn the_fill_and_the_stroke_are_exchanged() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute("layout.item.fill", &json!({ "item": item, "colour": "#ff0000" }))
        .expect("the item is filled");
    session
        .execute("layout.item.stroke", &json!({ "item": item, "colour": "#0000ff", "weight": 3.0 }))
        .expect("the item is stroked");
    let outcome =
        session.execute("layout.item.paint.swap", &json!({ "item": item })).expect("the paint is swapped");
    assert_eq!(
        outcome.data["fill"]["colour"],
        json!([0.0, 0.0, 1.0, 1.0]),
        "the fill takes the stroke's colour"
    );
    assert_eq!(
        outcome.data["stroke"]["colour"],
        json!([1.0, 0.0, 0.0, 1.0]),
        "the stroke takes the fill's colour"
    );
    let paint = own_paint_of(&session, item);
    assert_eq!(paint["own_fill"]["colour"], json!([0.0, 0.0, 1.0, 1.0]));
    assert_eq!(paint["own_stroke"]["colour"], json!([1.0, 0.0, 0.0, 1.0]));
    assert_eq!(paint["own_stroke"]["weight"], json!(3.0), "the weight stays with the stroke");
}

/// An item with no stroke is refused rather than given one.
#[test]
fn an_item_with_no_stroke_is_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute("layout.item.fill", &json!({ "item": item, "colour": "#ff0000" }))
        .expect("the item is filled");
    let error = session
        .execute("layout.item.paint.swap", &json!({ "item": item }))
        .expect_err("the item has no stroke to swap");
    assert!(error.to_string().contains("has no stroke"), "the refusal says why: {error}");
    let paint = own_paint_of(&session, item);
    assert_eq!(paint["own_fill"]["colour"], json!([1.0, 0.0, 0.0, 1.0]), "the fill is kept");
    assert!(paint["own_stroke"].is_null(), "no stroke was given to the item");
    let bare = an_item(&mut session, spread);
    let error = session
        .execute("layout.item.paint.swap", &json!({ "item": bare }))
        .expect_err("a bare item has no stroke to swap");
    assert!(error.to_string().contains("has no stroke"), "the refusal says why: {error}");
}

/// An item with no fill gives its stroke colour to the fill and has no
/// stroke afterwards.
#[test]
fn an_item_with_no_fill_gives_its_stroke_to_the_fill() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute("layout.item.stroke", &json!({ "item": item, "colour": "#0000ff", "weight": 2.0 }))
        .expect("the item is stroked");
    let outcome =
        session.execute("layout.item.paint.swap", &json!({ "item": item })).expect("the paint is swapped");
    assert_eq!(outcome.data["fill"]["colour"], json!([0.0, 0.0, 1.0, 1.0]));
    assert!(outcome.data["stroke"].is_null(), "the stroke becomes the nothing the fill was");
    let paint = own_paint_of(&session, item);
    assert_eq!(paint["own_fill"]["colour"], json!([0.0, 0.0, 1.0, 1.0]));
    assert!(paint["own_stroke"].is_null());
}

/// A locked item refuses the swap.
#[test]
fn a_locked_item_refuses_the_swap() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute("layout.item.fill", &json!({ "item": item, "colour": "#ff0000" }))
        .expect("the item is filled");
    session
        .execute("layout.item.stroke", &json!({ "item": item, "colour": "#0000ff" }))
        .expect("the item is stroked");
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let error =
        session.execute("layout.item.paint.swap", &json!({ "item": item })).expect_err("the edit is refused");
    assert!(error.to_string().contains("a locked item may not be edited"), "the refusal says why: {error}");
    let paint = own_paint_of(&session, item);
    assert_eq!(paint["own_fill"]["colour"], json!([1.0, 0.0, 0.0, 1.0]), "the fill did not change");
    assert_eq!(paint["own_stroke"]["colour"], json!([0.0, 0.0, 1.0, 1.0]), "the stroke did not change");
}
