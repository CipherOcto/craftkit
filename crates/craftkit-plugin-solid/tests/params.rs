//! The **parameters** of a configuration: each carries its unit, and the
//! configuration's settings are applied in order.
//!
//! The plan's own proof: an expression with units of different kinds is
//! refused; a configuration applies its parameters in order, and the last
//! rule that sets a parameter is the one that holds; a parameter that is out
//! of its bound is refused rather than clamped.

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

/// A **configuration** of a document, and its id.
fn a_configuration(
    session: &mut Session,
    document: u64,
    name: &str,
    parameters: Json,
    settings: Json,
) -> u64 {
    let outcome = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": name,
                "parameters": parameters,
                "settings": settings,
            }),
        )
        .expect("the configuration is added");
    outcome.data["id"].as_u64().expect("the configuration has an id")
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// The value a parameter of an evaluated configuration takes.
fn value_of(rows: &Json, name: &str) -> f64 {
    rows.as_array()
        .expect("the parameters are a list")
        .iter()
        .find(|row| row["name"] == json!(name))
        .and_then(|row| row["value"].as_f64())
        .unwrap_or_else(|| panic!("the parameter `{name}` has a value"))
}

/// The parameters the first test defines.
fn base_parameters() -> Json {
    json!([
        { "name": "width", "unit": "in", "expression": "2" },
        { "name": "height", "unit": "mm", "expression": "width + 5 mm" },
        { "name": "area", "unit": "none", "expression": "height / 2 mm" },
        { "name": "double", "unit": "in", "expression": "(width + 1) * 2" },
        { "name": "length", "unit": "mm", "expression": "10", "min": 1.0, "max": 10.0 },
    ])
}

