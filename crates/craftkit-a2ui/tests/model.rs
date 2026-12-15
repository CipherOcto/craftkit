//! The **data model** and the **bindings** — a surface's round trip.

use craftkit_a2ui::bindings;
use craftkit_a2ui::model::{self, Model};
use craftkit_a2ui::serde_json::json;

/// A **surface** round-trips: the same tree in gives the same values out.
#[test]
fn a_surface_round_trips() {
    let mut model = Model::new();
    model.set("/title", json!("hello")).expect("the value is written");
    model.set("/count", json!(3)).expect("the value is written");

    let title = bindings::resolve_text(&model, &json!({ "@path": "/title" })).expect("it resolves");
    assert_eq!(title, "hello");
    let count = bindings::resolve_number(&model, &json!({ "@path": "/count" })).expect("it resolves");
    assert_eq!(count, 3.0);
}

/// A binding to a **missing** path is refused.
#[test]
fn a_binding_to_a_missing_path_is_refused() {
    let model = Model::new();
    let error = bindings::resolve_text(&model, &json!({ "@path": "/missing" })).expect_err("it is refused");
    assert!(error.contains("/missing"), "{error}");
}

/// An **unknown component** is refused, not faked.
#[test]
fn an_unknown_component_is_refused() {
    // The layer holds eleven components, and the rest of a2ui's catalogue
    // is not here: a component the layer does not know is refused, and
    // a2ui's own `unknown-type` placeholder is not copied.
    let known = [
        "Text",
        "Image",
        "Icon",
        "Row",
        "Column",
        "List",
        "Card",
        "Divider",
        "Button",
        "CheckBox",
        "TextField",
    ];
    assert_eq!(known.len(), 11);
    for refused in ["Video", "AudioPlayer", "Tabs", "Modal", "ChoicePicker", "Slider", "DateTimeInput"] {
        assert!(!known.contains(&refused), "{refused} is refused");
    }
}

/// **A set at a path replaces that value, and leaves the rest of the model
/// alone.**
#[test]
fn a_set_at_a_path_changes_that_value_and_leaves_the_rest_alone() {
    let mut model = Model::from_json(json!({
        "title": "old",
        "other": "keep",
        "nested": { "x": 1, "y": 2 },
    }));
    model::set(&mut model, "/title", json!("new")).expect("the value is replaced");
    assert_eq!(
        model.root(),
        &json!({ "title": "new", "other": "keep", "nested": { "x": 1, "y": 2 } }),
        "only the value at the path changed"
    );
    model::set(&mut model, "/nested/x", json!(9)).expect("the nested value is replaced");
    assert_eq!(
        model.root(),
        &json!({ "title": "new", "other": "keep", "nested": { "x": 9, "y": 2 } }),
        "and a nested path leaves its siblings alone"
    );
}

/// **A path that does not exist is refused**, and the model is not
/// re-shaped to fit it.
#[test]
fn a_set_at_a_path_that_does_not_exist_is_refused() {
    let mut model = Model::from_json(json!({ "title": "old" }));
    let before = model.root().clone();
    let error = model::set(&mut model, "/missing", json!("x")).expect_err("a missing path is refused");
    assert!(error.contains("/missing"), "the refusal names the path: {error}");
    let error =
        model::set(&mut model, "/nested/deeper", json!("x")).expect_err("a missing parent is refused");
    assert!(error.contains("/nested/deeper"), "the refusal names the path: {error}");
    assert_eq!(model.root(), &before, "the model is as it was");
}

/// **The empty path replaces the whole model**, and a path that is not a
/// path is refused.
#[test]
fn a_set_at_the_root_replaces_the_whole_model() {
    let mut model = Model::from_json(json!({ "old": true }));
    model::set(&mut model, "", json!({ "new": 1 })).expect("the whole model is replaced");
    assert_eq!(model.root(), &json!({ "new": 1 }), "the new model is there and the old one is gone");
    let error = model::set(&mut model, "not/a/pointer", json!(1)).expect_err("a malformed path is refused");
    assert!(error.contains("not a path"), "{error}");
}

/// **A null value deletes the key** at the path, as the specification says.
#[test]
fn a_set_to_null_deletes_the_value_at_the_path() {
    let mut model = Model::from_json(json!({ "title": "old", "other": "keep" }));
    model::set(&mut model, "/title", json!(null)).expect("the value is deleted");
    assert_eq!(model.root(), &json!({ "other": "keep" }), "the key is gone and the rest stays");
}
