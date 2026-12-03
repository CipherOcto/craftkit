//! The **style** of a table, and the **borders** and the **shading**
//! of its cells.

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

/// A **table** of two rows and two columns.
fn a_table(session: &mut Session, document: u64) -> u64 {
    let rows = vec![vec![json!(1), json!(2)], vec![json!(3), json!(4)]];
    let outcome = session
        .execute("prose.block.table.add", &json!({ "document": document, "rows": rows }))
        .expect("the table is added");
    outcome.data["id"].as_u64().expect("the table has an id")
}

/// A **style** of the document, and its id.
fn a_style(session: &mut Session, document: u64) -> u64 {
    let outcome = session
        .execute("prose.style.add", &json!({ "document": document, "name": "the grid" }))
        .expect("the style is added");
    outcome.data["id"].as_u64().expect("the style has an id")
}

/// The **style** of a table, as the command reads it.
fn style_of(session: &mut Session, table: u64) -> Json {
    let outcome =
        session.execute("prose.table.style.read", &json!({ "table": table })).expect("the style is read");
    outcome.data.clone()
}

/// The **borders** of a cell, as the command reads them.
fn borders_of(session: &mut Session, table: u64, row: u64, column: u64) -> Json {
    let outcome = session
        .execute("prose.cell.border.read", &json!({ "table": table, "row": row, "column": column }))
        .expect("the borders are read");
    outcome.data["borders"].clone()
}

/// The **shading** of a cell, as the command reads it.
fn shading_of(session: &mut Session, table: u64, row: u64, column: u64) -> Json {
    let outcome = session
        .execute("prose.cell.shading.read", &json!({ "table": table, "row": row, "column": column }))
        .expect("the shading is read");
    outcome.data["shading"].clone()
}

/// A table takes a **style**, and the style is read back as it was
/// set.
#[test]
fn a_table_takes_a_style_and_it_is_read_back() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);
    let style = a_style(&mut session, document);

    session
        .execute("prose.block.style", &json!({ "block": table, "style": style }))
        .expect("the style is put on the table");

    let answer = style_of(&mut session, table);
    assert_eq!(answer["style"], Json::from(style), "the table is in the style");
    assert_eq!(answer["name"], Json::String("the grid".to_string()), "and the style is named");
}

/// A table with **no style** says so.
#[test]
fn a_table_with_no_style_says_so() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    let answer = style_of(&mut session, table);
    assert_eq!(answer["style"], Json::Null, "the table is in no style");
}

/// A **cell** takes borders, and they are read back as they were
/// written.
#[test]
fn a_cell_takes_borders_and_they_are_read_back() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    session
        .execute(
            "prose.cell.border",
            &json!({
                "table": table,
                "row": 0,
                "column": 1,
                "kind": "box",
                "style": "double",
                "width": 2.0,
                "colour": "#334455",
            }),
        )
        .expect("the borders are set");

    let borders = borders_of(&mut session, table, 0, 1);
    assert_eq!(borders["top"]["style"], Json::String("double".to_string()), "the border is double");
    assert_eq!(borders["top"]["width"], Json::from(2.0), "and it is two points wide");
    assert_eq!(borders["top"]["colour"], Json::String("#334455".to_string()), "and it is slate");
    assert_eq!(borders["left"]["style"], Json::String("double".to_string()), "and every side has one");
}

/// A cell takes a **shading**, and it is read back as it was written.
#[test]
fn a_cell_takes_a_shading_and_it_is_read_back() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    session
        .execute("prose.cell.shading", &json!({ "table": table, "row": 1, "column": 0, "colour": "#eeddcc" }))
        .expect("the cell is shaded");

    assert_eq!(shading_of(&mut session, table, 1, 0), Json::String("#eeddcc".to_string()), "it is shaded");
}

