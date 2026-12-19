//! The **flex layout** of a frame, the **anchoring** of an item to a frame
//! and the **primary text frame** of a document.

use craftkit_sdk::serde_json::{Value as Json, json};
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

/// A **document** with a **spread** and one **page** of four hundred by
/// three hundred.
fn a_spread_with_page(session: &mut Session) -> (u64, u64, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    let outcome = session
        .execute(
            "layout.page.add",
            &json!({ "spread": spread, "name": "the page", "width": 400, "height": 300 }),
        )
        .expect("the page is added");
    let page = outcome.data["id"].as_u64().expect("the page has an id");
    (document, spread, page)
}

/// An **item** on a spread, with the rectangle it is given.
fn an_item(session: &mut Session, spread: u64, name: &str, kind: &str, rect: Json) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": name,
                "kind": kind,
                "shape": "rectangle",
                "rect": rect,
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// The **rectangle** of an item, as the plan reports it.
fn rect_of(session: &Session, item: u64) -> Json {
    facts_of(session, item)["rect"].clone()
}

/// The **children of a flex frame** are placed as the flex rule says.
#[test]
fn the_children_of_a_flex_frame_are_placed_as_the_flex_rule_says() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let frame = an_item(
        &mut session,
        spread,
        "the frame",
        "layout.item.frame",
        json!({ "x": 0.0, "y": 0.0, "width": 300.0, "height": 100.0 }),
    );
    let a = an_item(
        &mut session,
        spread,
        "a",
        "layout.item.graphic",
        json!({ "x": 10.0, "y": 10.0, "width": 20.0, "height": 10.0 }),
    );
    let b = an_item(
        &mut session,
        spread,
        "b",
        "layout.item.graphic",
        json!({ "x": 200.0, "y": 10.0, "width": 30.0, "height": 10.0 }),
    );
    assert_eq!(facts_of(&session, frame)["flex"], Json::Null, "a frame has no flex rule to begin with");
    session
        .execute("layout.frame.flex.set", &json!({ "frame": frame, "direction": "row", "gap": 10.0 }))
        .expect("the frame is laid out as a row");
    let flex = facts_of(&session, frame)["flex"].clone();
    assert_eq!(flex["direction"], json!("row"), "the direction is read back");
    assert_eq!(flex["gap"], json!(10.0), "the gap is read back");
    assert_eq!(flex["justify"], json!("start"), "the justification defaults to the start");
    assert_eq!(flex["align"], json!("start"), "the alignment defaults to the start");
    let rect = rect_of(&session, a);
    assert_eq!(
        (rect["x"].clone(), rect["y"].clone()),
        (json!(0.0), json!(0.0)),
        "the first child starts at the frame"
    );
    assert_eq!(
        (rect["width"].clone(), rect["height"].clone()),
        (json!(20.0), json!(10.0)),
        "its size is kept"
    );
    let rect = rect_of(&session, b);
    assert_eq!(
        (rect["x"].clone(), rect["y"].clone()),
        (json!(30.0), json!(0.0)),
        "the gap separates the children"
    );
    session
        .execute(
            "layout.frame.flex.set",
            &json!({
                "frame": frame,
                "direction": "column",
                "gap": 5.0,
                "justify": "centre",
                "align": "centre",
            }),
        )
        .expect("the frame is laid out as a column");
    let rect = rect_of(&session, a);
    assert_eq!((rect["x"].clone(), rect["y"].clone()), (json!(140.0), json!(37.5)), "the column is centred");
    let rect = rect_of(&session, b);
    assert_eq!(
        (rect["x"].clone(), rect["y"].clone()),
        (json!(135.0), json!(52.5)),
        "each child is centred across"
    );
    let empty = an_item(
        &mut session,
        spread,
        "empty",
        "layout.item.frame",
        json!({ "x": 0.0, "y": 200.0, "width": 100.0, "height": 50.0 }),
    );
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": empty, "direction": "row" }))
        .expect_err("a frame with no children is refused");
    assert!(refused.to_string().contains("has no children"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": frame, "direction": "diagonal" }))
        .expect_err("a direction the tree does not know is refused");
    assert!(refused.to_string().contains("is not a direction"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": frame, "direction": "row", "gap": -1.0 }))
        .expect_err("a negative gap is refused");
    assert!(refused.to_string().contains("is not a gap"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": frame, "direction": "row", "justify": "middle" }))
        .expect_err("a justification the tree does not know is refused");
    assert!(refused.to_string().contains("is not a justification"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": frame, "direction": "row", "align": "top" }))
        .expect_err("an alignment the tree does not know is refused");
    assert!(refused.to_string().contains("is not an alignment"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": a, "direction": "row" }))
        .expect_err("a node that is not a frame is refused");
    assert!(refused.to_string().contains("and not a frame"), "the refusal says: {refused}");
    let small = an_item(
        &mut session,
        spread,
        "small",
        "layout.item.frame",
        json!({ "x": 330.0, "y": 250.0, "width": 20.0, "height": 20.0 }),
    );
    let c = an_item(
        &mut session,
        spread,
        "c",
        "layout.item.graphic",
        json!({ "x": 332.0, "y": 252.0, "width": 8.0, "height": 5.0 }),
    );
    an_item(
        &mut session,
        spread,
        "d",
        "layout.item.graphic",
        json!({ "x": 341.0, "y": 258.0, "width": 8.0, "height": 5.0 }),
    );
    let refused = session
        .execute("layout.frame.flex.set", &json!({ "frame": small, "direction": "row", "gap": 5.0 }))
        .expect_err("children that do not fit are refused");
    assert!(refused.to_string().contains("do not fit"), "the refusal says: {refused}");
    assert_eq!(facts_of(&session, small)["flex"], Json::Null, "nothing is written by a refused layout");
    assert_eq!(rect_of(&session, c)["x"], json!(332.0), "the child is not moved by a refused layout");
}

/// An **anchored item** stays with the frame it is anchored to.
#[test]
fn an_anchored_item_stays_with_the_frame_it_is_anchored_to() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let frame = an_item(
        &mut session,
        spread,
        "the frame",
        "layout.item.frame",
        json!({ "x": 10.0, "y": 10.0, "width": 100.0, "height": 50.0 }),
    );
    let child = an_item(
        &mut session,
        spread,
        "the child",
        "layout.item.graphic",
        json!({ "x": 20.0, "y": 30.0, "width": 20.0, "height": 10.0 }),
    );
    assert_eq!(facts_of(&session, child)["anchor"], Json::Null, "an item has no anchor to begin with");
    session
        .execute("layout.item.anchor.set", &json!({ "item": child, "frame": frame }))
        .expect("the item is anchored");
    assert_eq!(facts_of(&session, child)["anchor"], json!("the frame"), "the anchor is read back by name");
    session
        .execute("layout.item.move", &json!({ "item": frame, "x": 110.0, "y": 40.0 }))
        .expect("the frame moves");
    let rect = rect_of(&session, frame);
    assert_eq!((rect["x"].clone(), rect["y"].clone()), (json!(110.0), json!(40.0)), "the frame moved");
    let rect = rect_of(&session, child);
    assert_eq!(
        (rect["x"].clone(), rect["y"].clone()),
        (json!(120.0), json!(60.0)),
        "the anchored item moved by the same distance"
    );
    assert_eq!(
        (rect["width"].clone(), rect["height"].clone()),
        (json!(20.0), json!(10.0)),
        "its size is kept"
    );
    let refused = session
        .execute("layout.item.anchor.set", &json!({ "item": frame, "frame": frame }))
        .expect_err("an item is not anchored to itself");
    assert!(refused.to_string().contains("cannot be anchored to itself"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.anchor.set", &json!({ "item": child, "frame": 999999 }))
        .expect_err("a missing frame is refused");
    assert!(refused.to_string().contains("there is no frame"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.anchor.set", &json!({ "item": child, "frame": spread }))
        .expect_err("a node that is not a frame is refused");
    assert!(refused.to_string().contains("and not a frame"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.anchor.set", &json!({ "item": 999999, "frame": frame }))
        .expect_err("a missing item is refused");
    assert!(refused.to_string().contains("there is no item"), "the refusal says: {refused}");
    session.execute("layout.item.lock", &json!({ "item": child })).expect("the anchored item is locked");
    let refused = session
        .execute("layout.item.move", &json!({ "item": frame, "x": 150.0, "y": 50.0 }))
        .expect_err("a locked anchored item is not moved with its frame");
    assert!(refused.to_string().contains("is locked"), "the refusal says: {refused}");
    assert_eq!(rect_of(&session, frame)["x"], json!(110.0), "nothing is written by a refused move");
    session.execute("layout.item.unlock", &json!({ "item": child })).expect("the anchored item is unlocked");
    let refused = session
        .execute("layout.item.move", &json!({ "item": frame, "x": 10.0, "y": 290.0 }))
        .expect_err("an anchored item that would go off the page is refused");
    assert!(refused.to_string().contains("would be off the page"), "the refusal says: {refused}");
    assert_eq!(rect_of(&session, frame)["y"], json!(40.0), "nothing is written by a refused move");
}

/// The **primary text frame** is the one that was made primary, and only one
/// is.
#[test]
fn the_primary_text_frame_is_the_one_that_was_made_primary_and_only_one_is() {
    let mut session = session();
    let (document, spread, _page) = a_spread_with_page(&mut session);
    let first = an_item(
        &mut session,
        spread,
        "the first",
        "layout.item.frame",
        json!({ "x": 0.0, "y": 0.0, "width": 100.0, "height": 50.0 }),
    );
    let second = an_item(
        &mut session,
        spread,
        "the second",
        "layout.item.frame",
        json!({ "x": 120.0, "y": 0.0, "width": 100.0, "height": 50.0 }),
    );
    let story = session
        .execute(
            "layout.story.add",
            &json!({ "document": document, "name": "the story", "text": "some text" }),
        )
        .expect("the story is added");
    let story = story.data["id"].as_u64().expect("the story has an id");
    for frame in [first, second] {
        session
            .execute("layout.item.story", &json!({ "item": frame, "story": story }))
            .expect("the story is put in the frame");
    }
    assert_eq!(
        facts_of(&session, document)["primary_frame"],
        Json::Null,
        "no frame is primary to begin with"
    );
    assert_eq!(facts_of(&session, first)["primary"], json!(false), "no frame is primary to begin with");
    session
        .execute("layout.frame.primary.set", &json!({ "frame": first }))
        .expect("the first frame is made primary");
    assert_eq!(facts_of(&session, document)["primary_frame"], json!(first), "the document names it");
    assert_eq!(facts_of(&session, first)["primary"], json!(true), "the first frame is primary");
    assert_eq!(facts_of(&session, second)["primary"], json!(false), "the second frame is not");
    session
        .execute("layout.frame.primary.set", &json!({ "frame": second }))
        .expect("the second frame is made primary");
    assert_eq!(
        facts_of(&session, document)["primary_frame"],
        json!(second),
        "the document names the new one"
    );
    assert_eq!(facts_of(&session, first)["primary"], json!(false), "only one frame is primary");
    assert_eq!(facts_of(&session, second)["primary"], json!(true), "the second frame is the one");
    let silent = an_item(
        &mut session,
        spread,
        "the silent frame",
        "layout.item.frame",
        json!({ "x": 240.0, "y": 0.0, "width": 100.0, "height": 50.0 }),
    );
    let refused = session
        .execute("layout.frame.primary.set", &json!({ "frame": silent }))
        .expect_err("a frame with no text is refused");
    assert!(refused.to_string().contains("has no text"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.primary.set", &json!({ "frame": spread }))
        .expect_err("a node that is not a frame is refused");
    assert!(refused.to_string().contains("and not a frame"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.primary.set", &json!({ "frame": 999999 }))
        .expect_err("a missing frame is refused");
    assert!(refused.to_string().contains("there is no frame"), "the refusal says: {refused}");
    assert_eq!(
        facts_of(&session, document)["primary_frame"],
        json!(second),
        "nothing is written by a refusal"
    );
}
