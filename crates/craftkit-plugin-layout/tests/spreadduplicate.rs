//! The **duplicated spread**: a spread is copied, and its pages and its
//! items are copies of their own.
//!
//! The copy stands beside its original under the same parent, and an edit
//! of the copy leaves the original alone. A spread that is not in the
//! document is refused.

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

/// A document with a spread, two pages, an item on a layer, and a story.
fn a_spread(session: &mut Session) -> (u64, u64, Vec<u64>, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    let mut pages = Vec::new();
    for name in ["first", "second"] {
        let outcome = session
            .execute("layout.page.add", &json!({ "spread": spread, "name": name, "width": 100 }))
            .expect("the page is added");
        pages.push(outcome.data["id"].as_u64().expect("the page has an id"));
    }
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({ "spread": spread, "name": "the item", "rect": { "x": 10, "y": 10, "width": 20, "height": 20 } }),
        )
        .expect("the item is added");
    let item = outcome.data["id"].as_u64().expect("the item has an id");
    let outcome = session
        .execute("layout.layer.add", &json!({ "document": document, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    session
        .execute("layout.item.layer", &json!({ "item": item, "layer": layer }))
        .expect("the item is on the layer");
    (document, spread, pages, item)
}

/// The **pages** of a spread, in the order they stand in.
fn pages_of(session: &Session, spread: u64) -> Vec<u64> {
    session
        .document()
        .node(spread)
        .expect("the spread is there")
        .children
        .iter()
        .filter(|child| child.kind == "layout.page")
        .map(|child| child.id)
        .collect()
}

/// The **items** of a spread.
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

/// The duplicated spread holds **copies**: every page and item is a node of
/// its own, and editing the copy leaves the original alone.
#[test]
fn the_duplicated_spread_holds_copies() {
    let mut session = session();
    let (document, spread, pages, item) = a_spread(&mut session);
    let outcome = session
        .execute("layout.spread.duplicate", &json!({ "spread": spread }))
        .expect("the spread is duplicated");
    let copy = outcome.data["copy"].as_u64().expect("the answer names the copy");
    assert_ne!(copy, spread, "the copy is a node of its own");
    let copy_pages: Vec<u64> = outcome.data["pages"]
        .as_array()
        .expect("the answer lists the pages")
        .iter()
        .filter_map(|id| id.as_u64())
        .collect();
    let copy_items: Vec<u64> = outcome.data["items"]
        .as_array()
        .expect("the answer lists the items")
        .iter()
        .filter_map(|id| id.as_u64())
        .collect();
    assert_eq!(copy_pages.len(), pages.len(), "the copy has the original's pages");
    assert_eq!(copy_items.len(), 1, "and its item");
    assert!(
        copy_pages.iter().all(|page| !pages.contains(page)),
        "every page of the copy is a copy: {copy_pages:?}"
    );
    assert_ne!(copy_items[0], item, "the item of the copy is a copy");
    assert_eq!(
        session.document().parent_of(copy),
        Some(Some(document)),
        "the copy stands beside its original"
    );
    assert_eq!(session.document().node(copy).expect("the copy is there").name, "the spread (copy)");
    // The pages of the copy carry the original's facts.
    for (old, new) in pages.iter().zip(copy_pages.iter()) {
        let old = session.document().node(*old).expect("the page is there");
        let new = session.document().node(*new).expect("the copy is there");
        assert_eq!(new.name, old.name, "the page's name came with it");
        assert_eq!(new.data["width"], old.data["width"], "and its width");
    }
    // The item of the copy is on the same layer as the original's item.
    let layer = session
        .document()
        .layer_of(session.document().node(item).expect("the item is there"))
        .map(|node| node.id);
    let copy_layer = session
        .document()
        .layer_of(session.document().node(copy_items[0]).expect("the item is there"))
        .map(|node| node.id);
    assert_eq!(copy_layer, layer, "the copy's item is on the same layer");
    // Editing the copy leaves the original alone: a page of the copy is
    // deleted, and the original keeps both of its pages.
    session
        .execute("layout.page.delete", &json!({ "page": copy_pages[0] }))
        .expect("the copy's page is deleted");
    assert_eq!(pages_of(&session, spread), pages, "the original's pages are untouched");
    assert_eq!(items_of(&session, spread), vec![item], "and its item is untouched");
    assert_eq!(pages_of(&session, copy), vec![copy_pages[1]], "the copy lost its page");
}

/// A spread that is **not in the document** is refused, and so is a node
/// that is not a spread.
#[test]
fn a_spread_that_is_not_in_the_document_is_refused() {
    let mut session = session();
    let (document, _spread, _pages, _item) = a_spread(&mut session);
    let error = session
        .execute("layout.spread.duplicate", &json!({ "spread": 999_999 }))
        .expect_err("there is no such spread");
    assert!(error.to_string().contains("there is no spread"), "the refusal says why: {error}");
    let error = session
        .execute("layout.spread.duplicate", &json!({ "spread": document }))
        .expect_err("the document is not a spread");
    assert!(error.to_string().contains("not a spread"), "the refusal says why: {error}");
}
