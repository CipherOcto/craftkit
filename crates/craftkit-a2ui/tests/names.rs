//! The **identifier rules** — UAX #31, and the reserved `@` namespace.
//!
//! A name that fits is accepted; a name that does not is refused **by
//! name**, and the refusal is an error and not a renamed thing; the
//! reserved `@` namespace is refused for an agent's own names as it is
//! for the tree's.

use craftkit_a2ui::names;
use craftkit_sdk::serde_json::json;

/// A name that fits the specification's identifier rules is accepted.
#[test]
fn names_that_fit_are_accepted() {
    for name in ["user_card", "userCard", "_private", "a1", "Text", "formatString", "surfaceApply"] {
        assert!(names::is_name(name), "{name} is a name");
        assert!(names::check(name).is_ok(), "{name} is accepted");
    }
    assert!(!names::is_name("user-card"));
}

/// A name that does not fit is refused **by name**, and the refusal is an
/// error and not a renamed thing.
#[test]
fn names_that_do_not_fit_are_refused_by_name() {
    for name in ["user-card", "1st_item", "two words", "@foo", "a.b", "a/b"] {
        let error = names::check(name).expect_err("the name is refused");
        assert!(error.contains(name), "the refusal names `{name}`: {error}");
    }
    // The refusal does not suggest another name, and it does not hand one
    // back: the caller gets an error and no value.
    let error = names::check("user-card").expect_err("the name is refused");
    assert!(!error.contains("user_card"), "and it is not renamed: {error}");
    // The empty name and an over-long name are refused by name too.
    let error = names::check("").expect_err("the empty string is refused");
    assert!(error.contains("empty"), "{error}");
    let long = "a".repeat(names::MAX_IDENTIFIER_CHARS + 1);
    let error = names::check(&long).expect_err("an over-long name is refused");
    assert!(error.contains(&names::MAX_IDENTIFIER_CHARS.to_string()), "{error}");
    assert!(names::check(&"a".repeat(names::MAX_IDENTIFIER_CHARS)).is_ok(), "the cap itself is accepted");
}

/// `Surface` is the reserved component type name; another name is not.
#[test]
fn the_reserved_component_name_is_refused() {
    assert!(names::check_component("Text").is_ok());
    let error = names::check_component("Surface").expect_err("the reserved component is refused");
    assert!(error.contains("Surface"), "{error}");
    assert!(error.contains("reserved"), "{error}");
    let error = names::check_component("text-card").expect_err("a bad component name is refused");
    assert!(error.contains("text-card"), "{error}");
}

/// The reserved `@` namespace: the one reserved function is `@index`, and
/// the recognized keys are the protocol's own.
#[test]
fn the_reserved_at_namespace_is_refused() {
    assert!(names::check_function("@index").is_ok(), "the one reserved function is a name");
    assert!(names::check_function("formatString").is_ok());
    let error = names::check_function("@foo").expect_err("an unknown reserved function is refused");
    assert!(error.contains("@foo"), "{error}");
    assert!(error.contains("reserved"), "{error}");
    let error = names::check_function("format-string").expect_err("a bad function name is refused");
    assert!(error.contains("format-string"), "{error}");
    // The protocol's own keys, and the doubled prefix of a literal.
    for key in ["@path", "@call", "@checks", "@catalogId", "@metadata", "@accessibility", "@@path"] {
        assert!(names::check_key(key).is_ok(), "{key} is a protocol key");
    }
    for key in ["@foo", "@"] {
        let error = names::check_key(key).expect_err("an unknown reserved key is refused");
        assert!(error.contains(key), "the refusal names `{key}`: {error}");
        assert!(error.contains("reserved"), "{error}");
    }
}

/// A component list is checked name by name: the id, the type, every
/// property, every call's function and argument, and every template's
/// component id.
#[test]
fn a_component_list_is_checked_name_by_name() {
    let good = json!([
        { "component": "Column", "id": "root", "children": ["title", "items"] },
        { "component": "Text", "id": "title", "text": { "@path": "/title" } },
        {
            "component": "List",
            "id": "items",
            "children": { "componentId": "row", "path": "/items" },
        },
        { "component": "Text", "id": "row", "text": { "@call": "@index", "args": { "offset": 1 } } },
        { "component": "Button", "id": "go", "child": "title", "@checks": [{ "@call": "required", "args": { "value": { "@path": "/title" } } }], "action": { "event": { "name": "submit" } } },
    ]);
    assert!(names::check_components(&good).is_ok(), "the good list is accepted");

    let bad = [
        json!([{ "component": "Text", "id": "user-card", "text": "x" }]),
        json!([{ "component": "Text-Card", "id": "root", "text": "x" }]),
        json!([{ "component": "Text", "id": "root", "user-card": "x" }]),
        json!([{ "component": "Text", "id": "root", "@foo": 1 }]),
        json!([{ "component": "Text", "id": "root", "text": { "@call": "format-string", "args": {} } }]),
        json!([{ "component": "Text", "id": "root", "text": { "@call": "required", "args": { "surface-id": 1 } } }]),
        json!([{ "component": "List", "id": "root", "children": { "componentId": "row-card", "path": "/items" } }]),
    ];
    for payload in &bad {
        assert!(names::check_components(payload).is_err(), "the bad list is refused: {payload}");
    }
    let error = names::check_components(&bad[0]).expect_err("a bad id is refused");
    assert!(error.contains("user-card"), "the refusal names it: {error}");

    // An extensions map's keys are names too.
    assert!(names::check_extensions(&json!({ "a2ui_telemetry": { "id": 7 } })).is_ok());
    let error = names::check_extensions(&json!({ "user-card": 1 })).expect_err("a bad extension key");
    assert!(error.contains("user-card"), "{error}");
    let error = names::check_extensions(&json!([1])).expect_err("an extensions map is an object");
    assert!(error.contains("object"), "{error}");
}
