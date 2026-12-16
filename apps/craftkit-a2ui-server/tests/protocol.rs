//! The **protocol's own messages** — what the door answers a call with.
//!
//! The specification says a `callRendererFunction` that the renderer answers
//! is followed by a `rendererFunctionResponse` carrying the same
//! `functionCallId`, and a call the door refuses gets none.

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

/// A renderer function call, in the specification's shape.
fn call(function_call_id: &str, name: &str, args: Json) -> Json {
    json!({
        "functionCallId": function_call_id,
        "callFunction": {
            "@call": name,
            "catalogId": craftkit_a2ui::catalog::CATALOG_ID,
            "args": args,
        },
    })
}

/// A call the door **answers** is followed by a `rendererFunctionResponse`
/// carrying the same `functionCallId` and the function's value.
#[test]
fn a_call_the_door_answers_is_followed_by_a_renderer_function_response() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s1", "dataModel": { "pressed": false } })));
    let _ = server.take_outbound();
    let answer = server.handle(&request(
        "callRendererFunction",
        call("call-42", "dataSet", json!({ "surfaceId": "s1", "path": "/pressed", "value": true })),
    ));
    assert!(answer.get("error").is_none(), "the call is answered: {answer}");
    assert_eq!(answer["result"]["functionCallId"], json!("call-42"), "{answer}");
    let messages = server.take_outbound();
    assert_eq!(messages.len(), 1, "the answer has one message after it: {messages:?}");
    let message = &messages[0];
    assert_eq!(message["method"], json!("rendererFunctionResponse"), "{message}");
    assert_eq!(message["params"]["version"], json!("1.0"), "{message}");
    let response = &message["params"]["rendererFunctionResponse"];
    assert_eq!(response["functionCallId"], json!("call-42"), "the same id, verbatim: {response}");
    assert!(
        response["value"].as_str().unwrap_or_default().contains("mirrored"),
        "and the function's value: {response}"
    );
    assert!(response.get("error").is_none(), "a value and not an error: {response}");
}

/// A call the door **refuses** is not followed by a
/// `rendererFunctionResponse`: a reserved function, an unknown function and
/// a command the door refuses all have no answer.
#[test]
fn a_call_the_door_refuses_is_not_followed_by_a_response() {
    let mut server = server();
    let answer = server.handle(&request("callRendererFunction", call("call-1", "@index", json!({}))));
    assert!(answer.get("error").is_some(), "a reserved function is refused: {answer}");
    assert!(server.take_outbound().is_empty(), "and has no response");
    let answer = server.handle(&request("callRendererFunction", call("call-2", "somethingElse", json!({}))));
    assert!(answer.get("error").is_some(), "an unknown function is refused: {answer}");
    assert!(server.take_outbound().is_empty(), "and has no response");
    // A command the door refuses — a value written at a path that is not
    // there — is a refusal too, and the refusal has no response message.
    server.handle(&request("createSurface", json!({ "surfaceId": "s1", "dataModel": { "pressed": false } })));
    let _ = server.take_outbound();
    let answer = server.handle(&request(
        "callRendererFunction",
        call("call-3", "dataSet", json!({ "surfaceId": "s1", "path": "/missing", "value": true })),
    ));
    assert!(answer.get("error").is_some(), "a missing path is refused: {answer}");
    let messages = server.take_outbound();
    assert!(messages.is_empty(), "and the refused call has no response: {messages:?}");
}
