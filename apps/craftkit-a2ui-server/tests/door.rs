//! The **door** — it speaks a2ui, and it refuses what it cannot serve.
//!
//! The test says what the plan says: the method names are **a2ui's**, the
//! handshake is **two-way**, the inline catalogue is published **only** if
//! the agent accepts one, and a catalogue the door does not serve is
//! **refused**.

use craftkit_a2ui_server::render::Headless;
use craftkit_a2ui_server::{METHODS, Request, Server};
use craftkit_sdk::Ecosystem;
use craftkit_sdk::Point;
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

/// The **methods** are a2ui's, and the transport's one.
#[test]
fn the_methods_are_a2uis() {
    for method in [
        "createSurface",
        "updateComponents",
        "updateDataModel",
        "deleteSurface",
        "callRendererFunction",
        "agentFunctionResponse",
    ] {
        assert!(METHODS.contains(&method), "{method} is a method");
    }
    assert!(METHODS.contains(&"initialize"), "and the handshake is the transport's");
}

/// The **handshake** is two-way: the agent's capabilities up, the
/// renderer's down.
#[test]
fn the_handshake_is_two_way() {
    let mut server = server();
    let answer =
        server.handle(&request("initialize", json!({ "capabilities": { "acceptsInlineCatalogs": true } })));
    let capabilities = &answer["result"]["a2uiRendererCapabilities"];
    assert!(capabilities.is_object(), "{answer}");
    assert!(capabilities["inlineCatalogs"].is_array(), "the inline catalogue is there: {answer}");
    assert!(capabilities["supportedCatalogIds"].is_array(), "and the catalogue is named");
}

/// The inline catalogue is **only** published when the agent accepts it.
#[test]
fn the_inline_catalogue_is_only_published_when_it_is_accepted() {
    let mut server = server();
    let answer =
        server.handle(&request("initialize", json!({ "capabilities": { "acceptsCatalogFiles": true } })));
    let capabilities = &answer["result"]["a2uiRendererCapabilities"];
    assert!(capabilities.get("inlineCatalogs").is_none(), "{answer}");
}

/// An agent that declares **neither** route is not refused: an absent
/// capability is undeclared, not unsupported, and the door names the
/// capability it wants and carries on without publishing the catalogue.
#[test]
fn an_agent_that_declares_neither_route_is_answered_and_told_what_is_wanted() {
    let mut server = server();
    let answer = server.handle(&request("initialize", json!({ "capabilities": {} })));
    assert!(answer.get("error").is_none(), "an absent capability is not an error: {answer}");
    let capabilities = &answer["result"]["a2uiRendererCapabilities"];
    assert!(capabilities.get("inlineCatalogs").is_none(), "no catalogue is published: {answer}");
    let notice = answer["result"]["notice"].as_str().expect("the door says what it wants");
    assert!(notice.contains("acceptsInlineCatalogs"), "{notice}");
    assert!(notice.contains("acceptsCatalogFiles"), "{notice}");
    assert!(capabilities["supportedCatalogIds"].is_array(), "and it names the catalogue it serves");
}

/// The catalogue the door serves is the **layer's own**.
#[test]
fn the_catalogue_the_door_serves_is_the_layers_own() {
    let mut server = server();
    let answer =
        server.handle(&request("initialize", json!({ "capabilities": { "acceptsInlineCatalogs": true } })));
    let catalogue = &answer["result"]["a2uiRendererCapabilities"]["inlineCatalogs"][0];
    assert_eq!(
        catalogue["catalogId"],
        json!(craftkit_a2ui::catalog::CATALOG_ID),
        "and it is the one the door serves"
    );
    assert!(catalogue["components"].is_object(), "and it holds the components");
}

/// A surface that names a catalogue the door does not serve is
/// **refused**.
#[test]
fn a_surface_that_names_another_catalogue_is_refused() {
    let mut server = server();
    let answer = server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s1", "catalogId": "https://example.com/other.json" }),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
}

/// A surface that carries its **initial data model** gets it: the
/// protocol says the model may come with the surface, and it is applied
/// **first**, so that a component binds against it on its first
/// resolution.
#[test]
fn a_surface_that_carries_a_data_model_gets_it() {
    let mut server = server();
    let answer = server
        .handle(&request("createSurface", json!({ "surfaceId": "s11", "dataModel": { "title": "hello" } })));
    assert!(answer.get("error").is_none(), "{answer}");
    let model = server.with_session(|session| {
        session
            .document()
            .nodes()
            .find(|node| node.kind == "a2ui.surface")
            .map(|node| node.data["model"].clone())
            .unwrap_or(Json::Null)
    });
    assert_eq!(model["title"], json!("hello"), "and the model holds it: {model}");
}

