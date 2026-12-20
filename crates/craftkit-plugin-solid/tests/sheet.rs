//! The **sheet metal**: a folded sheet unfolds into its flat pattern, the
//! pattern carries the outline and a bend table naming every bend and its
//! allowance, the pattern folds back into the same body, and a sheet or a
//! pattern that cannot hold is refused by name.

use std::f64::consts::{FRAC_PI_2, PI};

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

/// A **sheet** of the document.
fn a_sheet(
    session: &mut Session,
    document: u64,
    name: &str,
    thickness: f64,
    width: f64,
    k_factor: f64,
    panels: Json,
) -> u64 {
    let outcome = session
        .execute(
            "solid.sheet.add",
            &json!({
                "document": document,
                "name": name,
                "thickness": thickness,
                "width": width,
                "k_factor": k_factor,
                "panels": panels,
            }),
        )
        .expect("the sheet is added");
    outcome.data["id"].as_u64().expect("the sheet has an id")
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

/// Whether two numbers agree to a tolerance.
fn close(one: f64, other: f64, tolerance: f64) -> bool {
    (one - other).abs() <= tolerance
}

/// The number of a fact.
fn number(value: &Json) -> f64 {
    value.as_f64().expect("the fact is a number")
}

/// A **test command** that writes a node of any kind directly, so a test can
/// hand the sheet a pattern whose data was tampered with.
#[derive(craftkit_derive::Command)]
#[command(id = "test.node.add", area = "test", layer = "solid", icon = "plus", mutates, undoable)]
pub struct TestNodeAdd {
    /// What to call the node.
    pub name: craftkit_sdk::Text,
    /// The kind of the node.
    pub kind: craftkit_sdk::Text,
    /// The node's payload.
    pub data: Json,
}

/// The test command's **anchor**, so the linker keeps its registration.
#[allow(dead_code)]
static TEST_ANCHOR: craftkit_sdk::PluginAnchor = &[<TestNodeAdd as craftkit_sdk::Anchored>::ANCHOR];

impl TestNodeAdd {
    fn run(&self, session: &mut Session) -> Result<craftkit_sdk::Outcome, craftkit_sdk::EngineError> {
        let id = session.document_mut()?.add_node_with_under(
            None,
            self.name.0.clone(),
            self.kind.0.clone(),
            None,
            self.data.clone(),
        );
        Ok(craftkit_sdk::Outcome::changed("added a node").with_data(json!({ "id": id })))
    }
}

/// The **bend allowance** the plan names: the angle in radians times the
/// radius plus the K-factor times the thickness.
fn allowance(angle: f64, radius: f64, k_factor: f64, thickness: f64) -> f64 {
    angle.to_radians() * (radius + k_factor * thickness)
}

/// **A sheet** unfolds into its flat pattern, the bend table names every bend
/// and its allowance, the pattern carries its outline and folds back into
/// the same body, and the outline reads back as the sheet.
#[test]
fn a_sheet_unfolds_into_its_flat_pattern_and_folds_back_into_the_same_body() {
    let mut session = session();
    let room = a_document(&mut session, "the room");
    let sheet = a_sheet(
        &mut session,
        room,
        "bracket",
        2.0,
        50.0,
        0.4,
        json!([
            { "length": 20.0 },
            { "length": 30.0, "bend": { "angle": 90.0, "radius": 5.0, "direction": "up" } },
            { "length": 10.0, "bend": { "angle": 45.0, "radius": 3.0, "direction": "down" } },
        ]),
    );
    assert_eq!(kind_of(&session, sheet), "solid.sheet", "the sheet is a node of the sheet kind");

    // The allowances are derived from the angle, the radius and the K-factor.
    let first = allowance(90.0, 5.0, 0.4, 2.0);
    let second = allowance(45.0, 3.0, 0.4, 2.0);
    assert!(close(first, FRAC_PI_2 * 5.8, 1e-9), "the first allowance is pi/2 times 5.8: {first}");
    assert!(close(second, PI / 4.0 * 3.8, 1e-9), "the second allowance is pi/4 times 3.8: {second}");
    let flat_length = 20.0 + first + 30.0 + second + 10.0;

    // The sheet's own facts: its panels and the folded body they make.
    let sheet_facts = facts_of(&session, sheet);
    assert_eq!(sheet_facts["panels"], json!([20.0, 30.0, 10.0]), "the panels keep their lengths");
    assert_eq!(sheet_facts["bends"], json!(2), "two bends join the three panels");
    assert!(sheet_facts["error"].is_null(), "the sheet has no error: {}", sheet_facts["error"]);
    let folded = &sheet_facts["folded"];
    let folded_volume = number(&folded["volume"]);
    let folded_area = number(&folded["area"]);
    assert!(folded_volume > 0.0 && folded_area > folded_volume, "the folded body has a volume and an area");

    // Unfold: the flat pattern is written beside the sheet and carries the
    // outline and the bend table.
    let outcome =
        session.execute("solid.sheet.unfold", &json!({ "sheet": sheet })).expect("the sheet unfolds");
    let pattern = outcome.data["id"].as_u64().expect("the pattern has an id");
    assert_eq!(kind_of(&session, pattern), "solid.pattern", "the pattern is a node of the pattern kind");
    assert_eq!(session.document().parent_of(pattern), Some(Some(room)), "the pattern hangs beside the sheet");
    assert!(
        close(number(&outcome.data["length"]), flat_length, 1e-9),
        "the developed length is the panels and their allowances: {}",
        outcome.data["length"]
    );
    assert_eq!(outcome.data["bends"], json!(2), "two bends are developed");

    let pattern_facts = facts_of(&session, pattern);
    assert!(pattern_facts["error"].is_null(), "the pattern has no error: {}", pattern_facts["error"]);
    let outline = &pattern_facts["outline"];
    assert!(
        close(number(&outline["length"]), flat_length, 1e-9),
        "the outline's length is the developed length"
    );
    assert!(close(number(&outline["width"]), 50.0, 1e-9), "the outline's width is the sheet's width");
    assert!(
        close(number(&outline["area"]), flat_length * 50.0, 1e-9),
        "the outline's area is length times width"
    );
    assert_eq!(outline["corners"], json!([[0.0, 0.0], [flat_length, 0.0], [flat_length, 50.0], [0.0, 50.0]]));

    let bends = pattern_facts["bends"].as_array().expect("the bend table is a list");
    assert_eq!(bends.len(), 2, "the bend table names every bend");
    assert_eq!(bends[0]["index"], json!(1), "the first bend");
    assert!(close(number(&bends[0]["angle"]), 90.0, 1e-9), "turns ninety degrees");
    assert!(close(number(&bends[0]["radius"]), 5.0, 1e-9), "with radius five");
    assert_eq!(bends[0]["direction"], json!("up"), "upward");
    assert!(close(number(&bends[0]["allowance"]), first, 1e-9), "and its allowance");
    assert!(close(number(&bends[0]["station"]), 20.0, 1e-9), "begins after the first panel");
    assert!(close(number(&bends[0]["end"]), 20.0 + first, 1e-9), "and ends after its allowance");
    assert_eq!(bends[1]["index"], json!(2), "the second bend");
    assert!(close(number(&bends[1]["angle"]), 45.0, 1e-9), "turns forty-five degrees");
    assert!(close(number(&bends[1]["radius"]), 3.0, 1e-9), "with radius three");
    assert_eq!(bends[1]["direction"], json!("down"), "downward");
    assert!(close(number(&bends[1]["allowance"]), second, 1e-9), "and its allowance");
    assert!(close(number(&bends[1]["station"]), 20.0 + first + 30.0, 1e-9), "begins after the middle panel");
    assert!(
        close(number(&bends[1]["end"]), 20.0 + first + 30.0 + second, 1e-9),
        "and ends after its allowance"
    );

    // The pattern folds back into the same folded body.
    let pattern_folded = &pattern_facts["folded"];
    assert!(
        close(number(&pattern_folded["volume"]), folded_volume, 1e-9),
        "the pattern folds to the same volume"
    );
    assert!(close(number(&pattern_folded["area"]), folded_area, 1e-9), "and to the same area");
    assert_eq!(pattern_folded["bounds"], folded["bounds"], "and to the same bounds");

    let outcome = session
        .execute("solid.sheet.fold", &json!({ "pattern": pattern, "name": "folded bracket" }))
        .expect("the pattern folds");
    let folded_sheet = outcome.data["id"].as_u64().expect("the sheet has an id");
    assert_eq!(kind_of(&session, folded_sheet), "solid.sheet", "a folded sheet is a sheet kind");
    assert!(
        close(number(&outcome.data["volume"]), folded_volume, 1e-9),
        "the fold reports the folded body's volume"
    );
    let folded_facts = facts_of(&session, folded_sheet);
    assert!(folded_facts["error"].is_null(), "the folded sheet has no error: {}", folded_facts["error"]);
    assert_eq!(folded_facts["panels"], json!([20.0, 30.0, 10.0]), "the panels read back from the outline");
    assert_eq!(folded_facts["bends"], json!(2), "and the bends from the bend table");
    let again = &folded_facts["folded"];
    assert!(close(number(&again["volume"]), folded_volume, 1e-9), "the folded sheet is the same volume");
    assert!(close(number(&again["area"]), folded_area, 1e-9), "the folded sheet is the same area");
    assert_eq!(again["bounds"], folded["bounds"], "the folded sheet is the same body");

    // The outline reads back as the sheet: unfolding the folded sheet gives
    // the same flat length.
    let outcome = session
        .execute("solid.sheet.unfold", &json!({ "sheet": folded_sheet, "name": "again flat" }))
        .expect("the folded sheet unfolds again");
    assert!(
        close(number(&outcome.data["length"]), flat_length, 1e-9),
        "the outline reads back as the sheet it came from"
    );

    // A flat sheet with no bends unfolds to a plain rectangle and folds to a
    // box-shaped body whose volume and area are its length, width and
    // thickness.
    let plate = a_sheet(&mut session, room, "plate", 1.5, 30.0, 0.5, json!([{ "length": 40.0 }]));
    let plate_facts = facts_of(&session, plate);
    let plate_folded = &plate_facts["folded"];
    assert!(close(number(&plate_folded["volume"]), 40.0 * 30.0 * 1.5, 1e-9), "the plate's volume");
    assert!(
        close(number(&plate_folded["area"]), 2.0 * (40.0 * 1.5 + 40.0 * 30.0 + 1.5 * 30.0), 1e-9),
        "the plate's area"
    );
    let outcome =
        session.execute("solid.sheet.unfold", &json!({ "sheet": plate })).expect("the plate unfolds");
    let flat_plate = outcome.data["id"].as_u64().expect("the pattern has an id");
    let flat_facts = facts_of(&session, flat_plate);
    assert_eq!(flat_facts["bends"], json!([]), "a flat sheet has no bends");
    assert!(close(number(&flat_facts["outline"]["length"]), 40.0, 1e-9), "the outline is the panel");
    assert!(close(number(&flat_facts["outline"]["width"]), 30.0, 1e-9), "and the width");
}

/// **A sheet or a pattern that cannot hold** is refused by name, and no
/// refusal writes a node.
#[test]
fn a_sheet_or_a_pattern_that_cannot_hold_is_refused_by_name() {
    let mut session = session();
    let room = a_document(&mut session, "the room");
    let base = a_sheet(
        &mut session,
        room,
        "base",
        2.0,
        50.0,
        0.4,
        json!([
            { "length": 20.0 },
            { "length": 30.0, "bend": { "angle": 90.0, "radius": 5.0, "direction": "up" } },
        ]),
    );

    // The flat pattern of the base sheet.
    let outcome = session.execute("solid.sheet.unfold", &json!({ "sheet": base })).expect("the base unfolds");
    let pattern = outcome.data["id"].as_u64().expect("the pattern has an id");

    // Every refusal below writes no sheet and no pattern.
    let sheets_before = count_of(&session, "solid.sheet");
    let patterns_before = count_of(&session, "solid.pattern");
    let refused_sheet = |session: &mut Session,
                         description: &str,
                         document: u64,
                         thickness: f64,
                         width: f64,
                         k_factor: f64,
                         panels: Json| {
        session
            .execute(
                "solid.sheet.add",
                &json!({
                    "document": document,
                    "name": description,
                    "thickness": thickness,
                    "width": width,
                    "k_factor": k_factor,
                    "panels": panels,
                }),
            )
            .expect_err("the sheet is refused")
            .to_string()
    };
    let one = json!([{ "length": 10.0 }]);

    let message = refused_sheet(&mut session, "no thickness", room, 0.0, 50.0, 0.4, one.clone());
    assert!(message.contains("`thickness` of a sheet"), "a thickness of zero: {message}");
    let message = refused_sheet(&mut session, "neg width", room, 2.0, -5.0, 0.4, one.clone());
    assert!(message.contains("`width` of a sheet"), "a negative width: {message}");
    let message = refused_sheet(&mut session, "high k", room, 2.0, 50.0, 1.5, one.clone());
    assert!(message.contains("between zero and one"), "a K-factor above one: {message}");
    let message = refused_sheet(&mut session, "low k", room, 2.0, 50.0, -0.1, one.clone());
    assert!(message.contains("between zero and one"), "a K-factor below zero: {message}");
    let message = refused_sheet(&mut session, "no panels", room, 2.0, 50.0, 0.4, json!([]));
    assert!(message.contains("at least one panel"), "a sheet of no panels: {message}");
    let message = refused_sheet(
        &mut session,
        "first bend",
        room,
        2.0,
        50.0,
        0.4,
        json!([{ "length": 10.0, "bend": { "angle": 90.0, "radius": 5.0, "direction": "up" } }]),
    );
    assert!(message.contains("first panel has no bend before it"), "a first panel with a bend: {message}");
    let message = refused_sheet(
        &mut session,
        "no bend",
        room,
        2.0,
        50.0,
        0.4,
        json!([{ "length": 10.0 }, { "length": 20.0 }]),
    );
    assert!(message.contains("needs a `bend`"), "a panel after the first without a bend: {message}");
    let message = refused_sheet(
        &mut session,
        "odd panel",
        room,
        2.0,
        50.0,
        0.4,
        json!([{ "length": 10.0, "width": 3.0 }]),
    );
    assert!(
        message.contains("`width` is not one of the values of a panel"),
        "an unknown panel field: {message}"
    );
    let message = refused_sheet(&mut session, "no length", room, 2.0, 50.0, 0.4, json!([{}]));
    assert!(message.contains("needs `length`"), "a panel without a length: {message}");
    let bend_sheet = |bend: Json| json!([{ "length": 10.0 }, { "length": 20.0, "bend": bend }]);
    let message = refused_sheet(
        &mut session,
        "zero angle",
        room,
        2.0,
        50.0,
        0.4,
        bend_sheet(json!({ "angle": 0.0, "radius": 5.0, "direction": "up" })),
    );
    assert!(message.contains("not a bend angle"), "a bend of zero degrees: {message}");
    let message = refused_sheet(
        &mut session,
        "wide angle",
        room,
        2.0,
        50.0,
        0.4,
        bend_sheet(json!({ "angle": 181.0, "radius": 5.0, "direction": "up" })),
    );
    assert!(message.contains("not a bend angle"), "a bend above 180 degrees: {message}");
    let message = refused_sheet(
        &mut session,
        "sideways",
        room,
        2.0,
        50.0,
        0.4,
        bend_sheet(json!({ "angle": 90.0, "radius": 5.0, "direction": "sideways" })),
    );
    assert!(message.contains("not a bend direction"), "an unknown direction: {message}");
    let message = refused_sheet(
        &mut session,
        "no radius",
        room,
        2.0,
        50.0,
        0.4,
        bend_sheet(json!({ "angle": 90.0, "radius": 0.0, "direction": "up" })),
    );
    assert!(message.contains("`radius` of a bend"), "a radius of zero: {message}");
    let message = refused_sheet(
        &mut session,
        "stored allowance",
        room,
        2.0,
        50.0,
        0.4,
        bend_sheet(json!({ "angle": 90.0, "radius": 5.0, "direction": "up", "allowance": 99.0 })),
    );
    assert!(
        message.contains("`allowance` is not one of the values of a bend"),
        "a stored allowance: {message}"
    );
    let message = refused_sheet(
        &mut session,
        "no direction",
        room,
        2.0,
        50.0,
        0.4,
        bend_sheet(json!({ "angle": 90.0, "radius": 5.0 })),
    );
    assert!(message.contains("needs `direction`"), "a bend without a direction: {message}");
    let message = refused_sheet(&mut session, " ", room, 2.0, 50.0, 0.4, one.clone());
    assert!(message.contains("a sheet has a name"), "an empty name: {message}");
    let message = refused_sheet(&mut session, "base", room, 2.0, 50.0, 0.4, one.clone());
    assert!(message.contains("already has a sheet named"), "a second sheet of one name: {message}");
    let message = refused_sheet(&mut session, "not a document", base, 2.0, 50.0, 0.4, one);
    assert!(message.contains("and not a document"), "a document that is not a solid document: {message}");

    // Unfold refuses a node that is not a sheet and a node that is not there.
    let message = session
        .execute("solid.sheet.unfold", &json!({ "sheet": room }))
        .expect_err("a document is not a sheet")
        .to_string();
    assert!(message.contains("and not a sheet"), "unfolding a document: {message}");
    let message = session
        .execute("solid.sheet.unfold", &json!({ "sheet": 999_999 }))
        .expect_err("a node that is not there")
        .to_string();
    assert!(message.contains("there is no sheet"), "unfolding a missing node: {message}");

    // The refusals of fold.
    let message = session
        .execute("solid.sheet.fold", &json!({ "pattern": base }))
        .expect_err("a sheet is not a pattern")
        .to_string();
    assert!(message.contains("and not a flat pattern"), "folding a sheet: {message}");
    let message = session
        .execute("solid.sheet.fold", &json!({ "pattern": 999_999 }))
        .expect_err("a node that is not there")
        .to_string();
    assert!(message.contains("there is no flat pattern"), "folding a missing node: {message}");

    // A pattern written with a tampered allowance, out-of-order stations or
    // an outline too short for its bends is refused by the fold and its facts
    // carry the error.
    let add_pattern = |session: &mut Session, name: &str, data: Json| -> u64 {
        let outcome = session
            .execute("test.node.add", &json!({ "name": name, "kind": "solid.pattern", "data": data }))
            .expect("the pattern is written");
        outcome.data["id"].as_u64().expect("the pattern has an id")
    };
    let tampered = add_pattern(
        &mut session,
        "stored allowance",
        json!({
            "thickness": 2.0,
            "k_factor": 0.4,
            "outline": { "length": 70.0, "width": 50.0 },
            "bends": [
                { "angle": 90.0, "radius": 5.0, "direction": "up", "station": 20.0, "allowance": 99.0 },
            ],
        }),
    );
    let message = session
        .execute("solid.sheet.fold", &json!({ "pattern": tampered }))
        .expect_err("a stored allowance is refused")
        .to_string();
    assert!(
        message.contains("`allowance` is not one of the values of a bend"),
        "a tampered allowance: {message}"
    );
    let facts = facts_of(&session, tampered);
    assert!(
        facts["error"].as_str().is_some_and(|error| error.contains("allowance")),
        "the facts carry the error"
    );

    let out_of_order = add_pattern(
        &mut session,
        "out of order",
        json!({
            "thickness": 2.0,
            "k_factor": 0.4,
            "outline": { "length": 200.0, "width": 50.0 },
            "bends": [
                { "angle": 90.0, "radius": 5.0, "direction": "up", "station": 20.0 },
                { "angle": 90.0, "radius": 5.0, "direction": "down", "station": 25.0 },
            ],
        }),
    );
    let message = session
        .execute("solid.sheet.fold", &json!({ "pattern": out_of_order }))
        .expect_err("stations that leave no room for a panel are refused")
        .to_string();
    assert!(
        message.contains("where the next panel begins"),
        "a station inside the bend before it: {message}"
    );
    assert!(
        facts_of(&session, out_of_order)["error"]
            .as_str()
            .is_some_and(|error| error.contains("panel before it ends")),
        "the facts carry the error"
    );

    let short = add_pattern(
        &mut session,
        "short outline",
        json!({
            "thickness": 2.0,
            "k_factor": 0.4,
            "outline": { "length": 20.0, "width": 50.0 },
            "bends": [
                { "angle": 90.0, "radius": 5.0, "direction": "up", "station": 20.0 },
            ],
        }),
    );
    let message = session
        .execute("solid.sheet.fold", &json!({ "pattern": short }))
        .expect_err("an outline shorter than its bend is refused")
        .to_string();
    assert!(message.contains("leaves no room for a panel"), "an outline with no room: {message}");

    let loose = add_pattern(
        &mut session,
        "no outline",
        json!({
            "thickness": 2.0,
            "k_factor": 0.4,
            "bends": [],
        }),
    );
    let message = session
        .execute("solid.sheet.fold", &json!({ "pattern": loose }))
        .expect_err("a pattern without an outline is refused")
        .to_string();
    assert!(message.contains("needs an `outline`"), "a pattern without an outline: {message}");

    // No refused command wrote a sheet or a pattern: only the three tampered
    // patterns added directly above are new.
    assert_eq!(count_of(&session, "solid.sheet"), sheets_before, "no refused command wrote a sheet");
    assert_eq!(
        count_of(&session, "solid.pattern"),
        patterns_before + 4,
        "only the four patterns added directly"
    );

    // The untouched pattern still folds back into the base sheet.
    let outcome = session
        .execute("solid.sheet.fold", &json!({ "pattern": pattern }))
        .expect("the untouched pattern folds");
    let folded = outcome.data["id"].as_u64().expect("the folded sheet has an id");
    assert_eq!(kind_of(&session, folded), "solid.sheet", "the fold writes a sheet");
    let base_facts = facts_of(&session, base);
    let folded_facts = facts_of(&session, folded);
    assert_eq!(
        number(&base_facts["folded"]["volume"]),
        number(&folded_facts["folded"]["volume"]),
        "the folded sheet is the base sheet's body"
    );
}
