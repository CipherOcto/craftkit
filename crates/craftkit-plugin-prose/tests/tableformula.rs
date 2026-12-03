//! The **formula** of a cell: what it says, and what it gives.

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

/// The **formula** of a cell and the value it gives.
fn formula_of(session: &mut Session, table: u64, row: usize, column: usize) -> (Json, Json, Json) {
    let outcome = session
        .execute("prose.table.formula.read", &json!({ "table": table, "row": row, "column": column }))
        .expect("the formula is read");
    (outcome.data["formula"].clone(), outcome.data["value"].clone(), outcome.data["reason"].clone())
}

/// A formula is **read back** as the formula it is.
#[test]
fn a_formula_is_read_back_as_the_formula_it_is() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a"), json!("b")]]);

    session
        .execute("prose.table.formula", &json!({ "table": table, "row": 0, "column": 0, "formula": "=1+2" }))
        .expect("the formula is set");

    let (formula, value, reason) = formula_of(&mut session, table, 0, 0);
    assert_eq!(formula, Json::String("=1+2".to_string()), "the formula is read back as it is");
    assert_eq!(value, Json::from(3.0), "and the value it gives is three");
    assert_eq!(reason, Json::Null, "and there is no reason it fails");
}

/// The value of a cell with a formula is **derived**: it follows the
/// cells the formula reads.
#[test]
fn the_value_of_a_cell_with_a_formula_follows_the_cells_it_reads() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!(2), json!(3)], vec![json!(0), json!(0)]]);

    session
        .execute(
            "prose.table.formula",
            &json!({ "table": table, "row": 1, "column": 1, "formula": "=SUM(ABOVE)" }),
        )
        .expect("the formula is set");
    let (_, value, _) = formula_of(&mut session, table, 1, 1);
    assert_eq!(value, Json::from(3.0), "the cell above holds three");

    // The cell above changes, and the value follows it.
    session
        .execute("prose.table.cell.set", &json!({ "table": table, "row": 0, "column": 1, "value": 10 }))
        .expect("the cell is set");
    let (_, value, _) = formula_of(&mut session, table, 1, 1);
    assert_eq!(value, Json::from(10.0), "and the value follows the cell");
}

/// A formula that names a column that is **not there** is refused, and
/// it is not stored.
#[test]
fn a_formula_that_names_a_column_that_is_not_there_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a"), json!("b")]]);

    let value = session
        .execute("prose.table.formula", &json!({ "table": table, "row": 0, "column": 0, "formula": "=C1" }))
        .expect_err("a formula that names a column that is not there is refused");
    assert!(value.to_string().contains("column"), "the refusal says why, and it says {}", value);

    // And the cell holds what it held.
    let outcome = session
        .execute("prose.table.cell.get", &json!({ "table": table, "row": 0, "column": 0 }))
        .expect("the cell is read");
    assert_eq!(outcome.data["value"], Json::String("a".to_string()), "the cell is as it was");
}

/// A formula that is not a formula is **refused**.
#[test]
fn a_formula_that_is_not_a_formula_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a")]]);

    // A function the tree does not have.
    let value = session
        .execute(
            "prose.table.formula",
            &json!({ "table": table, "row": 0, "column": 0, "formula": "=MEDIAN(1)" }),
        )
        .expect_err("a function the tree does not have is refused");
    assert!(value.to_string().contains("MEDIAN"), "the refusal says why, and it says {}", value);

    // A formula with no arguments.
    let value = session
        .execute(
            "prose.table.formula",
            &json!({ "table": table, "row": 0, "column": 0, "formula": "=SUM()" }),
        )
        .expect_err("a function with no arguments is refused");
    assert!(value.to_string().contains("SUM"), "the refusal says why, and it says {}", value);

    // A division by zero.
    let value = session
        .execute("prose.table.formula", &json!({ "table": table, "row": 0, "column": 0, "formula": "=1/0" }))
        .expect_err("a division by zero is refused");
    assert!(value.to_string().contains("zero"), "the refusal says why, and it says {}", value);
}

/// A cell with **no formula** reports no value.
#[test]
fn a_cell_with_no_formula_reports_no_value() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a")]]);

    let (formula, value, reason) = formula_of(&mut session, table, 0, 0);
    assert_eq!(formula, Json::Null, "there is no formula");
    assert_eq!(value, Json::Null, "and no value to give");
    assert_eq!(reason, Json::Null, "and no reason it fails");
}

/// The cell's **value** is what it holds, and the formula's value is
/// derived.
#[test]
fn the_value_of_a_cell_is_what_it_holds_or_what_its_formula_gives() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a"), json!(0)]]);

    session
        .execute("prose.table.formula", &json!({ "table": table, "row": 0, "column": 1, "formula": "=2*3" }))
        .expect("the formula is set");

    let outcome = session
        .execute("prose.table.cell.get", &json!({ "table": table, "row": 0, "column": 0 }))
        .expect("the cell is read");
    assert_eq!(outcome.data["value"], Json::String("a".to_string()), "the first cell holds what it holds");

    let outcome = session
        .execute("prose.table.cell.get", &json!({ "table": table, "row": 0, "column": 1 }))
        .expect("the cell is read");
    assert_eq!(outcome.data["value"], Json::from(6.0), "and the second holds what its formula gives");
}

/// The **functions** and the **directions** are the tree's own.
#[test]
fn the_functions_and_the_directions_work() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(
        &mut session,
        document,
        vec![vec![json!(1), json!(2), json!(3)], vec![json!(0), json!(0), json!(0)]],
    );

    let set = |session: &mut Session, column: usize, formula: &str| {
        session
            .execute(
                "prose.table.formula",
                &json!({ "table": table, "row": 1, "column": column, "formula": formula }),
            )
            .expect("the formula is set");
    };

    set(&mut session, 0, "=SUM(ABOVE)");
    set(&mut session, 1, "=AVERAGE(ABOVE)");
    set(&mut session, 2, "=MAX(ABOVE)");

    let (_, sum, _) = formula_of(&mut session, table, 1, 0);
    assert_eq!(sum, Json::from(1.0), "the sum of one is one");
    let (_, average, _) = formula_of(&mut session, table, 1, 1);
    assert_eq!(average, Json::from(2.0), "the average of two is two");
    let (_, max, _) = formula_of(&mut session, table, 1, 2);
    assert_eq!(max, Json::from(3.0), "the largest of three is three");
}

/// A formula that reads **itself** is refused: the reading is bounded.
#[test]
fn a_formula_that_reads_itself_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!(0)]]);

    let value = session
        .execute("prose.table.formula", &json!({ "table": table, "row": 0, "column": 0, "formula": "=A1+1" }))
        .expect_err("a formula that reads itself is refused");
    assert!(value.to_string().contains("reads itself"), "the refusal says why, and it says {}", value);
}

/// A formula is set by its own command, and not through the cell.
#[test]
fn a_formula_is_not_set_through_the_cell() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, vec![vec![json!("a")]]);

    let value = session
        .execute(
            "prose.table.cell.set",
            &json!({ "table": table, "row": 0, "column": 0, "value": { "formula": "=1+1" } }),
        )
        .expect_err("a formula is not set through the cell");
    assert!(
        value.to_string().contains("prose.table.formula"),
        "the refusal says where, and it says {}",
        value
    );
}