/// A cell with **no shape** says so.
#[test]
fn a_cell_with_no_shape_says_so() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    assert_eq!(borders_of(&mut session, table, 0, 0), Json::Object(Default::default()), "it has no borders");
    assert_eq!(shading_of(&mut session, table, 0, 0), Json::Null, "and it is not shaded");
}

/// A **cell that is not there** is refused.
#[test]
fn a_cell_that_is_not_there_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    let error = session
        .execute("prose.cell.shading", &json!({ "table": table, "row": 9, "column": 0, "colour": "#eeddcc" }))
        .expect_err("that cell is not there");
    assert!(error.to_string().contains("row"), "the refusal says why, and it says {error}");

    let error = session
        .execute("prose.cell.border", &json!({ "table": table, "row": 0, "column": 9, "kind": "box" }))
        .expect_err("that cell is not there");
    assert!(error.to_string().contains("column"), "the refusal says why, and it says {error}");
}

/// A border that is **not the tree's** is refused, and so is a
/// shading that is not a colour.
#[test]
fn a_cell_shape_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    let error = session
        .execute(
            "prose.cell.border",
            &json!({ "table": table, "row": 0, "column": 0, "kind": "box", "style": "squiggly" }),
        )
        .expect_err("that style is not one of the tree's");
    assert!(error.to_string().contains("style"), "the refusal says why, and it says {error}");

    let error = session
        .execute(
            "prose.cell.shading",
            &json!({ "table": table, "row": 0, "column": 0, "colour": "not a colour" }),
        )
        .expect_err("that colour is not a colour");
    assert!(error.to_string().contains("colour"), "the refusal says why, and it says {error}");

    assert_eq!(shading_of(&mut session, table, 0, 0), Json::Null, "and nothing was shaded");
}

/// The shape of a cell **moves with the cell**: a row that goes in
/// pushes the shapes of the cells below it down.
#[test]
fn the_shape_of_a_cell_moves_with_the_cell() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    session
        .execute("prose.cell.shading", &json!({ "table": table, "row": 1, "column": 0, "colour": "#eeddcc" }))
        .expect("the cell is shaded");
    session
        .execute("prose.table.row.add", &json!({ "table": table, "at": 0 }))
        .expect("a row goes in at the top");

    assert_eq!(
        shading_of(&mut session, table, 2, 0),
        Json::String("#eeddcc".to_string()),
        "the shading moved down"
    );
    assert_eq!(shading_of(&mut session, table, 1, 0), Json::Null, "and the row above it has none");
}

/// A row that comes out takes the shape of that row with it.
#[test]
fn a_row_that_comes_out_takes_the_shape_with_it() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    session
        .execute("prose.cell.shading", &json!({ "table": table, "row": 0, "column": 0, "colour": "#eeddcc" }))
        .expect("the cell is shaded");
    session
        .execute("prose.table.row.remove", &json!({ "table": table, "row": 0 }))
        .expect("the row comes out");

    assert_eq!(shading_of(&mut session, table, 0, 0), Json::Null, "the shape went with the row");
}

/// A **column** that goes in pushes the shapes of the cells beside it
/// right, and a column that comes out takes them with it.
#[test]
fn the_shape_of_a_cell_moves_with_the_column() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document);

    session
        .execute("prose.cell.shading", &json!({ "table": table, "row": 0, "column": 1, "colour": "#eeddcc" }))
        .expect("the cell is shaded");
    session
        .execute("prose.table.column.add", &json!({ "table": table, "at": 0 }))
        .expect("a column goes in at the left");

    assert_eq!(
        shading_of(&mut session, table, 0, 2),
        Json::String("#eeddcc".to_string()),
        "the shading moved right"
    );

    session
        .execute("prose.table.column.remove", &json!({ "table": table, "column": 0 }))
        .expect("the column comes out");

    assert_eq!(
        shading_of(&mut session, table, 0, 1),
        Json::String("#eeddcc".to_string()),
        "the shading came back"
    );
}
