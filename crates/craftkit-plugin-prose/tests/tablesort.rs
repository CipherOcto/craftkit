//! The **sort** of a table: the rows come back in the order the sort
//! names.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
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

/// A **table** of rows of values.
fn a_table(session: &mut Session, document: u64, rows: Vec<Vec<Json>>) -> u64 {
    let outcome = session
        .execute("prose.block.table.add", &json!({ "document": document, "rows": rows }))
        .expect("the table is added");
    outcome.data["id"].as_u64().expect("the table has an id")
}

/// The rows come back in the order the sort names.
#[test]
fn the_rows_come_back_in_the_order_the_sort_names() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(
        &mut session,
        document,
        vec![vec![json!("b"), json!(2)], vec![json!("a"), json!(1)], vec![json!("c"), json!(3)]],
    );

    let outcome = session
        .execute("prose.table.sort", &json!({ "table": table, "column": 0 }))
        .expect("the rows are sorted");

    let rows = outcome.data["rows"].as_array().expect("the rows are a list").clone();
    assert_eq!(rows[0][0], Json::String("a".to_string()), "the first row is the first");
    assert_eq!(rows[1][0], Json::String("b".to_string()), "and the second is the second");
    assert_eq!(rows[2][0], Json::String("c".to_string()), "and the third is the third");
}

/// A column that is **not in the table** is refused.
#[test]
fn a_column_that_is_not_in_the_table_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a"), json!(1)]]);

    let value = session
        .execute("prose.table.sort", &json!({ "table": table, "column": 5 }))
        .expect_err("a column that is not in the table is refused");
    assert!(value.to_string().contains("column"), "the refusal says why, and it says {}", value);

    // And the rows are as they were.
    let outcome = session
        .execute("prose.table.cell.get", &json!({ "table": table, "row": 0, "column": 0 }))
        .expect("the cell is read");
    assert_eq!(outcome.data["value"], Json::String("a".to_string()), "the table is as it was");
}

/// Rows whose cells are **equal** keep the order they had.
#[test]
fn rows_whose_cells_are_equal_keep_the_order_they_had() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(
        &mut session,
        document,
        vec![vec![json!("same"), json!("first")], vec![json!("same"), json!("second")]],
    );

    let outcome = session
        .execute("prose.table.sort", &json!({ "table": table, "column": 0 }))
        .expect("the rows are sorted");

    let rows = outcome.data["rows"].as_array().expect("the rows are a list").clone();
    assert_eq!(rows[0][1], Json::String("first".to_string()), "the first row is still the first");
    assert_eq!(rows[1][1], Json::String("second".to_string()), "and the second is still the second");
}

/// The order is the tree's own: the numbers come before the texts, and
/// the cells that hold nothing come last.
#[test]
fn the_order_is_the_trees_own() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(
        &mut session,
        document,
        vec![vec![json!("text")], vec![json!(2)], vec![Json::Null], vec![json!(10)], vec![json!("another")]],
    );

    let outcome = session
        .execute("prose.table.sort", &json!({ "table": table, "column": 0 }))
        .expect("the rows are sorted");

    let rows = outcome.data["rows"].as_array().expect("the rows are a list").clone();
    assert_eq!(rows[0][0], json!(2), "the smaller number is first");
    assert_eq!(rows[1][0], json!(10), "and then the larger one");
    assert_eq!(rows[2][0], Json::String("another".to_string()), "and then the texts");
    assert_eq!(rows[3][0], Json::String("text".to_string()), "and then the other text");
    assert_eq!(rows[4][0], Json::Null, "and the cell that holds nothing is last");
}

/// The order may be the **other way round**.
#[test]
fn the_order_may_be_the_other_way_round() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!(1)], vec![json!(2)], vec![json!(3)]]);

    let outcome = session
        .execute("prose.table.sort", &json!({ "table": table, "column": 0, "descending": true }))
        .expect("the rows are sorted");

    let rows = outcome.data["rows"].as_array().expect("the rows are a list").clone();
    assert_eq!(rows[0][0], json!(3), "the largest is first");
    assert_eq!(rows[2][0], json!(1), "and the smallest is last");
}

/// The **header row** is not sorted: it is the header.
#[test]
fn the_header_row_is_not_sorted() {
    let mut session = session();
    let document = a_document(&mut session);
    let table =
        a_table(&mut session, document, vec![vec![json!("name")], vec![json!("b")], vec![json!("a")]]);

    session
        .execute("prose.table.header", &json!({ "table": table, "header": true }))
        .expect("the table has a header");
    let outcome = session
        .execute("prose.table.sort", &json!({ "table": table, "column": 0 }))
        .expect("the rows are sorted");

    let rows = outcome.data["rows"].as_array().expect("the rows are a list").clone();
    assert_eq!(rows[0][0], Json::String("name".to_string()), "the header is the header");
    assert_eq!(rows[1][0], Json::String("a".to_string()), "and the rows under it are sorted");
}
