//! The **body** of a solid: the result of its feature list, rebuilt from the
//! list and never stored as a shape.
//!
//! The plan's own proof: the same list rebuilds the same body, changing a
//! feature changes the body, a feature list that cannot be built is refused
//! rather than half-built, and the body is never stored as a shape.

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

/// A **feature** of a document, and its id.
fn a_feature(session: &mut Session, document: u64, kind: &str, name: &str, values: Json) -> u64 {
    let outcome = session
        .execute(
            "solid.feature.add",
            &json!({ "document": document, "kind": kind, "name": name, "values": values }),
        )
        .expect("the feature is added");
    outcome.data["id"].as_u64().expect("the feature has an id")
}

/// The **body** the document rebuilds.
fn rebuilt(session: &mut Session, document: u64) -> Json {
    session.execute("solid.body.rebuild", &json!({ "document": document })).expect("the body rebuilds").data
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The plan's number of a body fact.
fn number(value: &Json, key: &str) -> f64 {
    value.get(key).and_then(|number| number.as_f64()).expect("the fact is a number")
}

/// The body of a box and a cylinder is rebuilt from the feature list, the
/// same list rebuilds the same body, and changing a feature changes the body.
#[test]
fn the_body_is_rebuilt_from_its_feature_list_and_changing_a_feature_changes_it() {
    let mut session = session();
    let document = a_document(&mut session);
    let block = a_feature(
        &mut session,
        document,
        "box",
        "block",
        json!({ "length": 10.0, "width": 20.0, "height": 5.0 }),
    );
    a_feature(&mut session, document, "cylinder", "pin", json!({ "radius": 2.0, "height": 10.0, "z": 5.0 }));
    let kind = session
        .evaluate()
        .items
        .into_iter()
        .find(|item| item.node == document)
        .map(|item| item.kind)
        .expect("the document is in the plan");
    assert_eq!(kind, "solid.document", "the document is a node of the document kind");
    let feature_kind = session
        .evaluate()
        .items
        .into_iter()
        .find(|item| item.node == block)
        .map(|item| item.kind)
        .expect("the feature is in the plan");
    assert_eq!(feature_kind, "solid.feature", "a feature is a node of the feature kind");
    // The document's facts report its features as they were added.
    let facts = facts_of(&session, document);
    let features = facts["features"].as_array().expect("the document reports its features");
    assert_eq!(features.len(), 2, "the document holds two features");
    assert_eq!(features[0]["name"], json!("block"), "the first is the box");
    assert_eq!(features[0]["kind"], json!("box"), "with its kind");
    assert_eq!(features[0]["values"]["length"], json!(10.0), "and its values");
    assert_eq!(features[1]["name"], json!("pin"), "the second is the cylinder");
    assert_eq!(features[1]["kind"], json!("cylinder"), "with its kind");

    // The body: the box and the cylinder, their volumes and areas summed,
    // and their bounds united.
    let body = rebuilt(&mut session, document);
    assert_eq!(body["document"], json!(document), "the body is the document's");
    assert_eq!(body["features"], json!(2), "there are two features");
    assert_eq!(body["solids"].as_array().expect("the body has solids").len(), 2, "and two solids");
    // 10 * 20 * 5 = 1000, and pi * 2^2 * 10 = 125.663706...
    let volume = number(&body, "volume");
    assert!((volume - (1000.0 + 40.0 * std::f64::consts::PI)).abs() < 1e-9, "the volume is {volume}");
    // 2 * (200 + 50 + 100) = 700, and 2*pi*4 + 2*pi*2*10 = 48*pi = 150.796447...,
    let area = number(&body, "area");
    assert!((area - (700.0 + 48.0 * std::f64::consts::PI)).abs() < 1e-9, "the area is {area}");
    assert_eq!(body["bounds"]["min"], json!([-2.0, -2.0, 0.0]), "the bounds are the union of the solids'");
    assert_eq!(body["bounds"]["max"], json!([10.0, 20.0, 15.0]), "from the lowest corner to the highest");

    // The same list rebuilds the same body.
    let again = rebuilt(&mut session, document);
    assert_eq!(body, again, "the same feature list rebuilds the same body");
    assert_eq!(facts_of(&session, document)["body"], body, "and the facts report the body the list rebuilds");

    // Changing a feature changes the body: a longer block is a bigger body.
    session
        .execute(
            "solid.feature.set",
            &json!({
                "feature": block,
                "values": { "length": 20.0, "width": 20.0, "height": 5.0 },
            }),
        )
        .expect("the feature is changed");
    let after = rebuilt(&mut session, document);
    let changed = number(&after, "volume");
    assert!((changed - (2000.0 + 40.0 * std::f64::consts::PI)).abs() < 1e-9, "the volume is {changed}");
    assert!(changed > volume, "the longer block is a bigger body");
    assert_eq!(after["bounds"]["max"], json!([20.0, 20.0, 15.0]), "and the bounds grew with it");
    assert_eq!(
        facts_of(&session, block)["values"]["length"],
        json!(20.0),
        "the feature's facts report the new length"
    );

    // The body is never stored as a shape: the document holds no body, and
    // the features hold no derived fact.
    let held = session.document().node(document).expect("the document is there");
    assert!(held.data.get("body").is_none(), "the document does not store the body");
    assert!(held.data.get("volume").is_none(), "nor its volume");
    for node in session.document().walk() {
        if node.kind == craftkit_plugin_solid::FEATURE_KIND {
            assert!(node.data.get("volume").is_none(), "a feature does not store its volume");
            assert!(node.data.get("bounds").is_none(), "nor its bounds");
            assert_eq!(
                node.data.as_object().map(|map| map.len()),
                Some(2),
                "a feature holds only its kind and values"
            );
        }
    }
}

/// A feature list that **cannot be built** is refused, and nothing is
/// half-built.
#[test]
fn a_feature_list_that_cannot_be_built_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    // An empty list has no body.
    let refused = session
        .execute("solid.body.rebuild", &json!({ "document": document }))
        .expect_err("an empty feature list is refused");
    assert!(refused.to_string().contains("needs at least one feature"), "the refusal says: {refused}");

    // An unknown kind is refused by name, and the table is named.
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": document,
                "kind": "sphere",
                "name": "ball",
                "values": { "radius": 2.0 },
            }),
        )
        .expect_err("an unknown kind is refused");
    assert!(refused.to_string().contains("not a kind of feature"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("sphere"), "and names the kind: {refused}");
    assert!(refused.to_string().contains("box, cylinder"), "and the kinds the table holds: {refused}");

    // A missing value, an unknown value, a length that is not above zero and
    // a value that is not a number are refused by name.
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": document,
                "kind": "box",
                "name": "block",
                "values": { "length": 10.0, "width": 20.0 },
            }),
        )
        .expect_err("a box without a height is refused");
    assert!(refused.to_string().contains("needs `height`"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": document,
                "kind": "box",
                "name": "block",
                "values": { "length": 10.0, "width": 20.0, "height": 5.0, "depth": 1.0 },
            }),
        )
        .expect_err("an unknown value is refused");
    assert!(
        refused.to_string().contains("`depth` is not one of the values of a box"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": document,
                "kind": "cylinder",
                "name": "pin",
                "values": { "radius": 0.0, "height": 10.0 },
            }),
        )
        .expect_err("a radius of zero is refused");
    assert!(refused.to_string().contains("above zero"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": document,
                "kind": "box",
                "name": "block",
                "values": { "length": "10", "width": 20.0, "height": 5.0 },
            }),
        )
        .expect_err("a length that is not a number is refused");
    assert!(refused.to_string().contains("`length` is not a number"), "the refusal says: {refused}");

    // A node that is not a document, and a node that is not a feature, are
    // refused.
    let block = a_feature(
        &mut session,
        document,
        "box",
        "block",
        json!({ "length": 10.0, "width": 20.0, "height": 5.0 }),
    );
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": block,
                "kind": "box",
                "name": "other",
                "values": { "length": 1.0, "width": 1.0, "height": 1.0 },
            }),
        )
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.feature.set",
            &json!({ "feature": document, "values": { "length": 1.0, "width": 1.0, "height": 1.0 } }),
        )
        .expect_err("a node that is not a feature is refused");
    assert!(refused.to_string().contains("and not a feature"), "the refusal says: {refused}");
    // A second feature of the same name is refused.
    let refused = session
        .execute(
            "solid.feature.add",
            &json!({
                "document": document,
                "kind": "box",
                "name": "block",
                "values": { "length": 1.0, "width": 1.0, "height": 1.0 },
            }),
        )
        .expect_err("a second feature of the same name is refused");
    assert!(
        refused.to_string().contains("already has a feature named `block`"),
        "the refusal says: {refused}"
    );

    // A set whose values do not build is refused, and the feature is left as
    // it was.
    let refused = session
        .execute(
            "solid.feature.set",
            &json!({ "feature": block, "values": { "length": -5.0, "width": 20.0, "height": 5.0 } }),
        )
        .expect_err("a negative length is refused");
    assert!(refused.to_string().contains("above zero"), "the refusal says: {refused}");
    assert_eq!(facts_of(&session, block)["values"]["length"], json!(10.0), "and the feature is as it was");

    // A document with no features reports no body, and says why: the list
    // that cannot be built is refused and nothing is half-built.
    let empty = a_document(&mut session);
    let facts = facts_of(&session, empty);
    assert_eq!(facts["body"], Json::Null, "an empty list has no body");
    assert!(
        facts["error"].as_str().map(|error| error.contains("needs at least one feature")).unwrap_or(false),
        "and the reason is said"
    );
}
