//! The **assembly**: an assembly holds its occurrences and its joints, a
//! motion study moves the occurrences it names, the interference check
//! reports a real overlap, the mass properties match the geometry, and a
//! joint that cannot be satisfied is refused.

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
fn a_document(session: &mut Session, name: &str) -> u64 {
    let outcome =
        session.execute("solid.document.add", &json!({ "name": name })).expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **feature** of a document.
fn a_feature(session: &mut Session, document: u64, kind: &str, name: &str, values: Json) -> u64 {
    let outcome = session
        .execute(
            "solid.feature.add",
            &json!({ "document": document, "kind": kind, "name": name, "values": values }),
        )
        .expect("the feature is added");
    outcome.data["id"].as_u64().expect("the feature has an id")
}

/// A **component document**: a solid document holding one box.
fn a_box_component(session: &mut Session, name: &str, size: f64) -> u64 {
    let document = a_document(session, name);
    a_feature(session, document, "box", name, json!({ "length": size, "width": size, "height": size }));
    document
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

/// The number of nodes of a kind in the document.
fn count_of(session: &Session, kind: &str) -> usize {
    session.document().walk().filter(|node| node.kind == kind).count()
}

/// The **place** of an occurrence in a study's poses.
fn pose(facts: &Json, study: usize, occurrence: &str) -> [f64; 3] {
    let poses = facts["studies"][study]["poses"].as_array().expect("the study reports its poses");
    let pose = poses
        .iter()
        .find(|pose| pose["occurrence"] == json!(occurrence))
        .expect("the occurrence is in the poses");
    let place = pose["place"].as_array().expect("a place is a list");
    [place[0].as_f64().expect("x"), place[1].as_f64().expect("y"), place[2].as_f64().expect("z")]
}

/// Whether two numbers agree to a tolerance.
fn close(one: f64, other: f64, tolerance: f64) -> bool {
    (one - other).abs() <= tolerance
}

/// The number of a fact.
fn number(value: &Json) -> f64 {
    value.as_f64().expect("the fact is a number")
}

/// **An assembly** holds its occurrences and its joints, its motion study
/// moves the occurrences it names, and its mass properties match the
/// geometry.
#[test]
fn an_assembly_holds_its_occurrences_and_joints_and_a_study_moves_what_it_names() {
    let mut session = session();
    let block = a_box_component(&mut session, "block", 10.0);
    let pin = a_box_component(&mut session, "pin", 2.0);
    let room = a_document(&mut session, "the room");
    let outcome = session
        .execute(
            "solid.assembly.build",
            &json!({
                "document": room,
                "name": "the rig",
                "occurrences": [
                    { "name": "a", "component": block },
                    { "name": "b", "component": pin, "x": 20.0 },
                ],
                "joints": [
                    { "name": "slide", "kind": "prismatic", "from": "a", "to": "b", "axis": "x" },
                ],
                "studies": [
                    { "name": "open", "joint": "slide", "value": 4.0 },
                ],
            }),
        )
        .expect("the assembly is built");
    let assembly = outcome.data["id"].as_u64().expect("the assembly has an id");
    assert_eq!(kind_of(&session, assembly), "solid.assembly", "the assembly is a node of the assembly kind");
    assert_eq!(outcome.data["occurrences"], json!(2), "with two occurrences");
    assert_eq!(outcome.data["joints"], json!(1), "one joint");
    assert_eq!(outcome.data["studies"], json!(1), "and one study");

    let facts = facts_of(&session, assembly);
    assert_eq!(facts["error"], json!(null), "the assembly holds");
    let occurrences = facts["occurrences"].as_array().expect("the facts report the occurrences");
    assert_eq!(occurrences.len(), 2, "there are two occurrences");
    assert_eq!(occurrences[0]["name"], json!("a"), "the first is a");
    assert!(close(number(&occurrences[0]["volume"]), 1000.0, 1e-9), "of a thousand cubic millimetres");
    assert!(close(number(&occurrences[0]["area"]), 600.0, 1e-9), "and its surface area");
    assert_eq!(occurrences[0]["place"], json!([0.0, 0.0, 0.0]), "at the origin");
    assert_eq!(occurrences[0]["bounds"]["min"], json!([0.0, 0.0, 0.0]), "with its bounds");
    assert_eq!(occurrences[0]["bounds"]["max"], json!([10.0, 10.0, 10.0]), "on both sides");
    assert_eq!(occurrences[0]["centre"], json!([5.0, 5.0, 5.0]), "and its centre");
    assert_eq!(occurrences[1]["name"], json!("b"), "the second is b");
    assert_eq!(occurrences[1]["place"], json!([20.0, 0.0, 0.0]), "placed at twenty along x");
    assert_eq!(occurrences[1]["bounds"]["min"], json!([20.0, 0.0, 0.0]), "with its placed bounds");
    assert_eq!(occurrences[1]["bounds"]["max"], json!([22.0, 2.0, 2.0]), "on both sides");
    assert_eq!(occurrences[1]["centre"], json!([21.0, 1.0, 1.0]), "and its placed centre");

    // The mass properties: the sum of the placed bodies, the mass at unit
    // density and the volume-weighted centre.
    assert!(close(number(&facts["volume"]), 1008.0, 1e-9), "the volume is the sum");
    assert!(close(number(&facts["mass"]), 1008.0, 1e-9), "the mass at unit density is the volume");
    assert!(close(number(&facts["area"]), 624.0, 1e-9), "the area is the sum");
    assert_eq!(facts["bounds"]["min"], json!([0.0, 0.0, 0.0]), "the bounds are the union");
    assert_eq!(facts["bounds"]["max"], json!([22.0, 10.0, 10.0]), "of the placed occurrences");
    let centre = facts["centre"].as_array().expect("the centre is a list");
    assert!(close(number(&centre[0]), (1000.0 * 5.0 + 8.0 * 21.0) / 1008.0, 1e-9), "the centre's x");
    assert!(close(number(&centre[1]), (1000.0 * 5.0 + 8.0 * 1.0) / 1008.0, 1e-9), "the centre's y");
    assert!(close(number(&centre[2]), (1000.0 * 5.0 + 8.0 * 1.0) / 1008.0, 1e-9), "the centre's z");
    assert_eq!(facts["contacts"], json!([]), "the two do not touch");
    assert_eq!(facts["interference"], json!([]), "and do not overlap");

    // The joint and the study: the study moves the occurrence its joint names.
    assert_eq!(facts["joints"][0]["name"], json!("slide"), "the joint is named");
    assert_eq!(facts["joints"][0]["kind"], json!("prismatic"), "and is prismatic");
    assert_eq!(facts["joints"][0]["from"], json!("a"), "from a");
    assert_eq!(facts["joints"][0]["to"], json!("b"), "to b");
    assert_eq!(facts["joints"][0]["axis"], json!("x"), "along x");
    assert!(close(number(&facts["joints"][0]["value"]), 0.0, 1e-9), "at rest at zero");
    assert_eq!(facts["studies"][0]["name"], json!("open"), "the study is named");
    assert_eq!(facts["studies"][0]["joint"], json!("slide"), "and names its joint");
    assert!(close(number(&facts["studies"][0]["value"]), 4.0, 1e-9), "and its value");
    assert_eq!(pose(&facts, 0, "a"), [0.0, 0.0, 0.0], "the study leaves a where it is");
    assert_eq!(pose(&facts, 0, "b"), [24.0, 0.0, 0.0], "and moves b by the study's value");

    // A joint's own value moves its occurrence at rest, and a study sets the
    // joint to its own value.
    let outcome = session
        .execute(
            "solid.assembly.build",
            &json!({
                "document": room,
                "name": "the rest rig",
                "occurrences": [
                    { "name": "a", "component": block },
                    { "name": "b", "component": pin, "x": 20.0 },
                ],
                "joints": [
                    { "name": "slide", "kind": "prismatic", "from": "a", "to": "b", "axis": "x", "value": 2.0 },
                ],
                "studies": [
                    { "name": "closed", "joint": "slide", "value": 1.0 },
                ],
            }),
        )
        .expect("the assembly at rest is built");
    let rest = outcome.data["id"].as_u64().expect("the assembly has an id");
    let facts = facts_of(&session, rest);
    assert_eq!(facts["occurrences"][1]["place"], json!([22.0, 0.0, 0.0]), "the joint moves b at rest");
    assert_eq!(pose(&facts, 0, "b"), [21.0, 0.0, 0.0], "and the study sets the joint to its value");
}

/// **Interference** is a real overlap, a **contact** is a touch, the **mass
/// properties** match the geometry, and a joint that cannot be satisfied is
/// refused.
#[test]
fn interference_reports_a_real_overlap_and_a_joint_that_cannot_be_satisfied_is_refused() {
    let mut session = session();
    let big = a_box_component(&mut session, "big", 10.0);
    let small = a_box_component(&mut session, "small", 2.0);
    let room = a_document(&mut session, "the room");
    let side = a_document(&mut session, "side");
    let big_feature =
        a_feature(&mut session, side, "box", "marker", json!({ "length": 1.0, "width": 1.0, "height": 1.0 }));
    let outcome = session
        .execute(
            "solid.assembly.build",
            &json!({
                "document": room,
                "name": "the overlap",
                "occurrences": [
                    { "name": "a", "component": big },
                    { "name": "b", "component": small, "x": 5.0, "y": 5.0, "z": 5.0 },
                    { "name": "c", "component": big, "x": 10.0 },
                ],
                "joints": [],
                "studies": [],
            }),
        )
        .expect("the assembly is built");
    let assembly = outcome.data["id"].as_u64().expect("the assembly has an id");
    let facts = facts_of(&session, assembly);
    assert_eq!(facts["error"], json!(null), "the assembly holds");

    // The interference: a and b overlap in a real volume.
    let interference = facts["interference"].as_array().expect("the facts report interference");
    assert_eq!(interference.len(), 1, "one pair overlaps");
    assert_eq!(interference[0]["a"], json!("a"), "a and");
    assert_eq!(interference[0]["b"], json!("b"), "b");
    assert!(close(number(&interference[0]["volume"]), 8.0, 1e-9), "in a volume of eight");
    assert_eq!(interference[0]["bounds"]["min"], json!([5.0, 5.0, 5.0]), "where they overlap");
    assert_eq!(interference[0]["bounds"]["max"], json!([7.0, 7.0, 7.0]), "on both sides");

    // The contact: a and c touch on the plane x = 10.
    let contacts = facts["contacts"].as_array().expect("the facts report contacts");
    assert_eq!(contacts.len(), 1, "one pair touches");
    assert_eq!(contacts[0]["a"], json!("a"), "a and");
    assert_eq!(contacts[0]["b"], json!("c"), "c");
    assert!(close(number(&contacts[0]["area"]), 100.0, 1e-9), "over an area of a hundred");

    // The mass properties: the three placed bodies.
    assert!(close(number(&facts["volume"]), 2008.0, 1e-9), "the volume is the sum");
    assert!(close(number(&facts["mass"]), 2008.0, 1e-9), "the mass is the volume");
    assert_eq!(facts["bounds"]["min"], json!([0.0, 0.0, 0.0]), "the bounds are the union");
    assert_eq!(facts["bounds"]["max"], json!([20.0, 10.0, 10.0]), "of the three");
    let centre = facts["centre"].as_array().expect("the centre is a list");
    assert!(
        close(number(&centre[0]), (1000.0 * 5.0 + 8.0 * 6.0 + 1000.0 * 15.0) / 2008.0, 1e-9),
        "the centre's x"
    );
    assert!(
        close(number(&centre[1]), (1000.0 * 5.0 + 8.0 * 6.0 + 1000.0 * 5.0) / 2008.0, 1e-9),
        "the centre's y"
    );

    // Every refusal below writes no assembly.
    let before = count_of(&session, "solid.assembly");
    let refused =
        |session: &mut Session, description: &str, occurrences: Json, joints: Json, studies: Json| {
            let outcome = session.execute(
                "solid.assembly.build",
                &json!({
                    "document": room,
                    "name": description,
                    "occurrences": occurrences,
                    "joints": joints,
                    "studies": studies,
                }),
            );
            outcome.expect_err("the assembly is refused").to_string()
        };
    let pair = json!([
        { "name": "a", "component": big },
        { "name": "b", "component": small, "x": 20.0 },
    ]);
    let refused_message = refused(
        &mut session,
        "ghost joint",
        pair.clone(),
        json!([{ "name": "j", "kind": "fixed", "from": "a", "to": "ghost" }]),
        json!([]),
    );
    assert!(refused_message.contains("no such occurrence"), "an unknown occurrence: {refused_message}");
    let refused_message = refused(
        &mut session,
        "self joint",
        pair.clone(),
        json!([{ "name": "j", "kind": "fixed", "from": "a", "to": "a" }]),
        json!([]),
    );
    assert!(refused_message.contains("to itself"), "a joint to itself: {refused_message}");
    let refused_message = refused(
        &mut session,
        "revolute joint",
        pair.clone(),
        json!([{ "name": "j", "kind": "revolute", "from": "a", "to": "b" }]),
        json!([]),
    );
    assert!(refused_message.contains("not a kind of joint"), "an unknown kind: {refused_message}");
    let refused_message = refused(
        &mut session,
        "fixed value",
        pair.clone(),
        json!([{ "name": "j", "kind": "fixed", "from": "a", "to": "b", "value": 1.0 }]),
        json!([]),
    );
    assert!(refused_message.contains("has no value"), "a fixed joint with a value: {refused_message}");
    let refused_message = refused(
        &mut session,
        "two slides",
        pair.clone(),
        json!([
            { "name": "one", "kind": "prismatic", "from": "a", "to": "b", "axis": "x" },
            { "name": "two", "kind": "prismatic", "from": "a", "to": "b", "axis": "x" },
        ]),
        json!([]),
    );
    assert!(refused_message.contains("cannot both hold"), "two joints on one axis: {refused_message}");
    let refused_message = refused(
        &mut session,
        "fixed study",
        pair.clone(),
        json!([{ "name": "j", "kind": "fixed", "from": "a", "to": "b" }]),
        json!([{ "name": "s", "joint": "j", "value": 1.0 }]),
    );
    assert!(refused_message.contains("cannot be moved"), "a study on a fixed joint: {refused_message}");
    let refused_message = refused(
        &mut session,
        "unknown study",
        pair.clone(),
        json!([{ "name": "j", "kind": "prismatic", "from": "a", "to": "b", "axis": "x" }]),
        json!([{ "name": "s", "joint": "other", "value": 1.0 }]),
    );
    assert!(refused_message.contains("no such joint"), "a study of an unknown joint: {refused_message}");
    let refused_message = refused(
        &mut session,
        "two names",
        json!([
            { "name": "a", "component": big },
            { "name": "a", "component": small },
        ]),
        json!([]),
        json!([]),
    );
    assert!(
        refused_message.contains("two occurrences are named"),
        "two occurrences of one name: {refused_message}"
    );
    let refused_message = refused(
        &mut session,
        "bad field",
        json!([{ "name": "a", "component": big, "size": 3.0 }]),
        json!([]),
        json!([]),
    );
    assert!(refused_message.contains("`size`"), "an unknown field: {refused_message}");
    let refused_message = refused(
        &mut session,
        "missing component",
        json!([{ "name": "a", "component": 999_999 }]),
        json!([]),
        json!([]),
    );
    assert!(refused_message.contains("no such node"), "a component that is not there: {refused_message}");
    let refused_message = refused(
        &mut session,
        "feature component",
        json!([{ "name": "a", "component": big_feature }]),
        json!([]),
        json!([]),
    );
    assert!(
        refused_message.contains("and not a solid document"),
        "a component that is no document: {refused_message}"
    );
    let refused_message = refused(&mut session, " ", pair, json!([]), json!([]));
    assert!(refused_message.contains("an assembly has a name"), "an empty name: {refused_message}");
    let refused_message = refused(
        &mut session,
        "the overlap",
        json!([{ "name": "a", "component": big }]),
        json!([]),
        json!([]),
    );
    assert!(
        refused_message.contains("already has an assembly named"),
        "a second assembly of one name: {refused_message}"
    );
    // The document must be a solid document.
    let refused = session
        .execute(
            "solid.assembly.build",
            &json!({
                "document": big_feature,
                "name": "nowhere",
                "occurrences": [{ "name": "a", "component": big }],
                "joints": [],
                "studies": [],
            }),
        )
        .expect_err("a document that is not a solid document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    assert_eq!(count_of(&session, "solid.assembly"), before, "no refused build wrote an assembly");
}
