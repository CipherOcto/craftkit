//! The **form controls**: the buttons, the sliders and the spin buttons
//! of a sheet.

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

/// A **sheet** to put controls on: the workbook and the sheet.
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

/// **A control is added to a sheet, and it is listed.**
#[test]
fn a_control_is_added_and_listed() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let outcome = session
        .execute("grid.control.add", &json!({ "sheet": sheet, "kind": "button", "text": "Press me" }))
        .expect("the control is added");
    let control = outcome.data["id"].as_u64().expect("the control has an id");
    let node = session.document().node(control).expect("the control is there");
    assert_eq!(node.kind, "grid.control", "a control is a node of its own kind");
    let listed =
        session.execute("grid.control.list", &json!({ "sheet": sheet })).expect("the controls are listed");
    let controls = listed.data["controls"].as_array().expect("the controls are there");
    assert_eq!(controls.len(), 1, "one control is on the sheet: {controls:?}");
    assert_eq!(controls[0]["kind"], json!("button"));
    assert_eq!(controls[0]["text"], json!("Press me"));
}

/// **Pressing a button runs the command it carries.**
#[test]
fn pressing_a_button_runs_the_command_it_carries() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let control = session
        .execute(
            "grid.control.add",
            &json!({
                "sheet": sheet,
                "kind": "button",
                "text": "Set it",
                "command": "grid.cell.set",
                "action_params": { "sheet": sheet, "cell": "B2", "value": 7 },
            }),
        )
        .expect("the control is added")
        .data["id"]
        .as_u64()
        .expect("the control has an id");
    let outcome =
        session.execute("grid.control.press", &json!({ "control": control })).expect("the button is pressed");
    assert_eq!(outcome.data["command"], json!("grid.cell.set"), "the command ran: {outcome:?}");
    // The **cell** holds what the button set.
    let sheet_node = session.document().node(sheet).expect("the sheet is there");
    let cells = sheet_node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["B2"]["value"], json!(7.0), "the command the button ran did its work");
}

/// **The value of a slider is written to the cell it is linked to.**
#[test]
fn the_value_of_a_slider_is_written_to_its_linked_cell() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let control = session
        .execute(
            "grid.control.add",
            &json!({
                "sheet": sheet,
                "kind": "slider",
                "min": 0,
                "max": 10,
                "step": 2,
                "value": 4,
                "link": "A1",
            }),
        )
        .expect("the control is added")
        .data["id"]
        .as_u64()
        .expect("the control has an id");
    session
        .execute("grid.control.set", &json!({ "control": control, "value": 8 }))
        .expect("the value is set");
    let sheet_node = session.document().node(sheet).expect("the sheet is there");
    let cells = sheet_node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["value"], json!(8.0), "the linked cell holds the value");
}

/// **A kind that is not a kind of control is refused by name.**
#[test]
fn a_kind_that_is_not_a_kind_of_control_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let failure = session
        .execute("grid.control.add", &json!({ "sheet": sheet, "kind": "dial" }))
        .expect_err("the control is refused");
    let message = failure.to_string();
    assert!(message.contains("dial"), "the refusal names what was asked for: {message}");
}

/// **A value that is out of its bounds is refused, and not clamped.**
#[test]
fn a_value_that_is_out_of_its_bounds_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let failure = session
        .execute(
            "grid.control.add",
            &json!({ "sheet": sheet, "kind": "slider", "min": 0, "max": 10, "value": 99 }),
        )
        .expect_err("the value is refused");
    let message = failure.to_string();
    assert!(message.contains("between 0 and 10"), "the refusal says the bounds: {message}");
    // A **value that is not on the step** is refused too.
    let failure = session
        .execute(
            "grid.control.add",
            &json!({ "sheet": sheet, "kind": "slider", "min": 0, "max": 10, "step": 2, "value": 3 }),
        )
        .expect_err("the value is refused");
    let message = failure.to_string();
    assert!(message.contains("step"), "the refusal says the step: {message}");
}

/// **The numbers of a control are within the tree's own bound.**
#[test]
fn the_numbers_of_a_control_are_within_the_bound() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let failure = session
        .execute("grid.control.add", &json!({ "sheet": sheet, "kind": "spin", "min": 0, "max": 100_000 }))
        .expect_err("the bound is refused");
    let message = failure.to_string();
    assert!(message.contains("30000"), "the refusal names the bound: {message}");
    // The bound itself is named by this test.
    let value = craftkit_plugin_grid::MAX_CONTROL_VALUE;
    assert!(value > 0.0, "the bound of a control is named");
}