/// A parameter carries its unit, its expression is arithmetic with the units
/// carried through, and a configuration applies its settings in order so the
/// last setting of a parameter is the one that holds.
#[test]
fn a_parameter_carries_its_unit_and_a_configuration_applies_its_settings_in_order() {
    let mut session = session();
    let document = a_document(&mut session);
    let base = a_configuration(&mut session, document, "metric", base_parameters(), json!([]));
    let kind = session
        .evaluate()
        .items
        .into_iter()
        .find(|item| item.node == base)
        .map(|item| item.kind)
        .expect("the configuration is in the plan");
    assert_eq!(kind, "solid.config", "the configuration is a node of the configuration kind");

    // The document reports its configuration.
    let document_facts = facts_of(&session, document);
    let configs = document_facts["configs"].as_array().expect("the document reports its configurations");
    assert_eq!(configs.len(), 1, "the document holds the configuration");
    assert_eq!(configs[0]["name"], json!("metric"), "by its name");
    assert_eq!(configs[0]["parameters"], json!(5), "with its five parameters");
    assert_eq!(configs[0]["settings"], json!(0), "and no settings");

    // Without settings: width is 2 in = 50.8 mm; height is width + 5 mm =
    // 55.8 mm; area is height divided by 2 mm = 27.9; double is (width + 1 in)
    // times 2 = 6 in; and length is 10 mm, on its upper bound, which holds.
    let outcome = session
        .execute("solid.config.evaluate", &json!({ "configuration": base }))
        .expect("the configuration is evaluated");
    assert_eq!(outcome.data["configuration"], json!(base), "the answer is about the configuration");
    let rows = &outcome.data["parameters"];
    assert!((value_of(rows, "width") - 2.0).abs() < 1e-9, "width is 2 in");
    assert!((value_of(rows, "height") - 55.8).abs() < 1e-9, "height is 55.8 mm");
    assert!((value_of(rows, "area") - 27.9).abs() < 1e-9, "area is the ratio 27.9");
    assert!((value_of(rows, "double") - 6.0).abs() < 1e-9, "double is 6 in");
    assert!((value_of(rows, "length") - 10.0).abs() < 1e-9, "length is 10 mm, on its bound");
    let width = rows.as_array().expect("the rows are a list");
    let width = width.iter().find(|row| row["name"] == json!("width")).expect("width is reported");
    assert_eq!(width["unit"], json!("in"), "a parameter reports its own unit");
    assert_eq!(width["value"], json!(2.0), "and its value in that unit");
    assert_eq!(outcome.data["overrides"], json!([]), "no setting held");
    // The configuration's own facts agree.
    let facts = facts_of(&session, base);
    assert_eq!(facts["error"], Json::Null, "the configuration evaluates without error");
    assert_eq!(
        facts["parameters"].as_array().expect("the definitions are a list").len(),
        5,
        "five definitions"
    );
    assert_eq!(facts["values"][0]["name"], json!("width"), "the first value is width");
    assert_eq!(facts["values"][0]["unit"], json!("in"), "with its unit");
    assert!(facts["values"][0]["value"].as_f64().expect("a value") - 2.0 < 1e-9, "and its value");

    // With settings in order: width is set to 1 in first, and height is set
    // twice — the last setting, 30 mm, is the one that holds, and the
    // parameters that depend on it follow.
    let configured = a_configuration(
        &mut session,
        document,
        "configured",
        base_parameters(),
        json!([
            { "parameter": "height", "expression": "100 mm" },
            { "parameter": "width", "expression": "1 in" },
            { "parameter": "height", "expression": "30 mm" },
            { "parameter": "length", "expression": "2" },
        ]),
    );
    let outcome = session
        .execute("solid.config.evaluate", &json!({ "configuration": configured }))
        .expect("the configuration is evaluated");
    let rows = &outcome.data["parameters"];
    assert!((value_of(rows, "width") - 1.0).abs() < 1e-9, "width is 1 in, as it was set");
    assert!((value_of(rows, "height") - 30.0).abs() < 1e-9, "height is 30 mm: the last setting holds");
    assert!((value_of(rows, "area") - 15.0).abs() < 1e-9, "area follows the height that held");
    assert!((value_of(rows, "double") - 4.0).abs() < 1e-9, "double follows the width that held");
    assert!((value_of(rows, "length") - 2.0).abs() < 1e-9, "length is 2 mm, as it was set");
    let overrides = outcome.data["overrides"].as_array().expect("the overrides are a list");
    let held: Vec<(String, String)> = overrides
        .iter()
        .map(|override_row| {
            (
                override_row["parameter"].as_str().expect("a parameter").to_string(),
                override_row["expression"].as_str().expect("an expression").to_string(),
            )
        })
        .collect();
    assert_eq!(
        held,
        vec![
            ("height".to_string(), "30 mm".to_string()),
            ("width".to_string(), "1 in".to_string()),
            ("length".to_string(), "2".to_string()),
        ],
        "one override per parameter that was set, and the last expression that held"
    );
    let height = rows
        .as_array()
        .expect("the rows are a list")
        .iter()
        .find(|row| row["name"] == json!("height"))
        .expect("height is reported");
    assert_eq!(height["expression"], json!("30 mm"), "the reported expression is the one that held");

    // A document holding only configurations has no body.
    let refused = session
        .execute("solid.body.rebuild", &json!({ "document": document }))
        .expect_err("a document with no features has no body");
    assert!(refused.to_string().contains("needs at least one feature"), "the refusal says: {refused}");
}

