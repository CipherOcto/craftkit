//! The **two-way binding** — a user's input written into the local model.

use craftkit_a2ui::bindings;
use craftkit_a2ui::model::Model;
use craftkit_a2ui::serde_json::json;

/// A typed value is written into the model at the bound path, and the
/// rest of the model is left alone.
#[test]
fn a_typed_value_is_written_at_the_bound_path() {
    let mut model = Model::from_json(json!({ "user": { "name": "ada" }, "other": 1 }));
    bindings::write(&mut model, &json!({ "@path": "/user/name" }), json!("grace"))
        .expect("the input is written");
    assert_eq!(model.get("/user/name"), Some(&json!("grace")), "the value at the path is the input");
    assert_eq!(model.get("/other"), Some(&json!(1)), "and the rest of the model is left alone");
}

/// A path the model does not hold yet is **created**: an input may be
/// bound to a path the agent never initialized.
#[test]
fn a_typed_value_creates_the_path_when_it_is_not_there_yet() {
    let mut model = Model::new();
    bindings::write(&mut model, &json!({ "@path": "/formData/email" }), json!("jane@example.com"))
        .expect("the input is written");
    assert_eq!(
        model.get("/formData/email"),
        Some(&json!("jane@example.com")),
        "the path is created and holds the input"
    );
    // A toggled check box is a boolean at its bound path.
    bindings::write(&mut model, &json!({ "@path": "/formData/agree" }), json!(true))
        .expect("the toggle is written");
    assert_eq!(model.get("/formData/agree"), Some(&json!(true)));
}

/// A binding that is not **two-way** is refused: a literal, a call, an
/// object with another member, a path that is not a string and a path
/// that is not a JSON Pointer.
#[test]
fn a_binding_that_is_not_two_way_is_refused() {
    let before = json!({ "user": { "name": "ada" } });
    for (binding, expected) in [
        (json!("typed text"), "two-way binding"),
        (json!(true), "two-way binding"),
        (json!({ "@call": "required" }), "two-way binding"),
        (json!({ "@path": "/user/name", "extra": 1 }), "two-way binding"),
        (json!({ "@path": 7 }), "path"),
        (json!({ "@path": "user/name" }), "not a path"),
    ] {
        let mut model = Model::from_json(before.clone());
        let error =
            bindings::write(&mut model, &binding, json!("grace")).expect_err("the binding is refused");
        assert!(error.contains(expected), "the refusal names why: {error}");
        assert_eq!(model.root(), &before, "and the model is as it was");
    }
}

/// A write that **fails** rolls back: the model is as it was, and not
/// half-written.
#[test]
fn a_write_that_fails_leaves_the_model_as_it_was() {
    let before = json!({ "user": 5, "other": "keep" });
    let mut model = Model::from_json(before.clone());
    let error = bindings::write(&mut model, &json!({ "@path": "/user/name" }), json!("grace"))
        .expect_err("the path steps through a value that is not a tree");
    assert!(error.contains("not a tree"), "{error}");
    assert_eq!(model.root(), &before, "the model is exactly as it was");
}

/// The write is **reactive**: a second resolution of the same binding
/// reads the value the user typed, on the model the write changed.
#[test]
fn the_model_reads_back_the_typed_value() {
    let mut model = Model::new();
    bindings::write(&mut model, &json!({ "@path": "/user/name" }), json!("grace"))
        .expect("the input is written");
    let read =
        bindings::resolve_text(&model, &json!({ "@path": "/user/name" })).expect("the binding resolves");
    assert_eq!(read, "grace", "what was typed is what is read");
}