/// And a surface that carries its **tree** gets it drawn.
#[test]
fn a_surface_that_carries_a_tree_gets_it_drawn() {
    let mut server = server();
    let answer = server.handle(&request(
        "createSurface",
        json!({
            "surfaceId": "s12",
            "components": [
                { "component": "Column", "id": "root", "children": ["t1"] },
                { "component": "Text", "id": "t1", "text": "hello" },
            ],
        }),
    ));
    assert!(answer.get("error").is_none(), "{answer}");
    let drawn = server.with_session(|session| session.document().walk().any(|node| node.kind == "a2ui.text"));
    assert!(drawn, "and the text is there");
}

/// A surface that asks for its **data model** gets it in the metadata of
/// every message the door sends — and the payload is the protocol's own
/// a2uiRendererDataModel object.
#[test]
fn a_surface_that_asks_for_its_data_model_gets_it_in_the_metadata() {
    let mut server = server();
    server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s13", "sendDataModel": true, "dataModel": { "title": "hello" } }),
    ));
    server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s13",
            "components": [
                { "component": "Column", "id": "root", "children": ["b1"] },
                {
                    "component": "Button",
                    "id": "b1",
                    "child": "t1",
                    "action": { "event": { "name": "pressed" } },
                },
                { "component": "Text", "id": "t1", "text": "press" },
            ],
        }),
    ));
    // The render shares the door's surfaces: the metadata of a message
    // is a fact about the surfaces, and the two must not disagree.
    let mut render = Headless::with_surfaces(server.shared_session(), server.outbound(), server.surfaces());
    let answer = render.click(Point::new(1.0, 1.0)).expect("the click is answered");
    assert!(!answer["clicked"].is_null(), "the button was clicked: {answer}");
    let messages = server.take_outbound();
    assert_eq!(messages.len(), 1, "one message is not a reply: {messages:?}");
    // The metadata rides **beside** the params: the protocol's own
    // message holds the version and the one payload, and nothing else.
    let metadata = &messages[0]["metadata"]["a2uiRendererDataModel"];
    assert!(messages[0]["params"].get("metadata").is_none(), "and not inside the message");
    assert_eq!(metadata["version"], json!("1.0"), "{metadata}");
    assert_eq!(metadata["surfaces"]["s13"]["title"], json!("hello"), "{metadata}");
}

/// A surface that did **not** ask gets no metadata: the model is not
/// sent to an agent that did not ask for it.
#[test]
fn a_surface_that_did_not_ask_gets_no_metadata() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s14" })));
    server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s14",
            "components": [
                { "component": "Column", "id": "root", "children": ["b1"] },
                {
                    "component": "Button",
                    "id": "b1",
                    "child": "t1",
                    "action": { "event": { "name": "pressed" } },
                },
                { "component": "Text", "id": "t1", "text": "press" },
            ],
        }),
    ));
    let mut render = Headless::new(server.shared_session(), server.outbound());
    render.click(Point::new(1.0, 1.0)).expect("the click is answered");
    let messages = server.take_outbound();
    assert_eq!(messages.len(), 1, "one message is not a reply: {messages:?}");
    assert!(messages[0].get("metadata").is_none(), "{messages:?}");
}

/// A surface that omits the catalogue gets the door's own.
#[test]
fn a_surface_that_omits_the_catalogue_gets_the_doors_own() {
    let mut server = server();
    let answer = server.handle(&request("createSurface", json!({ "surfaceId": "s2" })));
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(answer["result"]["surfaceId"], json!("s2"));
}

/// A surface whose **extensions** are not a tree is refused by name.
#[test]
fn a_surface_whose_extensions_are_not_a_tree_is_refused() {
    let mut server = server();
    let answer = server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s3", "metadata": { "extensions": "anything" } }),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("extensions"), "{message}");
}

