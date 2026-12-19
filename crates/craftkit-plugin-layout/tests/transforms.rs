//! The **transformations** of an item: its shear, its flip and the clearing of
//! its stack of transformations.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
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

/// The **facts** of an item, as the plan reports them.
fn facts_of(session: &mut Session, item: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == item).expect("the item is in the plan");
    entry.value.clone()
}

/// The **shear** and the **flip** of an item are read back as they were set.
#[test]
fn the_shear_and_the_flip_are_read_back_as_they_were_set() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    let before = facts_of(&mut session, item);
    assert_eq!(before["shear"], json!(0.0), "an item is sheared by no degrees to begin with");
    assert_eq!(
        before["flip"],
        json!({ "horizontal": false, "vertical": false }),
        "and it is flipped neither way"
    );
    session
        .execute("layout.item.shear.set", &json!({ "item": item, "degrees": 15.0 }))
        .expect("the item is sheared");
    session
        .execute("layout.item.flip.set", &json!({ "item": item, "horizontal": true }))
        .expect("the item is flipped horizontally");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["shear"], json!(15.0), "the shear is there");
    assert_eq!(
        facts["flip"],
        json!({ "horizontal": true, "vertical": false }),
        "the side that was not said keeps the flip it had"
    );
    session
        .execute("layout.item.flip.set", &json!({ "item": item, "vertical": true }))
        .expect("the item is flipped vertically too");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["flip"], json!({ "horizontal": true, "vertical": true }), "both sides are flipped");
}

/// **Clearing** the transformations leaves the item with none, and with none
/// written down.
#[test]
fn clearing_the_transformations_leaves_the_item_with_none() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute("layout.item.rotate", &json!({ "item": item, "degrees": 30.0 }))
        .expect("the item is turned");
    session
        .execute("layout.item.shear.set", &json!({ "item": item, "degrees": 10.0 }))
        .expect("the item is sheared");
    session
        .execute("layout.item.flip.set", &json!({ "item": item, "vertical": true }))
        .expect("the item is flipped");
    let outcome = session
        .execute("layout.item.transform.clear", &json!({ "item": item }))
        .expect("the transformations are cleared");
    assert_eq!(outcome.data["rotation"], json!(0.0), "the answer says no turn");
    assert_eq!(outcome.data["shear"], json!(0.0), "the answer says no shear");
    assert_eq!(
        outcome.data["flip"],
        json!({ "horizontal": false, "vertical": false }),
        "the answer says neither flip"
    );
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["rotation"], json!(0.0), "the item is turned by no degrees");
    assert_eq!(facts["shear"], json!(0.0), "the item is sheared by no degrees");
    assert_eq!(
        facts["flip"],
        json!({ "horizontal": false, "vertical": false }),
        "the item is flipped neither way"
    );
    let document = session.document();
    let node = document.node(item).expect("the item is in the document");
    for key in ["rotation", "shear", "flip"] {
        assert!(!node.data.get(key).is_some_and(|value| !value.is_null()), "`{key}` is not written");
    }
}

/// A **shear** outside the range and a flip that says **nothing** are refused.
#[test]
fn a_shear_outside_the_range_and_an_empty_flip_are_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    for degrees in [90.0, -90.0] {
        let refused = session
            .execute("layout.item.shear.set", &json!({ "item": item, "degrees": degrees }))
            .expect_err("the shear is refused");
        assert!(refused.to_string().contains("is not a shear"), "the refusal says: {refused}");
    }
    let refused = session
        .execute("layout.item.shear.set", &json!({ "item": item, "degrees": "sideways" }))
        .expect_err("the shear is refused");
    assert!(refused.to_string().contains("number"), "the refusal says: {refused}");
    let refused =
        session.execute("layout.item.flip.set", &json!({ "item": item })).expect_err("the flip is refused");
    assert!(refused.to_string().contains("nothing to change"), "the refusal says: {refused}");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["shear"], json!(0.0), "nothing is written by a refused shear");
    assert_eq!(
        facts["flip"],
        json!({ "horizontal": false, "vertical": false }),
        "nothing is written by a refused flip"
    );
}

/// A **locked** item may not be sheared, flipped or cleared.
#[test]
fn a_locked_item_may_not_be_transformed() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let refused = session
        .execute("layout.item.shear.set", &json!({ "item": item, "degrees": 10.0 }))
        .expect_err("the shear is refused");
    assert!(refused.to_string().contains("locked"), "the refusal says why");
    let refused = session
        .execute("layout.item.flip.set", &json!({ "item": item, "horizontal": true }))
        .expect_err("the flip is refused");
    assert!(refused.to_string().contains("locked"), "the refusal says why");
    let refused = session
        .execute("layout.item.transform.clear", &json!({ "item": item }))
        .expect_err("the clear is refused");
    assert!(refused.to_string().contains("locked"), "the refusal says why");
}

/// A node that is **not an item** is refused by every one of the commands.
#[test]
fn a_node_that_is_not_an_item_is_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let refused = session
        .execute("layout.item.shear.set", &json!({ "item": spread, "degrees": 10.0 }))
        .expect_err("the shear is refused");
    assert!(refused.to_string().contains("not an item"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.flip.set", &json!({ "item": spread, "horizontal": true }))
        .expect_err("the flip is refused");
    assert!(refused.to_string().contains("not an item"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.transform.clear", &json!({ "item": spread }))
        .expect_err("the clear is refused");
    assert!(refused.to_string().contains("not an item"), "the refusal says: {refused}");
}
