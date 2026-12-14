//! The **views** of a sheet: the panes of it and the arrangements that
//! are saved.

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

/// A **sheet**, and its id.
fn a_sheet(session: &mut Session) -> u64 {
    let outcome =
        session.execute("grid.workbook.add", &json!({ "name": "the book" })).expect("the workbook is added");
    let workbook = outcome.data["id"].as_u64().expect("the workbook has an id");
    let outcome = session
        .execute("grid.sheet.add", &json!({ "workbook": workbook, "name": "the sheet" }))
        .expect("the sheet is added");
    outcome.data["id"].as_u64().expect("the sheet has an id")
}

/// The **view** of a sheet, as it is read.
fn view_of(session: &mut Session, sheet: u64) -> craftkit_sdk::serde_json::Value {
    let outcome = session.execute("grid.sheet.view", &json!({ "sheet": sheet })).expect("the view is read");
    outcome.data["view"].clone()
}

/// **A split pane round-trips through the document.**
#[test]
fn a_split_pane_round_trips() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let outcome = session
        .execute("grid.view.split", &json!({ "sheet": sheet, "cell": "B2" }))
        .expect("the panes are split");
    assert_eq!(outcome.data["split"], json!([1, 1]), "the split is at the cell: {outcome:?}");
    let view = view_of(&mut session, sheet);
    assert_eq!(view["split"], json!([1, 1]), "and the sheet holds it: {view:?}");
    // A split at the **first cell** is no split.
    session
        .execute("grid.view.split", &json!({ "sheet": sheet, "cell": "A1" }))
        .expect("the panes are split");
    let view = view_of(&mut session, sheet);
    assert_eq!(view["split"], json!(null), "a split of the first cell is no split: {view:?}");
    session
        .execute("grid.view.split", &json!({ "sheet": sheet, "cell": "C3" }))
        .expect("the panes are split");
    session.execute("grid.view.split.delete", &json!({ "sheet": sheet })).expect("the split is taken away");
    let view = view_of(&mut session, sheet);
    assert_eq!(view["split"], json!(null), "and the split is gone: {view:?}");
}

/// **A split is not a freeze.**
#[test]
fn a_split_is_not_a_freeze() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute("grid.sheet.freeze", &json!({ "sheet": sheet, "cell": "B2" }))
        .expect("the panes are frozen");
    session
        .execute("grid.view.split", &json!({ "sheet": sheet, "cell": "C3" }))
        .expect("the panes are split");
    let view = view_of(&mut session, sheet);
    assert_eq!(view["freeze"], json!([1, 1]), "the panes are frozen: {view:?}");
    assert_eq!(view["split"], json!([2, 2]), "and they are split: {view:?}");
}

/// **A saved view round-trips through the document.**
#[test]
fn a_saved_view_round_trips() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute("grid.sheet.view", &json!({ "sheet": sheet, "gridlines": false }))
        .expect("the view is set");
    session
        .execute("grid.sheet.zoom", &json!({ "sheet": sheet, "percent": 150.0 }))
        .expect("the zoom is set");
    session
        .execute("grid.view.save", &json!({ "sheet": sheet, "name": "mine" }))
        .expect("the arrangement is saved");
    // The sheet changes after the view was saved.
    session
        .execute("grid.sheet.view", &json!({ "sheet": sheet, "gridlines": true }))
        .expect("the view is set");
    session
        .execute("grid.sheet.zoom", &json!({ "sheet": sheet, "percent": 200.0 }))
        .expect("the zoom is set");
    session
        .execute("grid.view.show", &json!({ "sheet": sheet, "name": "mine" }))
        .expect("the view is put back");
    let view = view_of(&mut session, sheet);
    assert_eq!(view["gridlines"], json!(false), "the gridlines are as they were saved: {view:?}");
    let outcome = session.execute("grid.sheet.view", &json!({ "sheet": sheet })).expect("the view is read");
    assert_eq!(outcome.data["view"]["gridlines"], json!(false));
}

/// **The saved views of a sheet are read, and one may be taken away.**
#[test]
fn the_saved_views_are_read_and_one_may_be_taken_away() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute("grid.view.save", &json!({ "sheet": sheet, "name": "mine" }))
        .expect("the arrangement is saved");
    session
        .execute("grid.view.save", &json!({ "sheet": sheet, "name": "yours" }))
        .expect("the arrangement is saved");
    let outcome = session.execute("grid.view.list", &json!({ "sheet": sheet })).expect("the views are read");
    let views = outcome.data["views"].as_array().expect("the views are a list");
    assert_eq!(views.len(), 2, "two views are saved: {views:?}");
    assert_eq!(views[0]["name"], json!("mine"));
    session
        .execute("grid.view.delete", &json!({ "sheet": sheet, "name": "mine" }))
        .expect("the view is taken away");
    let outcome = session.execute("grid.view.list", &json!({ "sheet": sheet })).expect("the views are read");
    let views = outcome.data["views"].as_array().expect("the views are a list");
    assert_eq!(views.len(), 1, "one view is left: {views:?}");
}

/// **A saved view that names no arrangement is refused.**
#[test]
fn a_view_that_names_no_arrangement_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let outcome = session.execute("grid.view.save", &json!({ "sheet": sheet, "name": "  " }));
    assert!(outcome.is_err(), "a name that is not nothing is refused");
    let outcome = session.execute("grid.view.show", &json!({ "sheet": sheet, "name": "mine" }));
    assert!(outcome.is_err(), "there is no view called `mine`");
    let outcome = session.execute("grid.view.delete", &json!({ "sheet": sheet, "name": "mine" }));
    assert!(outcome.is_err(), "and none to take away");
    session
        .execute("grid.view.save", &json!({ "sheet": sheet, "name": "mine" }))
        .expect("the arrangement is saved");
    let outcome = session.execute("grid.view.save", &json!({ "sheet": sheet, "name": "mine" }));
    assert!(outcome.is_err(), "a name that is already saved is refused");
}
