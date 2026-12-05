//! The **script** of a property.
//!
//! A script is the tree's own language: it has variables and
//! statements, and the value of the script is the value of the last
//! statement that had one.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_fx::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the fx battery.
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

/// A **layer** with one property on it, and the layer's id.
fn a_property(session: &mut Session, path: &str) -> u64 {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 1920, "height": 1080, "duration": 100 }))
        .expect("the comp is added");
    let comp = outcome.data["id"].as_u64().expect("the comp has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": path, "value": { "keys": [] } }))
        .expect("the property is animated");
    layer
}

/// A property with one **keyframe**, and the layer's id.
fn a_keyed_property(session: &mut Session, path: &str, frame: u64, value: f64) -> u64 {
    let layer = a_property(session, path);
    session
        .execute("fx.keyframe.set", &json!({ "layer": layer, "path": path, "frame": frame, "value": value }))
        .expect("the keyframe is set");
    layer
}

/// The **value** of a property at a frame.
fn value_at(session: &mut Session, layer: u64, path: &str, frame: u64) -> f64 {
    let outcome = session
        .execute("fx.prop.at", &json!({ "layer": layer, "path": path, "frame": frame }))
        .expect("the value is read");
    outcome.data["value"].as_f64().expect("the value is a number")
}

/// Put a **script** on a property.
fn script(session: &mut Session, layer: u64, path: &str, text: &str) {
    session
        .execute("fx.prop.expression.script", &json!({ "layer": layer, "path": path, "script": text }))
        .expect("the script is put");
}

/// A script is **worked out**, and it yields the value the script
/// language gives.
#[test]
fn a_script_is_worked_out_and_yields_its_value() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 3; x * 2");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 6.0, "the script says six");
}

/// The value of a script is the value of the **last statement that had
/// one**.
#[test]
fn the_value_is_the_last_statement_that_had_one() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 2; y = x * 3; y");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 6.0, "the last statement is the result");
}

/// A **variable** is the script's own: it is gone when the script ends.
#[test]
fn a_variable_is_the_scripts_own() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 2; y = x * 3; y");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 6.0, "the script knows its own name");
    // The variable is not the tree's: a script that uses a name it
    // never gave is an error and not a panic.
    script(&mut session, layer, "opacity", "x + 1");
    let error = session
        .execute("fx.prop.at", &json!({ "layer": layer, "path": "opacity", "frame": 0 }))
        .expect_err("the script cannot be worked out");
    assert!(error.to_string().contains("not a name this script has"), "the error says so: {error}");
}

/// An **if** takes a branch, and an **else** is the other one.
#[test]
fn an_if_takes_a_branch() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 5; if (x > 3) x = 10; x");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 10.0, "the branch that was taken");
    script(&mut session, layer, "opacity", "x = 1; if (x > 3) x = 10 else x = 20; x");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 20.0, "the other branch");
}

/// An `if` whose condition is false and that has **no else** has no
/// value: the value of the script is the last statement that had one.
#[test]
fn an_if_with_no_branch_has_no_value() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 7; if (x > 100) x = 10;");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 7.0, "the last statement that had a value");
}

/// A **while** runs while its condition is true.
#[test]
fn a_while_runs_while_its_condition_is_true() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 0; while (x < 10) x = x + 1; x");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 10.0, "the loop counted to ten");
}

/// A **comparison** is a number: one when it holds and zero when it
/// does not.
#[test]
fn a_comparison_is_a_number() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 3 > 2; x");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 1.0, "three is more than two");
    script(&mut session, layer, "opacity", "x = 2 > 3; x");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 0.0, "two is not more than three");
}

/// A script that takes **too many steps** is refused: the bound is the
/// point.
#[test]
fn a_script_that_takes_too_many_steps_is_refused() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 0; while (x < 100000) x = x + 1; x");
    let error = session
        .execute("fx.prop.at", &json!({ "layer": layer, "path": "opacity", "frame": 0 }))
        .expect_err("the script cannot be worked out");
    assert!(error.to_string().contains("steps"), "the error says so: {error}");
}

