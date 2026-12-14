//! The **equation**: a thing on a sheet that holds a source and the
//! layout of it.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The **maths engine**: the battery the equation asks. The reference
/// keeps it in the program, and the program is what the test runs.
use craftkit_plugin_maths as _;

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

/// A **sheet** to put an equation on.
fn a_sheet(session: &mut Session) -> u64 {
    let workbook = session
        .execute("grid.workbook.add", &json!({ "name": "the book" }))
        .expect("the workbook is added")
        .data["id"]
        .as_u64()
        .expect("the workbook has an id");
    session
        .execute("grid.sheet.add", &json!({ "workbook": workbook, "name": "Sheet1" }))
        .expect("the sheet is added")
        .data["id"]
        .as_u64()
        .expect("the sheet has an id")
}

/// **An equation is put on a sheet, and the maths engine lays its
/// source out.**
#[test]
fn an_equation_is_put_on_a_sheet() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let outcome = session
        .execute("grid.equation.add", &json!({ "sheet": sheet, "source": "x^2" }))
        .expect("the equation is added");
    let equation = outcome.data["id"].as_u64().expect("the equation has an id");
    let node = session.document().node(equation).expect("the equation is there");
    assert_eq!(node.kind, "grid.equation", "an equation is a node of its own kind");
    assert_eq!(node.data["source"], json!("x^2"), "the equation holds its source");
    // The **layout** is the engine's answer.
    let layout = node.data["layout"].as_object().expect("the layout is there");
    assert!(layout["width"].as_f64().unwrap_or(0.0) > 0.0, "the equation is wide: {layout:?}");
    let items = layout["items"].as_array().expect("the boxes are there");
    assert_eq!(items.len(), 2, "the source is two boxes: {items:?}");
}

/// **A source the engine cannot lay out is refused.**
#[test]
fn a_source_the_engine_cannot_lay_out_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let failure = session
        .execute("grid.equation.add", &json!({ "sheet": sheet, "source": "\\foo{x}" }))
        .expect_err("the source is refused");
    let message = failure.to_string();
    assert!(message.contains("character"), "the refusal says where the problem is: {message}");
    // An **empty source** is refused too.
    let failure = session
        .execute("grid.equation.add", &json!({ "sheet": sheet, "source": "  " }))
        .expect_err("the source is refused");
    let message = failure.to_string();
    assert!(message.contains("source"), "the refusal says what is missing: {message}");
}
