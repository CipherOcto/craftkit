//! The **repetition** of an item: copies written along a direction and to a
//! count.
//!
//! Each copy is a node of its own, so editing one leaves the others alone.
//! A count of zero or less is refused rather than padded, and so is a
//! repeat with no direction.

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

/// An **item** on a spread, at (10, 20) and thirty by forty big.
fn an_item(session: &mut Session, spread: u64) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": "the shape",
                "kind": "layout.item.graphic",
                "shape": "rectangle",
                "rect": { "x": 10.0, "y": 20.0, "width": 30.0, "height": 40.0 },
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// The **rectangle** of an item: x, y, width and height.
fn rect_of(session: &Session, item: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(item).expect("the item is there");
    let rect = node.data["rect"].as_object().expect("the item has a rectangle");
    let number =
        |name: &str| rect.get(name).and_then(|value| value.as_f64()).expect("the rectangle has the number");
    (number("x"), number("y"), number("width"), number("height"))
}

/// The **items** of a spread, in the order they are drawn.
fn items_of(session: &Session, spread: u64) -> Vec<u64> {
    session
        .document()
        .node(spread)
        .expect("the spread is there")
        .children
        .iter()
        .filter(|child| child.kind.starts_with("layout.item."))
        .map(|child| child.id)
        .collect()
}

/// The copies are written along the direction and to the count that were
/// asked for.
#[test]
fn the_copies_are_written_along_the_direction_and_to_the_count() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    let outcome = session
        .execute("layout.item.repeat", &json!({ "item": item, "count": 3, "dx": 50.0, "dy": -5.0 }))
        .expect("the item is repeated");
    assert_eq!(outcome.data["count"], json!(3));
    let copies: Vec<u64> = outcome.data["copies"]
        .as_array()
        .expect("the answer names the copies")
        .iter()
        .map(|id| id.as_u64().expect("a copy has an id"))
        .collect();
    assert_eq!(copies.len(), 3, "there are three copies");
    assert_eq!(rect_of(&session, item), (10.0, 20.0, 30.0, 40.0), "the original did not move");
    for (step, copy) in copies.iter().enumerate() {
        let step = (step + 1) as f64;
        let expected = (10.0 + 50.0 * step, 20.0 - 5.0 * step, 30.0, 40.0);
        assert_eq!(rect_of(&session, *copy), expected, "copy {step} stands one step further along");
    }
    let mut all = items_of(&session, spread);
    all.sort_unstable();
    let mut expected = copies.clone();
    expected.push(item);
    expected.sort_unstable();
    assert_eq!(all, expected, "the spread holds the original and its copies");
}

/// A count of zero or less is refused rather than padded, and so is a
/// repeat with no direction.
#[test]
fn a_count_of_zero_or_less_is_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    for count in [0.0, -1.0, 1.5] {
        let error = session
            .execute("layout.item.repeat", &json!({ "item": item, "count": count, "dx": 10.0 }))
            .expect_err("the count is not a whole number above zero");
        assert!(error.to_string().contains("above zero"), "the refusal says why: {error}");
        assert_eq!(items_of(&session, spread).len(), 1, "no copy was made");
    }
    let error = session
        .execute("layout.item.repeat", &json!({ "item": item, "count": 1001, "dx": 10.0 }))
        .expect_err("the count is over the cap");
    assert!(error.to_string().contains("1000"), "the refusal says the cap: {error}");
    let error = session
        .execute("layout.item.repeat", &json!({ "item": item, "count": 2 }))
        .expect_err("a repeat needs a direction");
    assert!(error.to_string().contains("direction"), "the refusal says why: {error}");
    let error = session
        .execute("layout.item.repeat", &json!({ "item": item, "count": 2, "dx": 0.0, "dy": 0.0 }))
        .expect_err("a repeat needs a direction");
    assert!(error.to_string().contains("direction"), "the refusal says why: {error}");
    assert_eq!(items_of(&session, spread).len(), 1, "no copy was made");
}

/// Each copy is a node of its own, and editing one leaves the others alone.
#[test]
fn each_copy_is_a_node_of_its_own() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    let outcome = session
        .execute("layout.item.repeat", &json!({ "item": item, "count": 2, "dx": 100.0 }))
        .expect("the item is repeated");
    let copies: Vec<u64> = outcome.data["copies"]
        .as_array()
        .expect("the answer names the copies")
        .iter()
        .map(|id| id.as_u64().expect("a copy has an id"))
        .collect();
    assert_ne!(copies[0], copies[1], "the copies are nodes of their own");
    assert_ne!(copies[0], item);
    let other_name = session.document().node(copies[1]).expect("the copy is there").name.clone();
    session
        .execute("layout.item.fill", &json!({ "item": copies[0], "colour": "#ff0000" }))
        .expect("the copy is filled");
    session
        .execute("layout.item.rename", &json!({ "item": copies[0], "name": "the first copy" }))
        .expect("the copy is renamed");
    let filled = session.document().node(copies[0]).expect("the copy is there");
    assert!(filled.data.get("fill").is_some_and(|fill| fill.is_object()), "the copy is filled");
    assert_eq!(filled.name, "the first copy");
    for other in [item, copies[1]] {
        let node = session.document().node(other).expect("the node is there");
        assert!(node.data.get("fill").is_none(), "the other node is not filled");
        assert_eq!(node.id == item, node.name == "the shape", "the original keeps its name");
        if node.id == copies[1] {
            assert_eq!(node.name, other_name, "the other copy keeps its name");
        }
    }
    assert_eq!(rect_of(&session, copies[0]), (110.0, 20.0, 30.0, 40.0), "the copy is at its own place");
    assert_eq!(rect_of(&session, copies[1]), (210.0, 20.0, 30.0, 40.0));
}

/// A locked item refuses the repeat.
#[test]
fn a_locked_item_refuses_the_repeat() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let error = session
        .execute("layout.item.repeat", &json!({ "item": item, "count": 2, "dx": 100.0 }))
        .expect_err("the edit is refused");
    assert!(error.to_string().contains("a locked item may not be edited"), "the refusal says why: {error}");
    assert_eq!(items_of(&session, spread), vec![item], "no copy was made");
}