/// The agent's **answer** to a call the door made is refused, and not
/// swallowed: the agent is told that its answer was not used, and why.
#[test]
fn the_agents_answer_is_refused_and_not_swallowed() {
    let mut server = server();
    let answer = server.handle(&request(
        "agentFunctionResponse",
        json!({ "agentFunctionResponse": { "functionCallId": "call-0", "value": 1 } }),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("call-0"), "{message}");
    assert!(message.contains("not used"), "{message}");
    // And an answer with **no** id is a wrong request.
    let answer = server.handle(&request("agentFunctionResponse", json!({ "agentFunctionResponse": {} })));
    assert!(answer.get("error").is_some(), "{answer}");
    assert_eq!(answer["error"]["code"], json!(-32602), "{answer}");
}

/// A **reserved** function is refused.
#[test]
fn a_reserved_function_is_refused() {
    let mut server = server();
    let answer = server.handle(&request("callRendererFunction", call("call-1", "@index", json!({}))));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("reserved"), "{message}");
}

/// An **unknown** function is refused, not forwarded.
#[test]
fn an_unknown_function_is_refused() {
    let mut server = server();
    let answer = server.handle(&request("callRendererFunction", call("call-1", "somethingElse", json!({}))));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("neither"), "{message}");
}

/// A call **carries** its `functionCallId` and its nested `catalogId`, and
/// a call that leaves the id or the catalogue out is refused.
#[test]
fn a_call_carries_its_function_call_id_and_catalog_id() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s2", "dataModel": { "pressed": false } })));
    let answer = server.handle(&request(
        "callRendererFunction",
        call("call-7", "dataSet", json!({ "surfaceId": "s2", "path": "/pressed", "value": true })),
    ));
    assert_eq!(answer["result"]["functionCallId"], json!("call-7"), "{answer}");
    assert_eq!(answer["result"]["name"], json!("dataSet"), "{answer}");
    // There is **no** `functionCallId`: the call is malformed and refused.
    let answer = server.handle(&request(
        "callRendererFunction",
        json!({
            "callFunction": {
                "@call": "dataSet",
                "catalogId": craftkit_a2ui::catalog::CATALOG_ID,
                "args": { "surfaceId": "s2", "path": "/pressed", "value": false },
            },
        }),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("functionCallId"), "{message}");
    // And a catalogue the door does not serve is refused by name.
    let answer = server.handle(&request(
        "callRendererFunction",
        json!({
            "functionCallId": "call-8",
            "callFunction": {
                "@call": "dataSet",
                "catalogId": "https://example.com/other.json",
                "args": { "surfaceId": "s2", "path": "/pressed", "value": false },
            },
        }),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("other.json"), "{message}");
}

/// A method that is not there is an error, and it says which are.
#[test]
fn an_unknown_method_is_refused() {
    let mut server = server();
    let answer = server.handle(&request("nope", Json::Null));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("createSurface"), "{message}");
}

/// The **catalogue file** is written, and it is the catalogue.
#[test]
fn the_catalogue_file_is_written() {
    let server = server();
    let path = craftkit_scratch::file("a2ui-catalog.json").expect("the scratch is asked for");
    server.write_catalogue(&path).expect("the catalogue is written");
    let text = std::fs::read_to_string(&path).expect("the file is there");
    let catalogue: Json = craftkit_sdk::serde_json::from_str(&text).expect("and it is JSON");
    assert_eq!(catalogue["catalogId"], json!(craftkit_a2ui::catalog::CATALOG_ID));
    assert!(catalogue["components"].is_object(), "and it holds the components");
}

/// The door's **own** first request is the handshake, and it is the only
/// method name that is not a2ui's.
#[test]
fn the_handshake_is_the_transports_own() {
    let mut server = server();
    let answer =
        server.handle(&request("initialize", json!({ "capabilities": { "acceptsInlineCatalogs": true } })));
    assert_eq!(answer["result"]["protocolVersion"], json!(craftkit_a2ui_server::PROTOCOL_VERSION));
    assert_eq!(answer["result"]["serverInfo"]["name"], json!(craftkit_a2ui_server::SERVER_NAME));
}

/// The door **answers** `createSurface` with the surface it made.
#[test]
fn the_door_answers_create_surface_with_a_surface() {
    let mut server = server();
    let answer = server.handle(&request("createSurface", json!({ "surfaceId": "s1" })));
    assert_eq!(answer["result"]["surfaceId"], json!("s1"), "{answer}");
    let in_the_tree = server.with_session(|session| {
        session.document().nodes().any(|node| node.kind == "a2ui.surface" && node.name == "s1")
    });
    assert!(in_the_tree, "and the surface is in the tree");
}

