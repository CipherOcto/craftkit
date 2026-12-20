//! The **sketch**: a profile of points and the constraints that hold them.
//!
//! The plan's own proof: a sketch whose constraints hold is solved to the
//! geometry it describes, and a sketch whose constraints cannot all hold is
//! refused, the solver not moving the geometry to satisfy some of them and
//! drop the rest.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked into
/// the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_solid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the solid battery.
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

/// A **solid document**.
fn a_document(session: &mut Session) -> u64 {
    let outcome =
        session.execute("solid.document.add", &json!({ "name": "the part" })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **sketch** of a document, and its id.
fn a_sketch(session: &mut Session, document: u64, name: &str, points: Json, constraints: Json) -> u64 {
    let outcome = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": name,
                "points": points,
                "constraints": constraints,
            }),
        )
        .expect("the sketch is added");
    outcome.data["id"].as_u64().expect("the sketch has an id")
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The plan's kind of a node.
fn kind_of(session: &Session, node: u64) -> String {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").kind.clone()
}

/// The stored **points** of a sketch, as a map from a name to its place.
fn stored_points(session: &Session, sketch: u64) -> Vec<(String, f64, f64)> {
    let node = session.document().node(sketch).expect("the sketch is there");
    node.data["points"]
        .as_array()
        .expect("the sketch holds its points")
        .iter()
        .map(|point| {
            (
                point["name"].as_str().expect("a point has a name").to_string(),
                point["x"].as_f64().expect("a point has an x"),
                point["y"].as_f64().expect("a point has a y"),
            )
        })
        .collect()
}

/// A sketch whose constraints hold is solved to the geometry it describes:
/// the points move to satisfy every constraint together, and the solved
/// points are written back into the sketch.
#[test]
fn a_sketch_whose_constraints_hold_is_solved_to_the_geometry_it_describes() {
    let mut session = session();
    let document = a_document(&mut session);
    let sketch = a_sketch(
        &mut session,
        document,
        "profile",
        json!([
            { "name": "a", "x": 0.0, "y": 0.0 },
            { "name": "b", "x": 10.0, "y": 2.0 },
            { "name": "c", "x": 7.0, "y": 9.0 },
        ]),
        json!([
            { "kind": "fix", "point": "a" },
            { "kind": "horizontal", "a": "a", "b": "b" },
            { "kind": "distance", "a": "a", "b": "b", "value": 30.0 },
            { "kind": "vertical", "a": "b", "b": "c" },
            { "kind": "distance_y", "a": "c", "b": "b", "value": 20.0 },
        ]),
    );
    assert_eq!(kind_of(&session, sketch), "solid.sketch", "the sketch is a node of the sketch kind");
    let document_facts = facts_of(&session, document);
    let sketches = document_facts["sketches"].as_array().expect("the document reports its sketches");
    assert_eq!(sketches.len(), 1, "the document holds the sketch");
    assert_eq!(sketches[0]["name"], json!("profile"), "by its name");
    assert_eq!(sketches[0]["points"], json!(3), "with its three points");
    assert_eq!(sketches[0]["constraints"], json!(5), "and its five constraints");

    // Before solving, the constraints do not all hold: b is not level with a
    // and is not 30 from it.
    let before = facts_of(&session, sketch);
    assert_eq!(before["holds"], json!(false), "the constraints do not hold as drawn");
    assert!(before["residual"].as_f64().expect("a residual") > 1.0, "and the residual says how far off");

    // Solving moves the geometry to the one the constraints describe:
    // a stays at the origin, b is 30 to the right on the same row, and c is
    // 20 above b in the same column.
    let outcome =
        session.execute("solid.sketch.solve", &json!({ "sketch": sketch })).expect("the sketch solves");
    assert_eq!(outcome.data["sketch"], json!(sketch), "the answer is about the sketch");
    assert_eq!(outcome.data["constraints"], json!(5), "with its five constraints");
    assert!(outcome.data["residual"].as_f64().expect("a residual") <= 1e-6, "and a residual near zero");
    let solved = stored_points(&session, sketch);
    let expected = [("a", 0.0, 0.0), ("b", 30.0, 0.0), ("c", 30.0, 20.0)];
    assert_eq!(solved.len(), expected.len(), "the sketch still has three points");
    for ((name, x, y), (want, wx, wy)) in solved.iter().zip(expected.iter()) {
        assert_eq!(name, want, "the point is named {want}");
        assert!((x - wx).abs() < 1e-6, "{name}.x is {x}, not {wx}");
        assert!((y - wy).abs() < 1e-6, "{name}.y is {y}, not {wy}");
    }
    assert_eq!(
        outcome.data["points"].as_array().expect("the answer holds its points").len(),
        3,
        "the answer reports the three solved points"
    );
    let after = facts_of(&session, sketch);
    assert_eq!(after["holds"], json!(true), "the solved sketch's constraints hold");
    assert!(after["residual"].as_f64().expect("a residual") <= 1e-6, "and its residual is near zero");

    // Solving again changes nothing: a solved sketch is already at its geometry.
    let again =
        session.execute("solid.sketch.solve", &json!({ "sketch": sketch })).expect("the sketch solves");
    assert_eq!(again.data["points"], outcome.data["points"], "the same geometry solves again");
    assert_eq!(stored_points(&session, sketch), solved, "and the stored points are unchanged");

    // A sketch with no constraints is already solved and does not move.
    let free =
        a_sketch(&mut session, document, "free", json!([{ "name": "p", "x": 2.0, "y": 3.0 }]), json!([]));
    let outcome =
        session.execute("solid.sketch.solve", &json!({ "sketch": free })).expect("the sketch solves");
    assert_eq!(
        outcome.data["points"],
        json!([{ "name": "p", "x": 2.0, "y": 3.0 }]),
        "a free point stays put"
    );
    assert_eq!(facts_of(&session, free)["holds"], json!(true), "with nothing to hold, its constraints hold");

    // And the body rebuild still ignores the sketches: a document holding
    // sketches and no features has no body.
    let refused = session
        .execute("solid.body.rebuild", &json!({ "document": document }))
        .expect_err("a document with no features has no body");
    assert!(refused.to_string().contains("needs at least one feature"), "the refusal says: {refused}");
}

