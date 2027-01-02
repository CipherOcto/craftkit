//! **Step and Repeat**: copy a path into a grid of cells, or to fill a
//! sheet.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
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

/// A **rectangle**, and its id.
fn rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    outcome.data["id"].as_u64().expect("the rectangle has an id")
}

/// The **place** of a path.
fn place(session: &Session, id: u64) -> (f64, f64, f64, f64) {
    let node = session.document().node(id).expect("the path is there");
    let rect = node.rect.expect("the path has a place");
    (rect.x, rect.y, rect.w, rect.h)
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: Json) -> String {
    session.execute(command, &params).expect_err("the command is refused").to_string()
}

/// A two-by-three grid of rectangles is laid out in reading order with the
/// gap between the bounds.
#[test]
fn a_grid_of_copies_is_laid_out_with_the_gap_between_bounds() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let outcome = session
        .execute("vector.path.step.repeat", &json!({ "path": path, "rows": 2, "columns": 3, "gap": 5.0 }))
        .expect("the path is stepped and repeated");
    assert_eq!(outcome.data["rows"].as_u64(), Some(2));
    assert_eq!(outcome.data["columns"].as_u64(), Some(3));
    assert_eq!(outcome.data["count"].as_u64(), Some(6));
    let ids: Vec<u64> =
        outcome.data["ids"].as_array().expect("a list of ids").iter().filter_map(|id| id.as_u64()).collect();
    assert_eq!(ids.len(), 6, "six cells");
    assert_eq!(ids[0], path, "the first cell is the path itself");
    let expected = [(0.0, 0.0), (15.0, 0.0), (30.0, 0.0), (0.0, 15.0), (15.0, 15.0), (30.0, 15.0)];
    for (id, (x, y)) in ids.iter().zip(expected) {
        let (px, py, _, _) = place(&session, *id);
        assert!((px - x).abs() < 1e-9, "the cell is at {x}: {px}");
        assert!((py - y).abs() < 1e-9, "the cell is at {y}: {py}");
    }
}

/// The gaps across and down may be **different**, and a negative gap
/// overlaps the neighbours.
#[test]
fn gaps_across_and_down_are_separate() {
    let mut spaced = session();
    let path = rectangle(&mut spaced, 0.0, 0.0, 10.0, 10.0);
    let outcome = spaced
        .execute(
            "vector.path.step.repeat",
            &json!({ "path": path, "rows": 2, "columns": 2, "gap_x": 4.0, "gap_y": 8.0 }),
        )
        .expect("the path is stepped and repeated");
    let ids: Vec<u64> =
        outcome.data["ids"].as_array().expect("a list of ids").iter().filter_map(|id| id.as_u64()).collect();
    let (x, y, _, _) = place(&spaced, ids[3]);
    assert!((x - 14.0).abs() < 1e-9, "the second column is one pitch across: {x}");
    assert!((y - 18.0).abs() < 1e-9, "the second row is one pitch down: {y}");
    let mut overlapping = session();
    let path = rectangle(&mut overlapping, 0.0, 0.0, 10.0, 10.0);
    let outcome = overlapping
        .execute("vector.path.step.repeat", &json!({ "path": path, "rows": 1, "columns": 2, "gap": -2.0 }))
        .expect("the path is stepped and repeated");
    let ids: Vec<u64> =
        outcome.data["ids"].as_array().expect("a list of ids").iter().filter_map(|id| id.as_u64()).collect();
    let (x, _, _, _) = place(&overlapping, ids[1]);
    assert!((x - 8.0).abs() < 1e-9, "the copies overlap by two: {x}");
}

/// **Filling** a sheet moves the path to its corner plus the margin and
/// makes as many cells as fit, `rows` and `columns` ignored.
#[test]
fn filling_a_sheet_makes_as_many_cells_as_fit() {
    let mut session = session();
    let path = rectangle(&mut session, 50.0, 50.0, 10.0, 10.0);
    let outcome = session
        .execute(
            "vector.path.step.repeat",
            &json!({
                "path": path,
                "fill": true,
                "rows": 9,
                "columns": 9,
                "sheet": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 },
                "margin": 10.0,
                "gap": 5.0,
            }),
        )
        .expect("the sheet is filled");
    assert_eq!(outcome.data["rows"].as_u64(), Some(5), "five rows fit in eighty");
    assert_eq!(outcome.data["columns"].as_u64(), Some(5), "and five columns");
    assert_eq!(outcome.data["count"].as_u64(), Some(25));
    let (x, y, _, _) = place(&session, path);
    assert!((x - 10.0).abs() < 1e-9, "the path is at the margin: {x}");
    assert!((y - 10.0).abs() < 1e-9, "and down: {y}");
    let ids: Vec<u64> =
        outcome.data["ids"].as_array().expect("a list of ids").iter().filter_map(|id| id.as_u64()).collect();
    let (x, y, _, _) = place(&session, ids[24]);
    assert!((x - 70.0).abs() < 1e-9, "the last column is four pitches in: {x}");
    assert!((y - 70.0).abs() < 1e-9, "and four down: {y}");
}