/// And a **button** runs its command: the tree holds the button, the
/// click finds it, and the action it carries is the command that runs.
#[test]
fn a_button_runs_its_command() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s2", "dataModel": { "pressed": false } })));
    let answer = server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s2",
            "components": [
                {
                    "component": "Column",
                    "id": "root",
                    "children": ["b1"],
                },
                {
                    "component": "Button",
                    "id": "b1",
                    "child": "t1",
                    "action": {
                        "functionCall": {
                            "@call": "dataSet",
                            "args": { "surfaceId": "s2", "path": "/pressed", "value": true },
                        },
                    },
                },
                { "component": "Text", "id": "t1", "text": "press" },
            ],
        }),
    ));
    assert_eq!(answer["result"]["surfaceId"], json!("s2"), "{answer}");
    // The **action** the button carries is a command of the tree's own.
    let action = server.with_session(|session| {
        session
            .document()
            .walk()
            .find(|node| node.kind == "a2ui.button")
            .map(|node| node.data["action"]["functionCall"]["@call"].clone())
    });
    assert_eq!(action, Some(json!("dataSet")), "and it names the command");
    // And the command **runs**: the door runs the local function the
    // button names — and the arguments are **translated** from a2ui's
    // names to craftkit's.
    let answer = server.handle(&request(
        "callRendererFunction",
        call("call-1", "dataSet", json!({ "surfaceId": "s2", "path": "/pressed", "value": true })),
    ));
    assert_eq!(answer["result"]["name"], json!("dataSet"), "{answer}");
    assert_eq!(answer["result"]["functionCallId"], json!("call-1"), "{answer}");
    assert!(answer.get("error").is_none(), "{answer}");
    let model = server.with_session(|session| {
        session
            .document()
            .nodes()
            .find(|node| node.kind == "a2ui.surface")
            .map(|node| node.data["model"].clone())
            .unwrap_or(Json::Null)
    });
    assert_eq!(model["pressed"], json!(true), "and the model has the value");
}

/// An argument the layer's table does not name is **refused**: the
/// names are translated, and a name that is not known is not used.
#[test]
fn an_argument_the_table_does_not_name_is_refused() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s2" })));
    let answer = server.handle(&request(
        "callRendererFunction",
        call("call-1", "dataSet", json!({ "surface_id": "s2", "path": "/pressed", "value": true })),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("surface_id"), "{message}");
}

/// The **control channel** serves the door's **own** session, and the
/// one message that is not a reply goes on the wire.
///
/// The door's document is the channel's document: a command that is run
/// over the channel changes what the door is drawing. And a click that
/// raises an **agent-side** action produces a2ui's `action` message — the
/// door's one outbound message that is not a reply to a call.
#[test]
fn the_channel_serves_the_doors_own_session() {
    let mut server = server();
    server.handle(&request("createSurface", json!({ "surfaceId": "s3" })));
    server.handle(&request(
        "updateComponents",
        json!({
            "surfaceId": "s3",
            "components": [
                { "component": "Column", "id": "root", "children": ["b1"] },
                {
                    "component": "Button",
                    "id": "b1",
                    "child": "t1",
                    "action": { "event": { "name": "required" } },
                },
                { "component": "Text", "id": "t1", "text": "press" },
            ],
        }),
    ));
    // The channel's **render**: the door's own headless one.
    let mut render = Headless::new(server.shared_session(), server.outbound());
    let picture = render.render().expect("the picture is drawn");
    assert!(picture.len() > 8, "the picture holds bytes");
    // And the click finds the button the **door** drew.
    let answer = render.click(Point::new(1.0, 1.0)).expect("the click is answered");
    assert!(!answer["clicked"].is_null(), "the button was clicked: {answer}");
    // And the action is on the wire, for the agent.
    let outbound = server.take_outbound();
    assert_eq!(outbound.len(), 1, "one message is not a reply: {outbound:?}");
    assert_eq!(outbound[0]["method"], json!("action"), "{outbound:?}");
    assert_eq!(outbound[0]["params"]["version"], json!("1.0"), "{outbound:?}");
    let action = &outbound[0]["params"]["action"];
    assert_eq!(action["name"], json!("required"), "{action}");
    assert_eq!(action["surfaceId"], json!("s3"), "{action}");
    assert!(action["sourceComponentId"].is_string(), "{action}");
    assert!(action["timestamp"].is_string(), "{action}");
    assert!(action["context"].is_object(), "{action}");
}

