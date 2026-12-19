//! The **measurements** of a table: a row's height, a column's width and
//! the even division of a space.
//!
//! A row height and a column width are facts of the table and are read back
//! as they were set; a height or a width of zero or less is refused; and
//! distributing says the even number it divided to, and the rows or the
//! columns are that even.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked
/// into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_prose::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the prose battery.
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

/// A **document**.
fn a_document(session: &mut Session) -> u64 {
    let outcome = session
        .execute("prose.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **table** of the given number of rows and columns.
fn a_table(session: &mut Session, document: u64, rows: usize, columns: usize) -> u64 {
    let grid: Vec<Json> = (0..rows)
        .map(|row| {
            let cells: Vec<Json> = (0..columns).map(|column| json!(format!("r{row}c{column}"))).collect();
            Json::Array(cells)
        })
        .collect();
    let outcome = session
        .execute("prose.block.table.add", &json!({ "document": document, "rows": grid }))
        .expect("the table is added");
    outcome.data["id"].as_u64().expect("the table has an id")
}

/// The **facts** of a table, as the evaluator says them.
fn facts_of(session: &Session, table: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == table).expect("the table is in the plan").value.clone()
}

/// A row height and a column width are read back as they were set.
#[test]
fn a_height_and_a_width_are_read_back_as_they_were_set() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 3, 2);
    let facts = facts_of(&session, table);
    assert_eq!(facts["row_heights"], json!([null, null, null]), "a row has no height to begin with");
    assert_eq!(facts["column_widths"], json!([null, null]), "a column has no width to begin with");
    let outcome = session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 0, "height": 42.0 }))
        .expect("the height is set");
    assert_eq!(outcome.data["height"], json!(42.0));
    session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 2, "height": 18.0 }))
        .expect("the height is set");
    session
        .execute("prose.table.column.width", &json!({ "table": table, "column": 1, "width": 70.0 }))
        .expect("the width is set");
    let facts = facts_of(&session, table);
    assert_eq!(facts["row_heights"], json!([42.0, null, 18.0]), "the heights are the ones set");
    assert_eq!(facts["column_widths"], json!([null, 70.0]), "the widths are the ones set");
    session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 0, "height": 50.0 }))
        .expect("the height is set again");
    session
        .execute("prose.table.column.width", &json!({ "table": table, "column": 1, "width": 35.0 }))
        .expect("the width is set again");
    let facts = facts_of(&session, table);
    assert_eq!(facts["row_heights"], json!([50.0, null, 18.0]));
    assert_eq!(facts["column_widths"], json!([null, 35.0]));
}

/// The distribution says the even number it divided to, and the rows or
/// the columns are that even.
#[test]
fn the_distribution_says_the_even_number() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 3, 2);
    session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 0, "height": 10.0 }))
        .expect("the height is set");
    session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 1, "height": 20.0 }))
        .expect("the height is set");
    session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 2, "height": 30.0 }))
        .expect("the height is set");
    let outcome = session
        .execute("prose.table.distribute", &json!({ "table": table, "axis": "rows", "total": 90.0 }))
        .expect("the rows are distributed");
    assert_eq!(outcome.data["axis"], json!("rows"));
    assert_eq!(outcome.data["count"], json!(3));
    assert_eq!(outcome.data["even"], json!(30.0), "the even number it divided to");
    assert_eq!(facts_of(&session, table)["row_heights"], json!([30.0, 30.0, 30.0]), "the rows are that even");
    let outcome = session
        .execute("prose.table.distribute", &json!({ "table": table, "axis": "columns", "total": 100.0 }))
        .expect("the columns are distributed");
    assert_eq!(outcome.data["axis"], json!("columns"));
    assert_eq!(outcome.data["count"], json!(2));
    assert_eq!(outcome.data["even"], json!(50.0));
    let facts = facts_of(&session, table);
    assert_eq!(facts["column_widths"], json!([50.0, 50.0]), "the columns are that even");
    assert_eq!(facts["row_heights"], json!([30.0, 30.0, 30.0]), "the rows were not touched");
}

/// A height or a width of zero or less is refused.
#[test]
fn a_height_or_a_width_of_zero_or_less_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 3, 2);
    for height in [0.0, -1.0, -5.0] {
        let error = session
            .execute("prose.table.row.height", &json!({ "table": table, "row": 0, "height": height }))
            .expect_err("the height is refused");
        assert!(error.to_string().contains("above zero"), "the refusal says why: {error}");
    }
    for width in [0.0, -3.0] {
        let error = session
            .execute("prose.table.column.width", &json!({ "table": table, "column": 0, "width": width }))
            .expect_err("the width is refused");
        assert!(error.to_string().contains("above zero"), "the refusal says why: {error}");
    }
    for total in [0.0, -10.0] {
        let error = session
            .execute("prose.table.distribute", &json!({ "table": table, "axis": "rows", "total": total }))
            .expect_err("the total is refused");
        assert!(error.to_string().contains("above zero"), "the refusal says why: {error}");
    }
    let error = session
        .execute("prose.table.row.height", &json!({ "table": table, "row": 5, "height": 10.0 }))
        .expect_err("the row is not there");
    assert!(error.to_string().contains("has no row"), "the refusal says why: {error}");
    let error = session
        .execute("prose.table.column.width", &json!({ "table": table, "column": 4, "width": 10.0 }))
        .expect_err("the column is not there");
    assert!(error.to_string().contains("has no column"), "the refusal says why: {error}");
    let error = session
        .execute("prose.table.distribute", &json!({ "table": table, "axis": "diagonal", "total": 90.0 }))
        .expect_err("the axis is not one of the two");
    assert!(error.to_string().contains("not an axis"), "the refusal says why: {error}");
    let facts = facts_of(&session, table);
    assert_eq!(facts["row_heights"], json!([null, null, null]), "no height was written");
    assert_eq!(facts["column_widths"], json!([null, null]), "no width was written");
}

/// Adding and removing rows and columns keeps the measurements aligned to
/// the rows and columns they belong to.
#[test]
fn adding_and_removing_keeps_the_measurements_aligned() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 3, 2);
    for (row, height) in [(0, 10.0), (1, 20.0), (2, 30.0)] {
        session
            .execute("prose.table.row.height", &json!({ "table": table, "row": row, "height": height }))
            .expect("the height is set");
    }
    session
        .execute("prose.table.column.width", &json!({ "table": table, "column": 0, "width": 40.0 }))
        .expect("the width is set");
    session
        .execute("prose.table.column.width", &json!({ "table": table, "column": 1, "width": 60.0 }))
        .expect("the width is set");
    session.execute("prose.table.row.add", &json!({ "table": table, "at": 1 })).expect("a row is put in");
    assert_eq!(facts_of(&session, table)["row_heights"], json!([10.0, null, 20.0, 30.0]));
    session
        .execute("prose.table.column.remove", &json!({ "table": table, "column": 0 }))
        .expect("a column is taken out");
    assert_eq!(facts_of(&session, table)["column_widths"], json!([60.0]));
    session
        .execute("prose.table.column.add", &json!({ "table": table, "at": 0 }))
        .expect("a column is put in");
    assert_eq!(facts_of(&session, table)["column_widths"], json!([null, 60.0]));
    session
        .execute("prose.table.row.remove", &json!({ "table": table, "row": 2 }))
        .expect("a row is taken out");
    assert_eq!(facts_of(&session, table)["row_heights"], json!([10.0, null, 30.0]));
}