/// A script that does not **parse** is refused.
#[test]
fn a_script_that_does_not_parse_is_refused() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    let error = session
        .execute("fx.prop.expression.script", &json!({ "layer": layer, "path": "opacity", "script": "x = " }))
        .expect_err("the script is refused");
    assert!(error.to_string().contains("ends too early"), "the error says so: {error}");
}

/// The names `time` and `value` are the **tree's**, and a script may
/// not change them.
#[test]
fn the_trees_names_may_not_be_changed() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "value * 2");
    assert_eq!(value_at(&mut session, layer, "opacity", 0), 10.0, "the value is twice itself");
    let error = session
        .execute(
            "fx.prop.expression.script",
            &json!({ "layer": layer, "path": "opacity", "script": "time = 3" }),
        )
        .expect_err("the script is refused");
    assert!(error.to_string().contains("the tree's"), "the error says so: {error}");
}

/// A property has **one** expression: the script says which language
/// it is written in.
#[test]
fn a_property_has_one_expression_and_it_says_its_language() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 3; x");
    let outcome = session
        .execute("fx.prop.expression.get", &json!({ "layer": layer, "path": "opacity" }))
        .expect("the expression is read");
    assert_eq!(outcome.data["language"], "script", "the expression is a script");
    assert_eq!(outcome.data["expression"], "x = 3; x", "and this is its text");
    // An arithmetic expression takes the place of the script.
    session
        .execute(
            "fx.prop.expression",
            &json!({ "layer": layer, "path": "opacity", "expression": "value * 2" }),
        )
        .expect("the expression is put");
    let outcome = session
        .execute("fx.prop.expression.get", &json!({ "layer": layer, "path": "opacity" }))
        .expect("the expression is read");
    assert_eq!(outcome.data["language"], "arithmetic", "the expression is arithmetic");
}

/// A property with **no** expression has none: that is not an empty
/// expression, and it is not a zero.
#[test]
fn a_property_with_no_expression_has_none() {
    let mut session = session();
    let layer = a_property(&mut session, "opacity");
    let error = session
        .execute("fx.prop.expression.get", &json!({ "layer": layer, "path": "opacity" }))
        .expect_err("there is no expression");
    assert!(error.to_string().contains("no expression"), "the error says so: {error}");
}

/// The script is a fact of the **document**: it is saved with the
/// property and read back with it.
#[test]
fn the_script_is_saved_with_the_document() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    script(&mut session, layer, "opacity", "x = 3; x * 2");
    let value = session.document().to_json();
    let saved = craftkit_sdk::Document::from_json(&value).expect("the document is read back");
    let node = saved.node(layer).expect("the layer is in the document");
    assert_eq!(node.data["props"]["opacity"]["expression"]["language"], "script", "the script is saved");
    assert_eq!(
        node.data["props"]["opacity"]["expression"]["text"], "x = 3; x * 2",
        "and its text is with it"
    );
}

/// The **report** of a broken script names the error and where it is.
#[test]
fn the_report_of_a_broken_script_names_the_error() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 5.0);
    // A script that parses and cannot be worked out: it uses a name it
    // never gave.
    script(&mut session, layer, "opacity", "x + 1");
    let outcome = session
        .execute(
            "fx.prop.expression.report",
            &json!({ "layer": layer, "path": "opacity", "from": 0, "to": 2 }),
        )
        .expect("the report is made");
    assert_eq!(outcome.data["count"], json!(3), "the report has an error at every frame");
    let errors = outcome.data["errors"].as_array().expect("the errors are a list");
    assert!(
        errors[0]["message"].as_str().unwrap_or("").contains("not a name this script has"),
        "and it says what is wrong"
    );
    assert_eq!(errors[0]["frame"], json!(0), "and which frame it is");
}

/// A script can be **baked** into keyframes: it is an expression, and
/// an expression is a way of saying what the value is at every frame.
#[test]
fn a_script_can_be_baked_into_keyframes() {
    let mut session = session();
    let layer = a_keyed_property(&mut session, "opacity", 0, 0.0);
    script(&mut session, layer, "opacity", "x = time; x * 2");
    session
        .execute("fx.prop.bake", &json!({ "layer": layer, "path": "opacity", "from": 0, "to": 4, "step": 1 }))
        .expect("the script is baked");
    assert_eq!(value_at(&mut session, layer, "opacity", 4), 8.0, "the keyframes say what the script said");
}