/// The door speaks **one** version of the protocol, and refuses the
/// others.
///
/// The protocol is versioned, and craftkit's rule is that an unknown
/// name is refused — so a request that names another version is refused
/// rather than adapted to.
#[test]
fn a_request_that_names_another_version_is_refused() {
    let mut server = server();
    let answer = server.handle(&request("createSurface", json!({ "version": "0.8", "surfaceId": "s9" })));
    assert!(answer.get("error").is_some(), "{answer}");
    assert!(answer["error"]["message"].as_str().unwrap_or_default().contains("0.8"), "{answer}");
    // And the door's own version is taken.
    let answer = server.handle(&request("createSurface", json!({ "version": "1.0", "surfaceId": "s10" })));
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(answer["result"]["surfaceId"], json!("s10"), "{answer}");
}

/// **`updateDataModel`** replaces the value at its `path` and leaves the
/// rest of the model alone; a path that is not there is refused; and a
/// `path` that is omitted (or is `/`) replaces the whole model.
#[test]
fn update_data_model_replaces_the_value_at_the_path() {
    let mut server = server();
    let answer = server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s20", "dataModel": { "title": "old", "other": "keep" } }),
    ));
    assert!(answer.get("error").is_none(), "{answer}");
    let model_of = |server: &mut Server| {
        server.with_session(|session| {
            session
                .document()
                .nodes()
                .find(|node| node.kind == "a2ui.surface" && node.name == "s20")
                .map(|node| node.data["model"].clone())
                .unwrap_or(Json::Null)
        })
    };
    let answer = server
        .handle(&request("updateDataModel", json!({ "surfaceId": "s20", "path": "/title", "value": "new" })));
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(
        model_of(&mut server),
        json!({ "title": "new", "other": "keep" }),
        "only the value at the path changed"
    );
    let before = model_of(&mut server);
    let answer = server
        .handle(&request("updateDataModel", json!({ "surfaceId": "s20", "path": "/missing", "value": "x" })));
    assert!(answer.get("error").is_some(), "a path that is not there is refused: {answer}");
    assert_eq!(model_of(&mut server), before, "and the model is as it was");
    let answer =
        server.handle(&request("updateDataModel", json!({ "surfaceId": "s20", "value": { "fresh": 1 } })));
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(model_of(&mut server), json!({ "fresh": 1 }), "an omitted path replaces the whole model");
    let answer = server.handle(&request(
        "updateDataModel",
        json!({ "surfaceId": "s20", "path": "/", "value": { "whole": 2 } }),
    ));
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(model_of(&mut server), json!({ "whole": 2 }), "and `/` is the whole model too");
}

/// A surface whose metadata carries **extensions** is accepted, and the
/// extensions reach the surface; an absent `extensions` is still accepted.
#[test]
fn a_surface_that_carries_extensions_keeps_them() {
    let mut server = server();
    let extensions = json!({
        "com_example_access": { "roles": ["admin"] },
        "a2ui_telemetry": { "id": 7 },
    });
    let answer = server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s-ext", "metadata": { "extensions": extensions } }),
    ));
    assert!(answer.get("error").is_none(), "the extensions are accepted: {answer}");
    let kept = server.with_session(|session| {
        session
            .document()
            .nodes()
            .find(|node| node.kind == "a2ui.surface" && node.name == "s-ext")
            .and_then(|node| node.data.get("metadata").and_then(|metadata| metadata.get("extensions")))
            .cloned()
            .unwrap_or(Json::Null)
    });
    assert_eq!(kept, extensions, "and they reach the surface's own data");
    // Without extensions the surface is still accepted, and carries none.
    let answer = server.handle(&request("createSurface", json!({ "surfaceId": "s-plain" })));
    assert!(answer.get("error").is_none(), "{answer}");
    let metadata = server.with_session(|session| {
        session
            .document()
            .nodes()
            .find(|node| node.kind == "a2ui.surface" && node.name == "s-plain")
            .and_then(|node| node.data.get("metadata").cloned())
            .unwrap_or(Json::Null)
    });
    assert_eq!(metadata, Json::Null, "no extensions, no metadata");
    // A `metadata.extensions` that is not a tree is refused by name.
    let answer = server.handle(&request(
        "createSurface",
        json!({ "surfaceId": "s-bad", "metadata": { "extensions": "no" } }),
    ));
    assert!(answer.get("error").is_some(), "{answer}");
    let message = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("extensions"), "{message}");
}
