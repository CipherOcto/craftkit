//! The **effects** of an item: its inner shadow, its glow, its bevel, its
//! satin and its feathering.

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

/// Each of the **five effects** is read back as it was set, and a fact that
/// is not said keeps the value it had.
#[test]
fn each_of_the_five_effects_is_read_back_as_it_was_set() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session
        .execute(
            "layout.item.inner.shadow.set",
            &json!({ "item": item, "distance": 8.0, "angle": 135.0, "colour": "#112233" }),
        )
        .expect("the inner shadow is set");
    session
        .execute("layout.item.inner.shadow.set", &json!({ "item": item, "opacity": 0.5 }))
        .expect("the inner shadow's opacity is set");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["inner_shadow"]["distance"], json!(8.0), "the distance is kept");
    assert_eq!(facts["inner_shadow"]["angle"], json!(135.0), "the angle is kept");
    assert_eq!(facts["inner_shadow"]["opacity"], json!(0.5), "the opacity is set");
    assert_eq!(facts["inner_shadow"]["colour"], json!("#112233"), "the colour is kept");
    session
        .execute(
            "layout.item.glow.set",
            &json!({ "item": item, "inner": true, "size": 12.0, "choke": 25.0, "centre": true }),
        )
        .expect("the glow is set");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["glow"]["inner"], json!(true), "the glow is an inner glow");
    assert_eq!(facts["glow"]["size"], json!(12.0), "the glow's size is there");
    assert_eq!(facts["glow"]["choke"], json!(25.0), "the glow's choke is there");
    assert_eq!(facts["glow"]["centre"], json!(true), "the glow comes from the centre");
    session
        .execute(
            "layout.item.bevel.set",
            &json!({ "item": item, "size": 4.0, "depth": 75.0, "highlight": "#abcdef" }),
        )
        .expect("the bevel is set");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["bevel"]["size"], json!(4.0), "the bevel's size is there");
    assert_eq!(facts["bevel"]["depth"], json!(75.0), "the bevel's depth is there");
    assert_eq!(facts["bevel"]["highlight"], json!("#abcdef"), "the bevel's highlight is there");
    session
        .execute(
            "layout.item.satin.set",
            &json!({ "item": item, "angle": 30.0, "distance": 7.0, "invert": true }),
        )
        .expect("the satin is set");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["satin"]["angle"], json!(30.0), "the satin's angle is there");
    assert_eq!(facts["satin"]["distance"], json!(7.0), "the satin's distance is there");
    assert_eq!(facts["satin"]["invert"], json!(true), "the satin is inverted");
    session
        .execute("layout.item.feather.set", &json!({ "item": item, "width": 6.0 }))
        .expect("the feathering is set");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["feather"], json!({ "width": 6.0 }), "the feathering's width is there");
    session
        .execute("layout.item.feather.set", &json!({ "item": item, "width": 0.0 }))
        .expect("the feathering is taken away");
    let facts = facts_of(&mut session, item);
    assert_eq!(facts["feather"], Json::Null, "a width of zero is no feathering at all");
}

/// An item with **no effect** of a kind reports none, not an empty one.
#[test]
fn an_item_with_no_effect_of_a_kind_reports_none() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    let facts = facts_of(&mut session, item);
    for key in ["inner_shadow", "glow", "bevel", "satin", "feather"] {
        assert_eq!(facts[key], Json::Null, "`{key}` is none, not an empty effect");
    }
}

/// A value **out of range** and a colour that is not a colour are refused,
/// and nothing is written.
#[test]
fn a_value_out_of_range_is_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    let refused = session
        .execute("layout.item.inner.shadow.set", &json!({ "item": item, "opacity": 2.0 }))
        .expect_err("the opacity is refused");
    assert!(refused.to_string().contains("is not an opacity"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.glow.set", &json!({ "item": item, "size": -1.0 }))
        .expect_err("the size is refused");
    assert!(refused.to_string().contains("is not a size"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.bevel.set", &json!({ "item": item, "depth": 150.0 }))
        .expect_err("the depth is refused");
    assert!(refused.to_string().contains("is not a percentage"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.satin.set", &json!({ "item": item, "colour": "red" }))
        .expect_err("the colour is refused");
    assert!(
        refused.to_string().contains("colour") || refused.to_string().contains("hex"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute("layout.item.feather.set", &json!({ "item": item, "width": -2.0 }))
        .expect_err("the width is refused");
    assert!(refused.to_string().contains("is not a width"), "the refusal says: {refused}");
    let facts = facts_of(&mut session, item);
    for key in ["inner_shadow", "glow", "bevel", "satin", "feather"] {
        assert_eq!(facts[key], Json::Null, "nothing is written by a refused `{key}`");
    }
}

/// A command that says **nothing to change** is refused.
#[test]
fn a_command_that_says_nothing_to_change_is_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    for command in [
        "layout.item.inner.shadow.set",
        "layout.item.glow.set",
        "layout.item.bevel.set",
        "layout.item.satin.set",
    ] {
        let refused = session.execute(command, &json!({ "item": item })).expect_err("it is refused");
        assert!(refused.to_string().contains("nothing to change"), "`{command}` says: {refused}");
    }
}

/// A **locked** item and a node that is **not an item** are refused.
#[test]
fn a_locked_item_and_a_node_that_is_not_an_item_are_refused() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread);
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let refused = session
        .execute("layout.item.inner.shadow.set", &json!({ "item": item, "distance": 4.0 }))
        .expect_err("the inner shadow is refused");
    assert!(refused.to_string().contains("locked"), "the refusal says why");
    let refused = session
        .execute("layout.item.feather.set", &json!({ "item": item, "width": 3.0 }))
        .expect_err("the feathering is refused");
    assert!(refused.to_string().contains("locked"), "the refusal says why");
    let refused = session
        .execute("layout.item.satin.set", &json!({ "item": spread, "opacity": 0.5 }))
        .expect_err("the satin is refused");
    assert!(refused.to_string().contains("not an item"), "the refusal says: {refused}");
}