/// A parameter out of its bounds, an expression with units of different
/// kinds, a cycle and the rest of the refusals are refused by name.
#[test]
fn a_parameter_out_of_its_bound_or_with_units_of_different_kinds_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);

    // Units of different kinds cannot be added.
    let mixed = a_configuration(
        &mut session,
        document,
        "mixed",
        json!([{ "name": "bad", "unit": "mm", "expression": "10 mm + 2 deg" }]),
        json!([]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": mixed }))
        .expect_err("an expression of different kinds is refused");
    let message = refused.to_string();
    assert!(message.contains("different kinds"), "the refusal says: {message}");
    assert!(message.contains("a length and an angle"), "and names the two kinds: {message}");
    assert!(message.contains("mixed"), "and names the configuration: {message}");
    assert!(message.contains("10 mm + 2 deg"), "and the expression: {message}");
    // The configuration's own facts report the refusal rather than a value.
    let facts = facts_of(&session, mixed);
    assert_eq!(facts["values"], Json::Null, "the refused configuration has no values");
    assert!(
        facts["error"].as_str().map(|error| error.contains("different kinds")).unwrap_or(false),
        "and its facts say why: {facts:?}"
    );

    // A value of the wrong kind for the parameter's own unit is refused too.
    let wrong = a_configuration(
        &mut session,
        document,
        "wrong",
        json!([{ "name": "bad", "unit": "mm", "expression": "2 deg" }]),
        json!([]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": wrong }))
        .expect_err("an angle in a length parameter is refused");
    assert!(refused.to_string().contains("different kinds"), "the refusal says: {refused}");

    // A parameter above its upper bound is refused rather than clamped, and
    // the refusal names the value and the bound.
    let high = a_configuration(
        &mut session,
        document,
        "high",
        json!([{ "name": "tall", "unit": "mm", "expression": "30", "min": 1.0, "max": 10.0 }]),
        json!([]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": high }))
        .expect_err("a value above its bound is refused");
    let message = refused.to_string();
    assert!(message.contains("outside its bound"), "the refusal says: {message}");
    assert!(message.contains("the parameter `tall` is 30"), "and names the parameter and value: {message}");
    assert!(message.contains("from 1 to 10"), "and the bound: {message}");

    // A parameter below its lower bound is refused too.
    let low = a_configuration(
        &mut session,
        document,
        "low",
        json!([{ "name": "short", "unit": "mm", "expression": "-5", "min": 0.0 }]),
        json!([]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": low }))
        .expect_err("a value below its bound is refused");
    assert!(refused.to_string().contains("outside its bound: at least 0"), "the refusal says: {refused}");

    // A setting that pushes a parameter out of its bound is refused the same way.
    let pushed = a_configuration(
        &mut session,
        document,
        "pushed",
        json!([{ "name": "tall", "unit": "mm", "expression": "5", "min": 1.0, "max": 10.0 }]),
        json!([{ "parameter": "tall", "expression": "20" }]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": pushed }))
        .expect_err("a setting outside the bound is refused");
    assert!(refused.to_string().contains("outside its bound"), "the refusal says: {refused}");

    // An expression naming a parameter the configuration does not hold.
    let unknown = a_configuration(
        &mut session,
        document,
        "unknown",
        json!([{ "name": "x", "unit": "mm", "expression": "missing + 1" }]),
        json!([]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": unknown }))
        .expect_err("an unknown parameter in an expression is refused");
    assert!(
        refused.to_string().contains("there is no parameter named `missing`"),
        "the refusal says: {refused}"
    );

    // A cycle is refused by name.
    let cyclic = a_configuration(
        &mut session,
        document,
        "cyclic",
        json!([
            { "name": "a", "unit": "mm", "expression": "b + 1" },
            { "name": "b", "unit": "mm", "expression": "a + 1" },
        ]),
        json!([]),
    );
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": cyclic }))
        .expect_err("a cycle is refused");
    let message = refused.to_string();
    assert!(message.contains("depends on itself"), "the refusal says: {message}");
    assert!(message.contains("cycle"), "and names the cycle: {message}");

    // An unknown unit word in an expression, a multiplication of two
    // lengths, a division by zero and an unfinished expression are refused.
    for (index, (expression, wanted)) in [
        ("2 furlong", "is not a unit"),
        ("2 mm * 3 mm", "cannot be multiplied by"),
        ("1 mm / 0", "divides by zero"),
        ("2 +", "ends before a value"),
        ("(2 mm", "parenthesis is not closed"),
        ("2 mm 3 mm", "not one value"),
    ]
    .iter()
    .enumerate()
    {
        let bad = a_configuration(
            &mut session,
            document,
            &format!("bad{}", index + 1),
            json!([{ "name": "x", "unit": "mm", "expression": expression }]),
            json!([]),
        );
        let refused = session
            .execute("solid.config.evaluate", &json!({ "configuration": bad }))
            .expect_err("the malformed expression is refused");
        assert!(
            refused.to_string().contains(wanted),
            "`{expression}` should say `{wanted}`, and says: {refused}"
        );
    }

    // A parameter's unit must be one of the table's, the bounds must run
    // forwards, the name and the expression are required, a name is used once
    // and an unknown value is refused.
    let before = facts_of(&session, document)["configs"].as_array().expect("configs").len();
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "x", "unit": "furlong", "expression": "2" }],
                "settings": [],
            }),
        )
        .expect_err("an unknown unit is refused");
    let message = refused.to_string();
    assert!(message.contains("is not a unit"), "the refusal says: {message}");
    assert!(message.contains("mm, cm, m, in, ft, deg, rad, none"), "and names the table: {message}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "x", "unit": "mm", "expression": "2", "min": 10.0, "max": 1.0 }],
                "settings": [],
            }),
        )
        .expect_err("bounds that run backwards are refused");
    assert!(refused.to_string().contains("run backwards"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [
                    { "name": "x", "unit": "mm", "expression": "2" },
                    { "name": "x", "unit": "mm", "expression": "3" },
                ],
                "settings": [],
            }),
        )
        .expect_err("a repeated parameter name is refused");
    assert!(refused.to_string().contains("already has a parameter named `x`"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "2x", "unit": "mm", "expression": "2" }],
                "settings": [],
            }),
        )
        .expect_err("a name that is not a parameter name is refused");
    assert!(refused.to_string().contains("is not a parameter name"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "x", "unit": "mm", "expression": "2", "colour": "red" }],
                "settings": [],
            }),
        )
        .expect_err("an unknown value of a parameter is refused");
    assert!(
        refused.to_string().contains("`colour` is not one of the values of a parameter"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "x", "expression": "2" }],
                "settings": [],
            }),
        )
        .expect_err("a parameter without a unit is refused");
    assert!(refused.to_string().contains("needs a `unit`"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "x", "unit": "mm" }],
                "settings": [],
            }),
        )
        .expect_err("a parameter without an expression is refused");
    assert!(refused.to_string().contains("needs an `expression`"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "bad",
                "parameters": [{ "name": "x", "unit": "mm", "expression": "2" }],
                "settings": [{ "parameter": "nope", "expression": "2" }],
            }),
        )
        .expect_err("a setting naming an unknown parameter is refused");
    assert!(
        refused.to_string().contains("there is no parameter named `nope`"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": " ",
                "parameters": [{ "name": "x", "unit": "mm", "expression": "2" }],
                "settings": [],
            }),
        )
        .expect_err("a configuration without a name is refused");
    assert!(refused.to_string().contains("a configuration has a name"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": document,
                "name": "mixed",
                "parameters": [{ "name": "x", "unit": "mm", "expression": "2" }],
                "settings": [],
            }),
        )
        .expect_err("a second configuration of the same name is refused");
    assert!(
        refused.to_string().contains("already has a configuration named `mixed`"),
        "the refusal says: {refused}"
    );
    // None of the refused additions wrote a configuration.
    let after = facts_of(&session, document)["configs"].as_array().expect("configs").len();
    assert_eq!(after, before, "no refused configuration was written");

    // A node that is not a document, a node that is not a configuration and a
    // configuration that is not there are refused.
    let refused = session
        .execute(
            "solid.config.add",
            &json!({
                "document": mixed,
                "name": "other",
                "parameters": [{ "name": "x", "unit": "mm", "expression": "2" }],
                "settings": [],
            }),
        )
        .expect_err("a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": document }))
        .expect_err("a node that is not a configuration is refused");
    assert!(refused.to_string().contains("and not a configuration"), "the refusal says: {refused}");
    let refused = session
        .execute("solid.config.evaluate", &json!({ "configuration": 999_999 }))
        .expect_err("a configuration that does not exist is refused");
    assert!(
        refused.to_string().contains("there is no configuration `999999`"),
        "the refusal says: {refused}"
    );
}