/// A sketch whose constraints cannot all hold is refused, and the solver does
/// not move the geometry to satisfy some of them and drop the rest.
#[test]
fn a_sketch_whose_constraints_cannot_all_hold_is_refused_and_the_geometry_does_not_move() {
    let mut session = session();
    let document = a_document(&mut session);
    // b is 10 from a and 20 from a: both cannot hold at once.
    let clashes = a_sketch(
        &mut session,
        document,
        "clashes",
        json!([
            { "name": "a", "x": 0.0, "y": 0.0 },
            { "name": "b", "x": 10.0, "y": 0.0 },
        ]),
        json!([
            { "kind": "fix", "point": "a" },
            { "kind": "distance", "a": "a", "b": "b", "value": 10.0 },
            { "kind": "distance", "a": "a", "b": "b", "value": 20.0 },
        ]),
    );
    let before = stored_points(&session, clashes);
    let refused = session
        .execute("solid.sketch.solve", &json!({ "sketch": clashes }))
        .expect_err("a sketch whose constraints cannot all hold is refused");
    assert!(refused.to_string().contains("cannot all hold"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("clashes"), "and names the sketch: {refused}");
    // The geometry is left exactly where it was: the first distance already
    // held, and the solver did not move b to satisfy it while dropping the
    // second.
    assert_eq!(stored_points(&session, clashes), before, "the geometry did not move");
    let facts = facts_of(&session, clashes);
    assert_eq!(facts["holds"], json!(false), "the constraints still do not hold");
    let residual = facts["residual"].as_f64().expect("a residual");
    assert!((residual - 10.0).abs() < 1e-6, "the largest residual is 10, not {residual}");

    // An unknown constraint kind is refused by name, and the table is named.
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [{ "kind": "parallel", "a": "a", "b": "a" }],
            }),
        )
        .expect_err("an unknown constraint kind is refused");
    assert!(refused.to_string().contains("not a kind of constraint"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("parallel"), "and names the kind: {refused}");
    assert!(
        refused
            .to_string()
            .contains("fix, coincident, horizontal, vertical, distance, distance_x, distance_y"),
        "and the kinds the table holds: {refused}"
    );

    // A missing field, an unknown field, a point the sketch does not hold and
    // a constraint between one point and itself are refused by name.
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [{ "a": "a", "b": "a" }],
            }),
        )
        .expect_err("a constraint without a kind is refused");
    assert!(refused.to_string().contains("a constraint has a kind"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [{ "kind": "coincident", "a": "a", "b": "zz" }],
            }),
        )
        .expect_err("a constraint naming an unknown point is refused");
    assert!(
        refused.to_string().contains("there is no point named `zz` in the sketch"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [{ "kind": "distance", "a": "a", "b": "a", "value": 5.0 }],
            }),
        )
        .expect_err("a constraint between one point and itself is refused");
    assert!(refused.to_string().contains("and these are one"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [{ "kind": "fix", "point": "a", "value": 1.0 }],
            }),
        )
        .expect_err("an unknown value of a constraint is refused");
    assert!(
        refused.to_string().contains("`value` is not one of the values of a fix"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }, { "name": "b", "x": 1.0, "y": 0.0 }],
                "constraints": [{ "kind": "distance", "a": "a", "b": "b", "value": 0.0 }],
            }),
        )
        .expect_err("a dimension of zero is refused");
    assert!(refused.to_string().contains("above zero"), "the refusal says: {refused}");

    // A point that is not a number, a missing coordinate, an unknown value
    // and a second point of the same name are refused by name.
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": "zero", "y": 0.0 }],
                "constraints": [],
            }),
        )
        .expect_err("a point whose x is not a number is refused");
    assert!(refused.to_string().contains("`x` is not a number"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0 }],
                "constraints": [],
            }),
        )
        .expect_err("a point without a y is refused");
    assert!(refused.to_string().contains("needs `y`"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0, "z": 1.0 }],
                "constraints": [],
            }),
        )
        .expect_err("an unknown value of a point is refused");
    assert!(
        refused.to_string().contains("`z` is not one of the values of a point"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "bad",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }, { "name": "a", "x": 1.0, "y": 1.0 }],
                "constraints": [],
            }),
        )
        .expect_err("a second point of the same name is refused");
    assert!(refused.to_string().contains("already has a point named `a`"), "the refusal says: {refused}");

    // A sketch needs a name, and a second sketch of the same name is refused.
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "  ",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [],
            }),
        )
        .expect_err("a sketch without a name is refused");
    assert!(refused.to_string().contains("a sketch has a name"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": document,
                "name": "clashes",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [],
            }),
        )
        .expect_err("a second sketch of the same name is refused");
    assert!(
        refused.to_string().contains("already has a sketch named `clashes`"),
        "the refusal says: {refused}"
    );

    // A node that is not a document and a node that is not a sketch are refused.
    let refused = session
        .execute(
            "solid.sketch.add",
            &json!({
                "document": clashes,
                "name": "other",
                "points": [{ "name": "a", "x": 0.0, "y": 0.0 }],
                "constraints": [],
            }),
        )
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let refused = session
        .execute("solid.sketch.solve", &json!({ "sketch": document }))
        .expect_err("a node that is not a sketch is refused");
    assert!(refused.to_string().contains("and not a sketch"), "the refusal says: {refused}");
    let refused = session
        .execute("solid.sketch.solve", &json!({ "sketch": 999_999 }))
        .expect_err("a sketch that does not exist is refused");
    assert!(refused.to_string().contains("there is no sketch `999999`"), "the refusal says: {refused}");
}