/// **Rotating** columns turns every other column a half turn about the
/// centre of its cell.
#[test]
fn every_other_column_is_turned_a_half_turn() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 4.0);
    let outcome = session
        .execute(
            "vector.path.step.repeat",
            &json!({ "path": path, "rows": 1, "columns": 3, "rotate": "columns" }),
        )
        .expect("the path is stepped and repeated");
    let ids: Vec<u64> =
        outcome.data["ids"].as_array().expect("a list of ids").iter().filter_map(|id| id.as_u64()).collect();
    let scale = |id: u64| -> f64 {
        let node = session.document().node(id).expect("the path is there");
        node.data["transform"][0].as_f64().expect("the transform has a scale")
    };
    assert!((scale(ids[0]) - 1.0).abs() < 1e-9, "the first column is not turned");
    assert!((scale(ids[1]) + 1.0).abs() < 1e-9, "the middle column is turned");
    assert!((scale(ids[2]) - 1.0).abs() < 1e-9, "the third column is not turned");
    let (x, y, _, _) = place(&session, ids[1]);
    assert!((x - 10.0).abs() < 1e-9, "a half turn keeps the cell's place: {x}");
    assert!((y - 0.0).abs() < 1e-9, "and down: {y}");
}

/// One cell that leaves the path where it is reports the path and changes
/// nothing.
#[test]
fn one_cell_leaves_the_path_where_it_is() {
    let mut session = session();
    let path = rectangle(&mut session, 3.0, 4.0, 10.0, 10.0);
    let outcome =
        session.execute("vector.path.step.repeat", &json!({ "path": path })).expect("the command answers");
    assert_eq!(outcome.data["count"].as_u64(), Some(1));
    assert_eq!(outcome.data["ids"][0].as_u64(), Some(path));
    let (x, y, _, _) = place(&session, path);
    assert!((x - 3.0).abs() < 1e-9, "the path does not move: {x}");
    assert!((y - 4.0).abs() < 1e-9, "nor down: {y}");
}

/// The parameters a Step and Repeat cannot use are **refused by name**.
#[test]
fn the_refusals_are_by_name() {
    let mut session = session();
    let path = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let message =
        error(&mut session, "vector.path.step.repeat", json!({ "path": path, "rotate": "diagonal" }));
    assert!(message.contains("diagonal"), "the rotation is named: {message}");
    let message = error(
        &mut session,
        "vector.path.step.repeat",
        json!({ "path": path, "sheet": { "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 } }),
    );
    assert!(message.contains("only used when filling"), "a sheet needs fill: {message}");
    let message = error(
        &mut session,
        "vector.path.step.repeat",
        json!({ "path": path, "fill": true, "margin": -1.0, "sheet": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 } }),
    );
    assert!(message.contains("zero or more"), "the margin is checked: {message}");
    let message = error(
        &mut session,
        "vector.path.step.repeat",
        json!({ "path": path, "fill": true, "sheet": { "x": 0.0, "y": 0.0, "width": 5.0, "height": 100.0 } }),
    );
    assert!(message.contains("does not fit"), "the sheet is too small: {message}");
    let message = error(&mut session, "vector.path.step.repeat", json!({ "path": path, "rows": 0 }));
    assert!(message.contains("whole number"), "the row count is whole: {message}");
    let message = error(&mut session, "vector.path.step.repeat", json!({ "path": path, "columns": 1.5 }));
    assert!(message.contains("whole number"), "the column count is whole: {message}");
    let message = error(&mut session, "vector.path.step.repeat", json!({ "path": path, "gap": -10.0 }));
    assert!(message.contains("negative gap"), "a gap cannot close the pitch: {message}");
    let message =
        error(&mut session, "vector.path.step.repeat", json!({ "path": path, "rows": 200, "columns": 100 }));
    assert!(message.contains("10000"), "the cell bound is named: {message}");
}
