//! **Per-model generation parameters**, and the **cost estimate**.
//!
//! A generation names a model; the model's parameters — the count of
//! images, the seconds of video — decide what the generation is estimated
//! at, and the estimate is read from the price table the kit carries. A
//! model the table has no price for is refused by name.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_art::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the art battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session with one generation opened, and its task number.
fn a_generation() -> (Session, u64) {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let task = session
        .execute("art.generate", &json!({ "model": "image.standard" }))
        .expect("the generation is opened")
        .data["task"]
        .as_u64()
        .expect("the generation has a task number");
    (session, task)
}

/// The estimate is **the price table's price for the model and the units
/// asked for**, and it changes when the units change.
#[test]
fn the_estimate_is_the_price_for_the_model_and_the_units() {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let one = session
        .execute("art.generate.estimate", &json!({ "model": "image.standard", "count": 1 }))
        .expect("one image is estimated");
    let row = craftkit_sdk::prices::ModelPrice::lookup("image.standard").expect("the table prices it");
    assert_eq!(one.data["cents"], json!(row.cents), "one image costs the row's cents");
    assert_eq!(one.data["unit"], json!("image"), "an image model is counted in images");
    assert_eq!(one.data["kind"], json!("image"), "and says what it makes");
    let four = session
        .execute("art.generate.estimate", &json!({ "model": "image.standard", "count": 4 }))
        .expect("four images are estimated");
    assert_eq!(four.data["cents"], json!(row.cents * 4), "four images cost four times as much");
    assert_ne!(one.data["cents"], four.data["cents"], "the estimate changes when the parameters change");
}

/// A model **counted in seconds** takes seconds, and its estimate is per
/// second.
#[test]
fn a_model_counted_in_seconds_takes_seconds() {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let row = craftkit_sdk::prices::ModelPrice::lookup("video.standard").expect("the table prices it");
    let short = session
        .execute("art.generate.estimate", &json!({ "model": "video.standard", "seconds": 4 }))
        .expect("four seconds are estimated");
    assert_eq!(short.data["cents"], json!(row.cents * 4), "four seconds cost four times the unit price");
    assert_eq!(short.data["unit"], json!("second"), "a video model is counted in seconds");
    let long = session
        .execute("art.generate.estimate", &json!({ "model": "video.standard", "seconds": 10 }))
        .expect("ten seconds are estimated");
    assert_eq!(long.data["cents"], json!(row.cents * 10), "ten seconds cost ten times the unit price");
}

/// A model the table **has no price for** is refused by name.
#[test]
fn a_model_the_table_has_no_price_for_is_refused() {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let error = session
        .execute("art.generate.estimate", &json!({ "model": "hologram.deluxe", "count": 1 }))
        .expect_err("there is no price for hologram.deluxe");
    let message = error.to_string();
    assert!(message.contains("hologram.deluxe"), "the refusal names the model: {message}");
    assert!(message.contains("no price"), "and says there is no price: {message}");
}

/// A parameter of **the other kind** is refused by name, not ignored.
#[test]
fn a_parameter_of_the_other_kind_is_refused() {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let error = session
        .execute("art.generate.estimate", &json!({ "model": "video.standard", "count": 3 }))
        .expect_err("a video model is counted in seconds, not in images");
    assert!(error.to_string().contains("counted in seconds"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.generate.estimate", &json!({ "model": "image.standard", "seconds": 3 }))
        .expect_err("an image model is counted in images, not in seconds");
    assert!(error.to_string().contains("counted in"), "the refusal says what is wrong: {error}");
}

/// A number of units **outside the row's bounds** is refused by name, and
/// so is a fraction.
#[test]
fn a_number_of_units_outside_the_bounds_is_refused() {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let row = craftkit_sdk::prices::ModelPrice::lookup("image.standard").expect("the table prices it");
    let error = session
        .execute("art.generate.estimate", &json!({ "model": "image.standard", "count": row.max_units + 1 }))
        .expect_err("past the most units the row is charged for");
    assert!(error.to_string().contains("1 to"), "the refusal says the bounds: {error}");
    let error = session
        .execute("art.generate.estimate", &json!({ "model": "image.standard", "count": 0 }))
        .expect_err("a generation of zero images is not a generation");
    assert!(error.to_string().contains("above zero"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("art.generate.estimate", &json!({ "model": "image.standard", "count": 1.5 }))
        .expect_err("half an image is not an image");
    assert!(error.to_string().contains("whole number"), "the refusal says what is wrong: {error}");
}

/// The parameters a generation carries are **kept on the generation**, and
/// the answer says what they cost.
#[test]
fn the_parameters_are_kept_on_the_generation() {
    let (mut session, task) = a_generation();
    let row = craftkit_sdk::prices::ModelPrice::lookup("image.standard").expect("the table prices it");
    let outcome = session
        .execute("art.generate.parameters", &json!({ "task": task, "model": "image.standard", "count": 3 }))
        .expect("the parameters are set");
    assert_eq!(outcome.data["parameters"], json!({ "count": 3 }), "the answer says what the parameters are");
    assert_eq!(outcome.data["cents"], json!(row.cents * 3), "and what they cost");
    let stored = session.document().data["art.generations"][task.to_string()].clone();
    assert_eq!(stored["model"], json!("image.standard"), "the generation carries its model");
    assert_eq!(stored["parameters"], json!({ "count": 3 }), "and its parameters");
}

/// A generation with **no parameters given** takes the least it can be.
#[test]
fn a_generation_with_no_parameters_takes_the_least() {
    let (mut session, task) = a_generation();
    let row = craftkit_sdk::prices::ModelPrice::lookup("video.standard").expect("the table prices it");
    let outcome = session
        .execute("art.generate.parameters", &json!({ "task": task, "model": "video.standard" }))
        .expect("the parameters are set");
    assert_eq!(outcome.data["parameters"], json!({ "seconds": 1 }), "one second is the least a video runs");
    assert_eq!(outcome.data["cents"], json!(row.cents), "and it costs one unit");
}

/// A **task that is not a generation**, or a generation that is not there,
/// is refused by name.
#[test]
fn a_task_that_is_not_a_generation_is_refused() {
    let (mut session, _) = a_generation();
    let error = session
        .execute("art.generate.parameters", &json!({ "task": 999, "model": "image.standard", "count": 1 }))
        .expect_err("there is no generation 999");
    assert!(error.to_string().contains("no generation"), "the refusal says what is wrong: {error}");
}
