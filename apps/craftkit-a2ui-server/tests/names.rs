//! The **identifier rules** at the door — every name an agent supplies.
//!
//! The specification's *Catalog Entity Naming Rules* say a component's id,
//! a component's type, a property and a function are UAX #31 names, and
//! that the single-`@` namespace is the protocol's. The door applies the
//! rules to the names an agent supplies: a name that fits is accepted, and
//! a name that does not is refused **by name** and never renamed.

use craftkit_a2ui_server::{Request, Server};
use craftkit_sdk::Ecosystem;
use craftkit_sdk::serde_json::{Value as Json, json};

// The plugin's anchor, held by the test: without it the linker drops the
// plugin's items and the registry is empty.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_a2ui::CRAFTKIT_PLUGIN_ANCHOR;

/// A door over the ecosystem.
fn server() -> Server {
    Server::new(Ecosystem::from_inventory().expect("the ecosystem is built"))
}

/// A request.
fn request(method: &str, params: Json) -> Request {
    Request { id: Some(json!(1)), method: method.to_string(), params }
}

/// The error message of an answer, if it is an error.
fn error_of(answer: &Json) -> String {
    answer
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A name that fits the specification's identifier rules is accepted.
#[test]
fn a_name_that_fits_is_accepted() {
    let mut server = server();
    let answer = server.handle(&request("createSurface", json!({ "surfaceId": "s1" })));
    assert!(answer.get("error").is_none(), "{answer}");
    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s1",
            "components": [
                { "component": "Column", "id": "root", "children": ["user_card"] },
                { "component": "Text", "id": "user_card", "text": "hello" },
            ],
        }),
    ));
    assert!(answer.get("error").is_none(), "a UAX #31 name is accepted: {answer}");
    let drawn = server.with_session(|session| {
        session.document().walk().any(|node| node.name == "user_card" && node.kind == "a2ui.text")
    });
    assert!(drawn, "the component is drawn under its own name");
}

/// A name that does not fit is refused **by name**, and the refusal is an
/// error and not a renamed thing: the surface keeps the tree it had.
#[test]
fn a_name_that_does_not_fit_is_refused_by_name() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s1" })));
    let good = json!({
        "surfaceId": "s1",
        "components": [
            { "component": "Column", "id": "root", "children": ["title"] },
            { "component": "Text", "id": "title", "text": "kept" },
        ],
    });
    assert!(server.handle(&request("updateComponents", good)).get("error").is_none());

    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s1",
            "components": [
                { "component": "Text", "id": "user-card", "text": "no" },
            ],
        }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("user-card"), "the refusal names the bad name: {message}");
    assert!(!message.contains("user_card"), "and it does not rename it: {message}");

    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s1",
            "components": [
                { "component": "Text", "id": "1st_item", "text": "no" },
            ],
        }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("1st_item"), "a digit may not begin a name: {message}");

    // The surface kept the tree it had: nothing was renamed, and nothing
    // was replaced by a refusal.
    let kept = server.with_session(|session| {
        let document = session.document();
        let old = document.walk().any(|node| node.name == "title" && node.kind == "a2ui.text");
        let bad = document.walk().any(|node| node.name == "user-card");
        let renamed = document.walk().any(|node| node.name == "user_card");
        old && !bad && !renamed
    });
    assert!(kept, "the old tree is still there and no renamed name is");
}

/// The reserved `@` namespace is refused for an agent's own names as it is
/// for the tree's own.
#[test]
fn the_reserved_at_namespace_is_refused_in_an_agents_names() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s1" })));

    // An unknown single-`@` property.
    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s1",
            "components": [
                { "component": "Text", "id": "root", "@foo": "x", "text": "hello" },
            ],
        }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("@foo"), "the refusal names the reserved key: {message}");
    assert!(message.contains("reserved"), "{message}");

    // A reserved function that is not `@index`.
    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s1",
            "components": [
                { "component": "Text", "id": "root", "text": { "@call": "@bad", "args": {} } },
            ],
        }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("@bad"), "the refusal names the reserved function: {message}");
    assert!(message.contains("reserved"), "{message}");

    // The reserved component type name, and an extension key that is not
    // a name.
    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s1",
            "components": [
                { "component": "Surface", "id": "root" },
            ],
        }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("Surface") && message.contains("reserved"), "{message}");

    let answer = server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s2", "metadata": { "extensions": { "user-card": 1 } } }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("user-card"), "an extension key is a name: {message}");

    // A function argument with a hyphen in its name is refused by name.
    let answer = server.handle(&request(
        "callRendererFunction",
        json!({
            "functionCallId": "call-1",
            "callFunction": {
                "@call": "format-string",
                "catalogId": craftkit_a2ui::catalog::CATALOG_ID,
                "args": {},
            },
        }),
    ));
    let message = error_of(&answer);
    assert!(message.contains("format-string"), "the function name is a name: {message}");
}
