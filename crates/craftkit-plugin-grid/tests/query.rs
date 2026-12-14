//! The **connection**: a named link to another file on disk, and the
//! value it last read.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_grid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the grid battery.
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

/// A **workbook**.
fn a_workbook(session: &mut Session) -> u64 {
    session.execute("grid.workbook.add", &json!({ "name": "the book" })).expect("the workbook is added").data
        ["id"]
        .as_u64()
        .expect("the workbook has an id")
}

/// A **file on disk** with some text in it, taken back when the thread
/// that asked for it ends.
fn a_file(name: &str, text: &str) -> String {
    let path = craftkit_scratch::file(&format!("craftkit-v2-query-{name}.txt")).expect("the scratch is made");
    std::fs::write(&path, text).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// **A connection names a file on disk and holds the value it last
/// read.**
#[test]
fn a_connection_holds_the_value_it_read() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let path = a_file("read", "the first value");
    let outcome = session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": "the link", "path": path }))
        .expect("the connection is added");
    let connection = outcome.data["id"].as_u64().expect("the connection has an id");
    let node = session.document().node(connection).expect("the connection is there");
    assert_eq!(node.kind, "grid.connection", "a connection is a node of its own kind");
    assert_eq!(node.name, "the link", "the connection is called what it was called");
    assert_eq!(node.data["value"], json!("the first value"), "it holds the value it read");
}

/// **A refresh re-reads the file, and the value is the new one.**
#[test]
fn a_refresh_reads_the_file_again() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let path = a_file("refresh", "the first value");
    let outcome = session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": "the link", "path": path }))
        .expect("the connection is added");
    let connection = outcome.data["id"].as_u64().expect("the connection has an id");
    // The file changes.
    std::fs::write(&path, "the second value").expect("the file is written");
    session
        .execute("grid.query.refresh", &json!({ "connection": connection }))
        .expect("the connection is refreshed");
    let node = session.document().node(connection).expect("the connection is there");
    assert_eq!(node.data["value"], json!("the second value"), "the value is the new one");
}

/// **A link whose file is gone is refused by name, and the connection
/// keeps the value it last read.**
#[test]
fn a_link_whose_file_is_gone_is_refused_by_name() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let path = a_file("gone", "the value");
    let outcome = session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": "the link", "path": path }))
        .expect("the connection is added");
    let connection = outcome.data["id"].as_u64().expect("the connection has an id");
    // The file goes away.
    std::fs::remove_file(&path).expect("the file is taken away");
    let failure = session
        .execute("grid.query.refresh", &json!({ "connection": connection }))
        .expect_err("the file is gone");
    let message = failure.to_string();
    assert!(message.contains("the link"), "the refusal names the connection: {message}");
    // The value the connection read is still the value it holds.
    let node = session.document().node(connection).expect("the connection is there");
    assert_eq!(node.data["value"], json!("the value"), "the value it read is still held");
}

/// **The tree fetches nothing from the network: a path that names the
/// network is refused by name.**
#[test]
fn a_path_that_names_the_network_is_refused() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let failure = session
        .execute(
            "grid.query.add",
            &json!({ "workbook": workbook, "name": "the link", "path": "https://example.com/data.csv" }),
        )
        .expect_err("the network is refused");
    let message = failure.to_string();
    assert!(message.contains("network"), "the refusal says why: {message}");
}

/// **A name that is already taken is refused by name.**
#[test]
fn a_name_that_is_taken_is_refused() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let path = a_file("taken", "the value");
    session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": "the link", "path": path }))
        .expect("the connection is added");
    let failure = session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": "the link", "path": path }))
        .expect_err("the name is taken");
    assert!(failure.to_string().contains("the link"), "the refusal names it: {failure}");
}

/// **The connections of a workbook are read, and a connection taken away
/// is gone.**
#[test]
fn the_connections_are_read_and_one_is_taken_away() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let path = a_file("listed", "the value");
    let outcome = session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": "the link", "path": path }))
        .expect("the connection is added");
    let connection = outcome.data["id"].as_u64().expect("the connection has an id");
    let listed = session
        .execute("grid.query.list", &json!({ "workbook": workbook }))
        .expect("the connections are read");
    let connections = listed.data["connections"].as_array().expect("the connections are there");
    assert_eq!(connections.len(), 1, "there is one connection: {listed:?}");
    assert_eq!(connections[0]["name"], json!("the link"), "it is called what it was called");
    session
        .execute("grid.query.remove", &json!({ "connection": connection }))
        .expect("the connection is taken away");
    assert!(session.document().node(connection).is_none(), "the connection is gone");
}

/// **The bounds of the connection are the tree's own.**
#[test]
fn the_bounds_of_a_connection_are_named() {
    // The bound of the file is named, and the file the tree reads is
    // inside it.
    let bound = craftkit_plugin_grid::query::MAX_QUERY_BYTES;
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let path = a_file("bounded", "the value");
    let size = std::fs::metadata(&path).expect("the file is there").len();
    assert!(size <= bound, "the file the tree reads is inside the bound: {size} <= {bound}");
    // A name that is too long is refused.
    let long = "a".repeat(craftkit_plugin_grid::query::MAX_QUERY_NAME + 1);
    let failure = session
        .execute("grid.query.add", &json!({ "workbook": workbook, "name": long, "path": path }))
        .expect_err("the name is too long");
    assert!(
        failure.to_string().contains(&craftkit_plugin_grid::query::MAX_QUERY_NAME.to_string()),
        "the refusal names the bound: {failure}"
    );
}
