//! **Connectors**: a line routed between two points or two ports.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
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

/// A **rectangle**, and its id.
fn rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    outcome.data["id"].as_u64().expect("the rectangle has an id")
}

/// A **connector**, and its id.
fn connector(session: &mut Session, params: Json) -> u64 {
    let outcome = session.execute("vector.connector.create", &params).expect("the connector is made");
    outcome.data["id"].as_u64().expect("the connector has an id")
}

/// What `vector.connector.get` says about a connector.
fn get(session: &mut Session, id: u64) -> Json {
    session.execute("vector.connector.get", &json!({ "id": id })).expect("the connector is read").data
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: Json) -> String {
    session.execute(command, &params).expect_err("the command is refused").to_string()
}

/// A **straight** connector between two free points reports its ends.
#[test]
fn a_straight_connector_between_free_points_reports_its_ends() {
    let mut session = session();
    let id = connector(&mut session, json!({ "start": [10.0, 20.0], "end": [100.0, 20.0] }));
    let read = get(&mut session, id);
    assert_eq!(read["route"], json!("straight"));
    assert_eq!(read["start"], json!([10.0, 20.0]));
    assert_eq!(read["end"], json!([100.0, 20.0]));
    assert_eq!(read["points"], json!([[10.0, 20.0], [100.0, 20.0]]));
    assert_eq!(read["arrow"], json!(false));
    let node = session.document().node(id).expect("the connector is there");
    assert_eq!(node.kind, "vector.connector");
}

/// An end bound to a **port** sits on the side of the path's place, and
/// **follows the path** when it moves.
#[test]
fn a_bound_end_follows_the_path_it_is_on() {
    let mut session = session();
    let rect = rectangle(&mut session, 0.0, 0.0, 100.0, 40.0);
    let id = connector(
        &mut session,
        json!({ "start": [300.0, 100.0], "end": { "object": rect, "port": "right" } }),
    );
    let read = get(&mut session, id);
    assert_eq!(read["end"], json!({ "object": rect, "port": "right" }));
    assert_eq!(read["points"], json!([[300.0, 100.0], [100.0, 20.0]]));
    // The path moves fifty across: the right port moves with it.
    session
        .execute("vector.path.transform", &json!({ "path": rect, "matrix": [1.0, 0.0, 0.0, 1.0, 50.0, 0.0] }))
        .expect("the path moves");
    let read = get(&mut session, id);
    assert_eq!(read["points"], json!([[300.0, 100.0], [150.0, 20.0]]));
    // The plan derives the same route for the connector's node.
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == id).expect("the plan has the connector");
    assert_eq!(item.value["points"], json!([[300.0, 100.0], [150.0, 20.0]]));
}

/// Every **port** is on its side of the place, and the centre is in the
/// middle.
#[test]
fn every_port_is_on_its_side() {
    let mut session = session();
    let rect = rectangle(&mut session, 0.0, 0.0, 100.0, 40.0);
    let expected = [
        ("top", [50.0, 0.0]),
        ("right", [100.0, 20.0]),
        ("bottom", [50.0, 40.0]),
        ("left", [0.0, 20.0]),
        ("center", [50.0, 20.0]),
    ];
    for (port, point) in expected {
        let id = connector(
            &mut session,
            json!({ "start": [300.0, 100.0], "end": { "object": rect, "port": port } }),
        );
        let read = get(&mut session, id);
        assert_eq!(read["points"][1], json!(point), "the {port} port is at {point:?}");
    }
}

/// The **curved** and **elbow** routes are accepted and reported, and an
/// arrowhead is remembered.
#[test]
fn the_routes_and_the_arrow_are_reported() {
    let mut session = session();
    let curved = connector(
        &mut session,
        json!({ "start": [0.0, 0.0], "end": [100.0, 100.0], "route": "curved", "arrow": true }),
    );
    let read = get(&mut session, curved);
    assert_eq!(read["route"], json!("curved"));
    assert_eq!(read["arrow"], json!(true));
    assert_eq!(read["points"], json!([[0.0, 0.0], [100.0, 100.0]]));

    let rect = rectangle(&mut session, 0.0, 0.0, 100.0, 40.0);
    let elbow = connector(
        &mut session,
        json!({ "start": { "object": rect, "port": "right" }, "end": [300.0, 200.0], "route": "elbow" }),
    );
    let read = get(&mut session, elbow);
    assert_eq!(read["route"], json!("elbow"));
    assert_eq!(read["points"], json!([[100.0, 20.0], [300.0, 200.0]]));
}

/// An unknown route, an unknown port, an object that is not a path, two
/// equal ends and a node that is not a connector are refused by name.
#[test]
fn the_refusals_are_by_name() {
    let mut session = session();
    let rect = rectangle(&mut session, 0.0, 0.0, 100.0, 40.0);
    let message = error(
        &mut session,
        "vector.connector.create",
        json!({ "start": [0.0, 0.0], "end": [10.0, 10.0], "route": "spiral" }),
    );
    assert!(message.contains("spiral"), "the route is named: {message}");
    let message = error(
        &mut session,
        "vector.connector.create",
        json!({ "start": [0.0, 0.0], "end": { "object": rect, "port": "sideways" } }),
    );
    assert!(message.contains("sideways"), "the port is named: {message}");
    let message = error(
        &mut session,
        "vector.connector.create",
        json!({ "start": [0.0, 0.0], "end": { "object": 9999, "port": "top" } }),
    );
    assert!(message.contains("9999"), "the missing object is named: {message}");
    let made = connector(&mut session, json!({ "start": [0.0, 0.0], "end": [10.0, 10.0] }));
    let message = error(
        &mut session,
        "vector.connector.create",
        json!({ "start": [0.0, 0.0], "end": { "object": made, "port": "top" } }),
    );
    assert!(message.contains("vector path"), "a connector is not a path to bind to: {message}");
    let message =
        error(&mut session, "vector.connector.create", json!({ "start": [5.0, 5.0], "end": [5.0, 5.0] }));
    assert!(message.contains("different positions"), "the ends must differ: {message}");
    let message = error(&mut session, "vector.connector.get", json!({ "id": rect }));
    assert!(message.contains("not a connector"), "a path is not a connector: {message}");
}
