//! The channel, over a real socket: a session on one end and a program
//! on the other.
//!
//! What is proved here: the door works, the token is the door's lock,
//! the version is declared on the first request and echoed on the first
//! answer, the request's order is decode, check, refuse or run, and a
//! method that does not exist is named rather than ignored.

use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;

use craftkit_control::{Client, ControlError, Method, Options, PROTOCOL_VERSION, Server};
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// A server, and the address it is listening on.
fn a_server(token: &str) -> (Server, SocketAddr) {
    let ecosystem = Ecosystem::from_inventory().expect("the ecosystem is built");
    let session: Session = ecosystem.session();
    let options = Options {
        token: token.to_string(),
        address: SocketAddr::from(([127, 0, 0, 1], 0)),
        announce: None,
        render: None,
    };
    let server = Server::serve(session, options).expect("the server serves");
    let address = server.address();
    (server, address)
}

/// A client with the right token.
fn a_client(address: SocketAddr, token: &str) -> Client {
    Client::connect(address, token).expect("the client connects")
}

/// The door works.
#[test]
fn a_client_can_ping() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let answer = client.call(Method::Ping, json!({})).expect("the ping is answered");
    assert_eq!(answer["pong"], json!(true));
    drop(client);
    drop(server);
}

/// A client can **run a command**, and the session changes.
#[test]
fn a_client_can_run_a_command() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let answer = client
        .call(Method::Execute, json!({ "command": "tool.hold", "params": { "tool": "a tool" } }))
        .expect("the command runs");
    assert!(answer["message"].is_string(), "the command said something: {answer}");
    let state = client.call(Method::State, json!({})).expect("the state is reported");
    assert!(state["history"].is_object(), "the state is reported: {state}");
    drop(client);
    drop(server);
}

/// A command that **asks** while it runs can be answered over the
/// channel, the same way the MCP door answers it.
#[test]
fn a_command_that_asks_can_be_answered_over_the_channel() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let asked = client
        .call(Method::Execute, json!({ "command": "doc.ask", "params": { "question": "why?" } }))
        .expect("the command asks");
    assert!(asked["needs_input"].is_object(), "the command is waiting: {asked}");
    assert_eq!(asked["needs_input"]["name"], json!("answer"));
    let answered = client
        .call(
            Method::Execute,
            json!({ "command": "doc.ask", "params": { "question": "why?", "answer": "because" } }),
        )
        .expect("the answer is taken");
    assert_eq!(answered["changed"], json!(true), "the command went on");
    let state = client.call(Method::State, json!({})).expect("the state is reported");
    assert_eq!(state["nodes"], json!(1), "the note is in the document");
    drop(client);
    drop(server);
}

/// The catalogue is the **command list**, the way it is everywhere else.
#[test]
fn the_catalogue_is_the_command_list() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let answer = client.call(Method::Describe, json!({})).expect("the catalogue is described");
    let commands = answer["commands"].as_array().expect("a list of commands");
    assert!(!commands.is_empty(), "there are commands");
    assert!(commands.iter().any(|command| command["id"] == json!("tool.hold")), "and tool.hold is one");
    assert!(answer["kinds"].as_array().is_some(), "the kinds are there too");
    drop(client);
    drop(server);
}

/// The **state** says what the session is holding.
#[test]
fn the_state_is_reported() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    client
        .call(
            Method::Execute,
            json!({ "command": "doc.ask", "params": { "question": "why?", "answer": "because" } }),
        )
        .expect("the command runs");
    let state = client.call(Method::State, json!({})).expect("the state is reported");
    assert_eq!(state["nodes"], json!(1), "the note is in the document");
    assert!(state["history"]["states"].as_u64().expect("a number") >= 1, "the history is there");
    drop(client);
    drop(server);
}

/// The **diagnostics** say what has happened.
#[test]
fn the_diagnostics_are_reported() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    client
        .call(Method::Execute, json!({ "command": "tool.hold", "params": { "tool": "a tool" } }))
        .expect("the command runs");
    let diagnostics = client.call(Method::Diagnostics, json!({})).expect("the diagnostics are reported");
    assert!(diagnostics["log"].as_array().is_some(), "the log is there");
    drop(client);
    drop(server);
}

/// A client with the **wrong token** is refused.
#[test]
fn a_client_with_the_wrong_token_is_refused() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "wrong");
    let error = client.call(Method::Ping, json!({})).expect_err("the token is wrong");
    assert!(matches!(error, ControlError::Refused { .. }), "{error}");
    drop(client);
    drop(server);
}

/// A method that **does not exist** is named, and the methods that do
/// are listed.
#[test]
fn a_method_that_does_not_exist_is_named() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let answer = client.send("{\"id\": 1, \"method\": \"engine.explode\"}").expect("the answer comes");
    assert_eq!(answer["ok"], json!(false));
    assert_eq!(answer["kind"], json!("unknown-method"));
    let message = answer["message"].as_str().expect("a message");
    assert!(message.contains("engine.explode"), "{message}");
    assert!(message.contains("ping"), "and it says what there is: {message}");
    drop(client);
    drop(server);
}

