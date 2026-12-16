//! The **allowedParents table** — what the catalogue allows to hold what.
//!
//! The table is the catalogue's own composition constraint
//! (`a2ui_protocol.md:814`): a component placed under a parent the table
//! does not allow is refused, and the tree keeps no parent rules of its
//! own — one table of parents in one place.

use craftkit_a2ui::catalog::{self, Holds};
use craftkit_a2ui::serde_json::{Value as Json, json};

/// An entry, in the generic view's shape.
fn entry(name: &str, schema: Json) -> Json {
    json!({
        "id": format!("a2ui.{}", name.to_lowercase()),
        "name": name,
        "label": name,
        "layer": "a2ui",
        "doc": "One line.",
        "schema": schema,
    })
}

/// The table says what may hold what: the surface container, the list
/// containers and the single containers, and the leaves hold nothing.
#[test]
fn the_table_says_what_may_hold_what() {
    assert_eq!(catalog::holds("Row"), Some(Holds::List));
    assert_eq!(catalog::holds("Column"), Some(Holds::List));
    assert_eq!(catalog::holds("List"), Some(Holds::List));
    assert_eq!(catalog::holds("Card"), Some(Holds::One));
    assert_eq!(catalog::holds("Button"), Some(Holds::One));
    assert_eq!(catalog::holds("Surface"), Some(Holds::One), "the surface container holds the root");
    assert_eq!(catalog::holds("Text"), None);
    assert_eq!(catalog::holds("TextField"), None);
    assert_eq!(catalog::holds("NoSuchThing"), None);
}

/// The inverse — the `allowedParents` of a component type: the parents
/// that may hold it.
#[test]
fn the_allowed_parents_are_the_tables_inverse() {
    let text = catalog::allowed_parents("Text");
    for parent in ["Surface", "Row", "Column", "List", "Card", "Button"] {
        assert!(text.contains(&parent), "a Text may sit under {parent}: {text:?}");
    }
    // The `Button`'s one child is its label: a layout container is not
    // one, so a `Column`'s allowed parents do not include `Button`.
    let column = catalog::allowed_parents("Column");
    assert!(column.contains(&"Card"), "{column:?}");
    assert!(!column.contains(&"Button"), "a Button does not hold a Column: {column:?}");
    assert!(catalog::allowed_parents("Icon").contains(&"Button"), "an icon-only Button is allowed");
    // The reserved container and a type the layer does not draw have no
    // parents.
    assert!(catalog::allowed_parents("Surface").is_empty());
    assert!(catalog::allowed_parents("Video").is_empty());
    assert!(catalog::allowed_parents("NoSuchThing").is_empty());
}

/// A component placed under a parent the table does not allow is
/// refused, by the specification's own message.
#[test]
fn a_component_under_an_unallowed_parent_is_refused() {
    assert!(catalog::check_parent("Row", "Text").is_ok());
    assert!(catalog::check_parent("Card", "Text").is_ok());
    assert!(catalog::check_parent("Button", "Text").is_ok());
    assert!(catalog::check_parent("Button", "Icon").is_ok());
    assert!(catalog::check_parent("Surface", "Column").is_ok(), "the root is the Surface's child");

    let error = catalog::check_parent("Button", "Column").expect_err("a Button holds no Column");
    assert_eq!(error, "Component 'Column' is not allowed as a child of 'Button'");

    // A component that holds nothing may hold nothing.
    let error = catalog::check_parent("Text", "Text").expect_err("a Text holds nothing");
    assert_eq!(error, "Component 'Text' is not allowed as a child of 'Text'");

    // A parent the table does not know holds nothing, and a child the
    // layer does not draw has no place in the table.
    assert!(catalog::check_parent("NoSuchParent", "Text").is_err());
    let error = catalog::check_parent("Row", "NoSuchChild").expect_err("an unknown child");
    assert!(error.contains("NoSuchChild"), "{error}");
}

/// The catalogue **publishes** the table: each component carries its
/// `allowedParents`, and a parent that constrains what it holds carries
/// its `allowedChildren`.
#[test]
fn the_catalogue_publishes_the_table() {
    let entries = [
        entry("Text", json!({ "type": "object" })),
        entry("Column", json!({ "type": "object" })),
        entry("Button", json!({ "type": "object" })),
    ];
    let catalogue = catalog::catalogue(&entries).expect("the catalogue is built");
    let components = &catalogue["components"];
    assert_eq!(
        components["Text"]["allowedParents"],
        json!(["Surface", "Row", "Column", "List", "Card", "Button"]),
        "the inverse table is stamped on the component"
    );
    assert_eq!(
        components["Column"]["allowedParents"],
        json!(["Surface", "Row", "Column", "List", "Card"]),
        "a Button does not hold a Column"
    );
    assert_eq!(components["Button"]["allowedChildren"], json!(["Text", "Icon"]));
    assert!(components["Text"].get("allowedChildren").is_none(), "Text holds nothing and says so");
}
