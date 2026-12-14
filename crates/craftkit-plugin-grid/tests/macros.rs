//! The **macros**: the recorded behaviour of a workbook.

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

/// A **workbook** with a sheet in it.
fn a_workbook(session: &mut Session) -> u64 {
    let workbook = session
        .execute("grid.workbook.add", &json!({ "name": "the book" }))
        .expect("the workbook is added")
        .data["id"]
        .as_u64()
        .expect("the workbook has an id");
    session
        .execute("grid.sheet.add", &json!({ "workbook": workbook, "name": "Sheet1" }))
        .expect("the sheet is added");
    workbook
}

/// **A recording is saved as a macro, and the macro runs its steps.**
#[test]
fn a_recording_is_saved_as_a_macro_and_the_macro_runs() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    // The recording begins.
    session
        .execute("grid.macro.record", &json!({ "workbook": workbook, "recording": true }))
        .expect("the recording begins");
    // Two commands run while it records.
    let sheet_id = session
        .document()
        .walk()
        .find(|node| node.kind == "grid.sheet")
        .map(|node| node.id)
        .expect("the sheet is there");
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet_id, "cell": "A1", "value": 1 }))
        .expect("the first cell is set");
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet_id, "cell": "A2", "value": 2 }))
        .expect("the second cell is set");
    // The recording is saved as a macro.
    let saved = session
        .execute("grid.macro.save", &json!({ "workbook": workbook, "name": "two cells" }))
        .expect("the macro is saved");
    assert_eq!(saved.data["steps"], json!(2), "the macro holds the two steps: {saved:?}");
    let macro_id = saved.data["id"].as_u64().expect("the macro has an id");
    // The macro is a **node** of its own kind.
    let node = session.document().node(macro_id).expect("the macro is there");
    assert_eq!(node.kind, "grid.macro", "a macro is a node of its own kind");
    // The macro is listed.
    let listed =
        session.execute("grid.macro.list", &json!({ "workbook": workbook })).expect("the macros are listed");
    let macros = listed.data["macros"].as_array().expect("the macros are there");
    assert_eq!(macros.len(), 1, "one macro is on the workbook: {macros:?}");
    assert_eq!(macros[0]["name"], json!("two cells"));
    // The macro is renamed.
    session
        .execute("grid.macro.rename", &json!({ "macro_id": macro_id, "name": "the two cells" }))
        .expect("the macro is renamed");
    let node = session.document().node(macro_id).expect("the macro is there");
    assert_eq!(node.name, "the two cells", "the macro has its new name");
    // The macro runs its steps.
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet_id, "cell": "A1", "value": 0 }))
        .expect("the cell is cleared");
    let ran = session.execute("grid.macro.run", &json!({ "macro_id": macro_id })).expect("the macro runs");
    assert_eq!(ran.data["steps"], json!(2), "both steps ran: {ran:?}");
    let sheet_node = session.document().node(sheet_id).expect("the sheet is there");
    let cells = sheet_node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["value"], json!(1.0), "the first step did its work");
    assert_eq!(cells["A2"]["value"], json!(2.0), "the second step did its work");
}

/// **A name that is already taken is refused by name.**
#[test]
fn a_name_that_is_already_taken_is_refused() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    session
        .execute("grid.macro.record", &json!({ "workbook": workbook, "recording": true }))
        .expect("the recording begins");
    session
        .execute("grid.macro.save", &json!({ "workbook": workbook, "name": "once" }))
        .expect("the macro is saved");
    session
        .execute("grid.macro.record", &json!({ "workbook": workbook, "recording": true }))
        .expect("the recording begins again");
    let failure = session
        .execute("grid.macro.save", &json!({ "workbook": workbook, "name": "once" }))
        .expect_err("the name is refused");
    let message = failure.to_string();
    assert!(message.contains("once"), "the refusal names the macro: {message}");
}

/// **A workbook that does not record has nothing to save.**
#[test]
fn a_workbook_that_does_not_record_has_nothing_to_save() {
    let mut session = session();
    let workbook = a_workbook(&mut session);
    let failure = session
        .execute("grid.macro.save", &json!({ "workbook": workbook, "name": "nothing" }))
        .expect_err("there is nothing to save");
    let message = failure.to_string();
    assert!(message.contains("not recording"), "the refusal says why: {message}");
}

/// **The steps of a macro are within the tree's own bound.**
#[test]
fn the_steps_of_a_macro_are_within_the_bound() {
    let steps = craftkit_plugin_grid::MAX_MACRO_STEPS;
    assert!(steps > 0, "the bound of a macro is named");
    let name = craftkit_plugin_grid::MAX_MACRO_NAME;
    assert!(name > 0, "the bound of the name of a macro is named");
}
