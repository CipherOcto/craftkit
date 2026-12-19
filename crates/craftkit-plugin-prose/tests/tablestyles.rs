//! The **table styles** and the **cell styles**: named sets of facts that the
//! table refers to.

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

/// A cell's style is the style it was given, and the style holds the facts
/// it was declared with.
#[test]
fn a_cell_takes_a_style_and_the_style_holds_its_facts() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 2, 2);
    let facts = facts_of(&session, table);
    assert_eq!(facts["table_style"], Json::Null, "a table has no style to begin with");
    assert_eq!(facts["styles"], json!({}), "and holds no styles");
    assert_eq!(facts["cell_styles"], json!([]), "and no cell is in a style");
    session
        .execute(
            "prose.table.style.set",
            &json!({
                "table": table,
                "name": "header",
                "facts": { "bold": true, "colour": "#112233" },
            }),
        )
        .expect("the table style is set");
    let facts = facts_of(&session, table);
    assert_eq!(
        facts["table_style"],
        json!({ "name": "header", "facts": { "bold": true, "colour": "#112233" } }),
        "the table's style holds the facts it was declared with"
    );
    let outcome = session
        .execute(
            "prose.table.cell.style.set",
            &json!({ "table": table, "row": 0, "column": 1, "name": "header" }),
        )
        .expect("the cell style is set");
    assert_eq!(outcome.data["style"], json!("header"), "the answer names the style");
    assert_eq!(
        outcome.data["facts"],
        json!({ "bold": true, "colour": "#112233" }),
        "and the facts the style holds"
    );
    let facts = facts_of(&session, table);
    assert_eq!(
        facts["cell_styles"],
        json!([{ "row": 0, "column": 1, "style": "header" }]),
        "the cell is in the style it was given"
    );
}

/// A second style is kept beside the first, and setting a style again
/// without facts keeps the facts it had.
#[test]
fn a_second_style_is_kept_beside_the_first() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 2, 2);
    session
        .execute(
            "prose.table.style.set",
            &json!({ "table": table, "name": "header", "facts": { "bold": true } }),
        )
        .expect("the first style is set");
    session
        .execute("prose.table.style.set", &json!({ "table": table, "name": "body", "facts": { "size": 10 } }))
        .expect("the second style is set");
    let facts = facts_of(&session, table);
    assert_eq!(
        facts["styles"],
        json!({ "header": { "bold": true }, "body": { "size": 10 } }),
        "the table holds both styles"
    );
    assert_eq!(facts["table_style"]["name"], json!("body"), "the table is in the style last set");
    session
        .execute("prose.table.style.set", &json!({ "table": table, "name": "header" }))
        .expect("the first style is set again");
    let facts = facts_of(&session, table);
    assert_eq!(facts["table_style"]["name"], json!("header"), "the table is in the first style again");
    assert_eq!(
        facts["table_style"]["facts"],
        json!({ "bold": true }),
        "and the style keeps the facts it had when the command gave none"
    );
}

/// A style the table does not have is refused by name, and so is a set of
/// facts that is not an object.
#[test]
fn a_style_the_table_does_not_have_is_refused_by_name() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 2, 2);
    session
        .execute(
            "prose.table.style.set",
            &json!({ "table": table, "name": "header", "facts": { "bold": true } }),
        )
        .expect("the style is set");
    let refused = session
        .execute(
            "prose.table.cell.style.set",
            &json!({ "table": table, "row": 0, "column": 0, "name": "missing" }),
        )
        .expect_err("the cell style is refused");
    assert!(refused.to_string().contains("missing"), "the refusal names the style: {refused}");
    assert!(refused.to_string().contains("has no style"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.table.style.set", &json!({ "table": table, "name": "odd", "facts": [1, 2, 3] }))
        .expect_err("the set of facts is refused");
    assert!(refused.to_string().contains("is not a set of facts"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "prose.table.cell.style.set",
            &json!({ "table": table, "row": 9, "column": 0, "name": "header" }),
        )
        .expect_err("the row is refused");
    assert!(refused.to_string().contains("has no row"), "the refusal says: {refused}");
    let refused = session
        .execute("prose.table.style.set", &json!({ "table": document, "name": "header" }))
        .expect_err("the node is refused");
    assert!(refused.to_string().contains("not a table"), "the refusal says: {refused}");
    let facts = facts_of(&session, table);
    assert_eq!(facts["cell_styles"], json!([]), "nothing is written by a refused command");
}

/// An empty name takes a cell's style away and takes the table's style away
/// while the named styles stay.
#[test]
fn an_empty_name_takes_the_style_away() {
    let mut session = session();
    let document = a_document(&mut session);
    let table = a_table(&mut session, document, 2, 2);
    session
        .execute(
            "prose.table.style.set",
            &json!({ "table": table, "name": "header", "facts": { "bold": true } }),
        )
        .expect("the style is set");
    session
        .execute(
            "prose.table.cell.style.set",
            &json!({ "table": table, "row": 1, "column": 0, "name": "header" }),
        )
        .expect("the cell style is set");
    let outcome = session
        .execute("prose.table.cell.style.set", &json!({ "table": table, "row": 1, "column": 0, "name": "" }))
        .expect("the cell style is taken away");
    assert_eq!(outcome.data["style"], Json::Null, "the answer says no style");
    let facts = facts_of(&session, table);
    assert_eq!(facts["cell_styles"], json!([]), "the cell is in no style");
    let outcome = session
        .execute("prose.table.style.set", &json!({ "table": table, "name": "" }))
        .expect("the table's style is taken away");
    assert_eq!(outcome.data["name"], Json::Null, "the answer says no style");
    let facts = facts_of(&session, table);
    assert_eq!(facts["table_style"], Json::Null, "the table is in no style");
    assert_eq!(facts["styles"], json!({ "header": { "bold": true } }), "the named style stays");
}