/// A line that is **not JSON** is answered with an error and not with a
/// closed connection: the client can carry on.
#[test]
fn a_line_that_is_not_json_is_answered() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let answer = client.send("not json at all").expect("the answer comes");
    assert_eq!(answer["ok"], json!(false));
    assert_eq!(answer["kind"], json!("protocol"));
    drop(client);
    drop(server);
}

/// The server can be **stopped**.
#[test]
fn the_server_can_be_stopped() {
    let (mut server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    client.call(Method::Ping, json!({})).expect("the ping is answered");
    server.shutdown();
}

/// A line that is **longer than the protocol allows** is refused: the
/// reader counts the bytes as it reads them, so a peer that never ends
/// its line cannot make the server allocate without limit.
#[test]
fn a_line_that_is_too_long_is_refused() {
    use std::io::{BufRead, Write};
    let (_server, address) = a_server("secret");
    let mut stream = std::net::TcpStream::connect(address).expect("the connection is made");
    // The line is longer than the protocol's limit, and it never ends.
    let mut line = vec![b'x'; craftkit_control::MAX_CONTROL_LINE + 1024];
    line.push(b'\n');
    stream.write_all(&line).expect("the bytes are written");
    stream.flush().expect("the bytes are flushed");
    let mut answer = String::new();
    let read = std::io::BufReader::new(stream).read_line(&mut answer).expect("the answer is read");
    // The server either refuses the line or closes the connection: what
    // it does not do is read the whole line.
    assert!(read == 0 || answer.contains("longer"), "the answer was: {answer:?}");
}

/// A program with **no window** cannot show one.
///
/// The channel knows the session; the screen is the program's, and a
/// program without one says so instead of sending an empty picture.
#[test]
fn a_program_with_no_window_cannot_show_one() {
    let (mut server, address) = a_server("a-secret");
    let mut client = a_client(address, "a-secret");
    let refused = client.call(Method::UiRender, json!({})).expect_err("the picture is refused");
    assert!(refused.to_string().contains("no window"), "the error says why: {refused}");
    server.shutdown();
}

/// Send one raw request on a fresh connection and read the one answer.
fn ask_once(address: SocketAddr, request: Json) -> Json {
    let mut stream = std::net::TcpStream::connect(address).expect("the connection is made");
    writeln!(stream, "{request}").expect("the request is written");
    stream.flush().expect("the request is flushed");
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).expect("the answer is read");
    craftkit_sdk::serde_json::from_str(line.trim()).expect("the answer is JSON")
}

/// The **first request** carries the client's version, and a first
/// request that names none is refused **by name**; the first answer
/// carries the channel's own version, and a second answer does not.
#[test]
fn the_version_is_declared_on_the_first_request_and_echoed_once() {
    let (_server, address) = a_server("secret");
    // No version on the first request: refused, and the refusal names it.
    let refused = ask_once(address, json!({ "id": 1, "token": "secret", "method": "ping" }));
    assert_eq!(refused["ok"], json!(false));
    assert_eq!(refused["kind"], json!("no-version"));
    let message = refused["message"].as_str().expect("a message");
    assert!(message.contains("version"), "the refusal names the version: {message}");
    assert_eq!(refused["version"], json!(PROTOCOL_VERSION), "and the answer says its own: {refused}");
    // A version the channel does not speak is still answered, with the
    // channel's own version on the answer, so the downgrade is visible.
    let other = ask_once(address, json!({ "id": 1, "token": "secret", "version": "0", "method": "ping" }));
    assert_eq!(other["ok"], json!(true), "{other}");
    assert_eq!(other["version"], json!(PROTOCOL_VERSION), "{other}");
    // The echo is on the first answer only.
    let mut stream = std::net::TcpStream::connect(address).expect("the connection is made");
    let mut reader = BufReader::new(stream.try_clone().expect("the socket is cloned"));
    writeln!(
        stream,
        "{}",
        json!({ "id": 1, "token": "secret", "version": PROTOCOL_VERSION, "method": "ping" })
    )
    .expect("the request is written");
    stream.flush().expect("the request is flushed");
    let mut first = String::new();
    reader.read_line(&mut first).expect("the first answer is read");
    let first: Json = craftkit_sdk::serde_json::from_str(first.trim()).expect("JSON");
    assert_eq!(first["version"], json!(PROTOCOL_VERSION), "{first}");
    writeln!(stream, "{}", json!({ "id": 2, "method": "ping" })).expect("the request is written");
    stream.flush().expect("the request is flushed");
    let mut second = String::new();
    reader.read_line(&mut second).expect("the second answer is read");
    let second: Json = craftkit_sdk::serde_json::from_str(second.trim()).expect("JSON");
    assert_eq!(second["ok"], json!(true), "{second}");
    assert!(second.get("version").is_none(), "the first answer carried it: {second}");
}

