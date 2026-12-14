//! The **Python cell**: a cell whose code is written in another
//! language.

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

/// A **sheet** to put a cell on.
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

/// **A cell holds Python, and the tree does not run it.**
#[test]
fn a_cell_holds_python_and_the_tree_does_not_run_it() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute("grid.python.set", &json!({ "sheet": sheet, "cell": "A1", "code": "print('hello')" }))
        .expect("the cell holds Python");
    let node = session.document().node(sheet).expect("the sheet is there");
    let cells = node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["python"]["code"], json!("print('hello')"), "the code is held");
    assert_eq!(cells["A1"]["python"]["output"], json!("value"), "the cell gives back a value");
    // The tree does not run Python: the cell waits.
    assert_eq!(
        cells["A1"]["value"],
        json!({ "error": "#BLOCKED!" }),
        "the cell waits for something to run it"
    );
}

/// **The way a Python cell gives back is changed, and the code stays.**
#[test]
fn the_way_a_python_cell_gives_back_is_changed() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute("grid.python.set", &json!({ "sheet": sheet, "cell": "A1", "code": "x = 1" }))
        .expect("the cell holds Python");
    // Without a way given, the cell switches to the other one.
    session
        .execute("grid.python.output", &json!({ "sheet": sheet, "cell": "A1" }))
        .expect("the way is changed");
    let node = session.document().node(sheet).expect("the sheet is there");
    let cells = node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["python"]["output"], json!("object"), "the cell gives back an object");
    assert_eq!(cells["A1"]["python"]["code"], json!("x = 1"), "the cell keeps its code");
}

/// **A way that is not a way is refused by name, and so is a code that
/// is too long.**
#[test]
fn a_way_that_is_not_a_way_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let failure = session
        .execute(
            "grid.python.set",
            &json!({ "sheet": sheet, "cell": "A1", "code": "x = 1", "output": "picture" }),
        )
        .expect_err("the way is refused");
    let message = failure.to_string();
    assert!(message.contains("picture"), "the refusal names the way: {message}");
    // The **code** must fit in the formula limit of a spreadsheet.
    let long = "x = 1\n".repeat(2_000);
    let failure = session
        .execute("grid.python.set", &json!({ "sheet": sheet, "cell": "A1", "code": long }))
        .expect_err("the code is refused");
    let message = failure.to_string();
    assert!(message.contains("8192"), "the refusal names the bound: {message}");
}

/// **The code of a Python cell is within the tree's own bound.**
#[test]
fn the_code_of_a_python_cell_is_within_the_bound() {
    let bound = craftkit_plugin_grid::MAX_PYTHON_CHARS;
    assert!(bound > 0, "the bound of the code of a Python cell is named");
}
