//! The **item's own facts**: the rectangle that holds its position and the
//! name it is called.
//!
//! An item stands at a position on one of its spread's pages, and the
//! position may be changed after the item exists; a position that is off
//! every page is refused, not clamped. The name is the item's own fact and
//! may be changed too.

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

/// An **item** on a spread, at (10, 20) and a hundred by fifty big.
fn an_item(session: &mut Session, spread: u64) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": "the shape",
                "kind": "layout.item.graphic",
                "shape": "rectangle",
                "rect": { "x": 10.0, "y": 20.0, "width": 100.0, "height": 50.0 },
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// The **rectangle** of an item, as the plan reports it.
fn rect_of(session: &Session, item: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == item).expect("the item is in the plan");
    entry.value["rect"].clone()
}

/// The item's rectangle is the rectangle that was written.
#[test]
fn the_rectangle_is_the_rectangle_that_was_written() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let item = an_item(&mut session, spread);
    let outcome = session
        .execute("layout.item.move", &json!({ "item": item, "x": 120.0, "y": 80.0 }))
        .expect("the item moves");
    assert_eq!(outcome.data["x"], json!(120.0), "the answer says where it went");
    assert_eq!(outcome.data["y"], json!(80.0));
    let rect = rect_of(&session, item);
    assert_eq!(rect["x"], json!(120.0), "the position is the one that was written");
    assert_eq!(rect["y"], json!(80.0));
    assert_eq!(rect["width"], json!(100.0), "the size of the shape does not change");
    assert_eq!(rect["height"], json!(50.0));
}

/// The name is the name that was set.
#[test]
fn the_name_is_the_name_that_was_set() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let item = an_item(&mut session, spread);
    let outcome = session
        .execute("layout.item.rename", &json!({ "item": item, "name": "  the new name  " }))
        .expect("the item is renamed");
    assert_eq!(outcome.data["name"], json!("the new name"), "the name is trimmed");
    let name = session.document().node(item).expect("the item is there").name.clone();
    assert_eq!(name, "the new name", "the item is called what it was set to");
    let error = session
        .execute("layout.item.rename", &json!({ "item": item, "name": "   " }))
        .expect_err("a name that is nothing is refused");
    assert!(error.to_string().contains("an item has a name"), "the refusal says why: {error}");
    assert_eq!(
        session.document().node(item).expect("the item is there").name,
        "the new name",
        "the name is kept"
    );
}

/// A move to a position off the page is refused rather than clamped.
#[test]
fn a_move_to_a_position_off_the_page_is_refused() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let item = an_item(&mut session, spread);
    for (x, y) in [(-1.0, 10.0), (400.0, 10.0), (10.0, -1.0), (10.0, 300.0)] {
        let error = session
            .execute("layout.item.move", &json!({ "item": item, "x": x, "y": y }))
            .expect_err("the position is off the page");
        assert!(error.to_string().contains("off the page"), "the refusal says why: {error}");
        let rect = rect_of(&session, item);
        assert_eq!(rect["x"], json!(10.0), "the item did not move");
        assert_eq!(rect["y"], json!(20.0), "the item did not move");
    }
}

/// A locked item refuses the move and the rename.
#[test]
fn a_locked_item_refuses_the_move_and_the_rename() {
    let mut session = session();
    let (_document, spread, _page) = a_spread_with_page(&mut session);
    let item = an_item(&mut session, spread);
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    for (command, params) in [
        ("layout.item.move", json!({ "item": item, "x": 50.0, "y": 50.0 })),
        ("layout.item.rename", json!({ "item": item, "name": "another name" })),
    ] {
        let error = session.execute(command, &params).expect_err("the edit is refused");
        assert!(
            error.to_string().contains("a locked item may not be edited"),
            "the refusal says why: {error}"
        );
    }
    let rect = rect_of(&session, item);
    assert_eq!(rect["x"], json!(10.0), "the item did not move");
    assert_eq!(rect["y"], json!(20.0));
    assert_eq!(
        session.document().node(item).expect("the item is there").name,
        "the shape",
        "the name did not change"
    );
}