/// A question **dropped** because another command ran is a cancelled
/// question: the next reply that mentions that command's id says it was
/// cancelled and superseded, with the kind `cancelled`, once — and then
/// the command may run again.
#[test]
fn a_dropped_question_is_reported_as_superseded() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let asked = client
        .call(Method::Execute, json!({ "command": "doc.ask", "params": { "question": "why?" } }))
        .expect("the command asks");
    assert!(asked["needs_input"].is_object(), "the command is waiting: {asked}");
    client
        .call(Method::Execute, json!({ "command": "tool.hold", "params": { "tool": "a tool" } }))
        .expect("the other command runs");
    let refused = client
        .call(
            Method::Execute,
            json!({ "command": "doc.ask", "params": { "question": "why?", "answer": "because" } }),
        )
        .expect_err("the waiting question was superseded");
    match &refused {
        ControlError::Refused { kind, message } => {
            assert_eq!(kind, "cancelled", "{refused}");
            assert!(message.contains("superseded"), "the reply says why: {message}");
            assert!(message.contains("doc.ask"), "and names the command: {message}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    let ran = client
        .call(
            Method::Execute,
            json!({ "command": "doc.ask", "params": { "question": "why?", "answer": "because" } }),
        )
        .expect("the command runs again after the cancellation is reported");
    assert_eq!(ran["changed"], json!(true), "{ran}");
    drop(client);
    drop(server);
}

/// A request is **decoded, then checked, then refused or run**: the
/// envelope is lenient (an unknown field is not an error), a name is
/// exact (an unknown parameter and a wrong kind are refused by name),
/// the check refuses rather than removes, and a refused request changes
/// nothing.
#[test]
fn a_request_is_decoded_checked_then_refused_or_run() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    // The envelope's unknown field is ignored, not refused.
    let pong = client
        .send(&json!({ "id": 1, "method": "ping", "params": {}, "future": true }).to_string())
        .expect("the ping is answered");
    assert_eq!(pong["ok"], json!(true), "the unknown envelope field is not an error: {pong}");
    let before = client.call(Method::State, json!({})).expect("the state is reported");
    // A parameter the command did not declare is refused by name.
    let refused = client
        .call(Method::Execute, json!({ "command": "tool.hold", "params": { "tool": "a", "bogus": 1 } }))
        .expect_err("the undeclared parameter is refused");
    assert!(refused.to_string().contains("bogus"), "the refusal names it: {refused}");
    // A known parameter of the wrong kind is refused by name too.
    let wrong = client
        .call(Method::Execute, json!({ "command": "tool.hold", "params": { "tool": 5 } }))
        .expect_err("the wrong kind is refused");
    assert!(wrong.to_string().contains("tool"), "the refusal names it: {wrong}");
    // The checks refused rather than removed: nothing changed.
    let after = client.call(Method::State, json!({})).expect("the state is reported");
    assert_eq!(before["nodes"], after["nodes"]);
    assert_eq!(before["history"], after["history"]);
    // And a request that passes the checks runs.
    let ran = client
        .call(Method::Execute, json!({ "command": "tool.hold", "params": { "tool": "a tool" } }))
        .expect("the checked request runs");
    assert!(ran["message"].is_string(), "{ran}");
    drop(client);
    drop(server);
}

/// The state carries the document's version, and the snapshot and the
/// patch travel over the door: a snapshot's version is the state's, a
/// change moves it, the patch names the node that was added, and a
/// version the session did not last give is refused by name.
#[test]
fn a_snapshot_and_its_patch_travel_over_the_channel() {
    let (server, address) = a_server("secret");
    let mut client = a_client(address, "secret");
    let state = client.call(Method::State, json!({})).expect("the state is reported");
    let before = state["version"].as_u64().expect("the state carries the version: {state}");
    let snapshot = client
        .call(Method::Execute, json!({ "command": "session.snapshot", "params": {} }))
        .expect("the snapshot is taken");
    let version = snapshot["data"]["version"].as_u64().expect("the snapshot carries its version");
    assert_eq!(version, before, "the snapshot is the state's version");
    assert!(snapshot["data"]["document"].is_object(), "and the document: {snapshot}");
    client
        .call(Method::Execute, json!({ "command": "core.layer.add", "params": { "name": "layer" } }))
        .expect("the layer is added");
    let patch = client
        .call(Method::Execute, json!({ "command": "session.patch", "params": { "version": version } }))
        .expect("the patch is emitted");
    assert_eq!(patch["data"]["from"], json!(version), "the patch names its base: {patch}");
    let changes = patch["data"]["changes"].as_array().expect("a list of changes");
    assert!(
        changes.iter().any(|change| change["kind"] == json!("node.added")),
        "the layer is an addition: {changes:?}"
    );
    let after = client.call(Method::State, json!({})).expect("the state is reported");
    assert!(after["version"].as_u64().expect("a version") > before, "the change moved the version: {after}");
    let refused = client
        .call(Method::Execute, json!({ "command": "session.patch", "params": { "version": version + 50 } }))
        .expect_err("a version the session did not give is refused");
    assert!(refused.to_string().contains("last gave"), "{refused}");
    drop(client);
    drop(server);
}
