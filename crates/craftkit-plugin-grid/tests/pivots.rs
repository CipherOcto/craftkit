//! The **pivot** of a sheet: the rows gathered by a field and the
//! numbers put together.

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

/// A **workbook** with a **sheet** in it.
fn a_workbook(session: &mut Session) -> (u64, u64) {
    let outcome =
        session.execute("grid.workbook.add", &json!({ "name": "the book" })).expect("the workbook is added");
    let workbook = outcome.data["id"].as_u64().expect("the workbook has an id");
    let outcome = session
        .execute("grid.sheet.add", &json!({ "workbook": workbook, "name": "Sheet1" }))
        .expect("the sheet is added");
    let sheet = outcome.data["id"].as_u64().expect("the sheet has an id");
    (workbook, sheet)
}

/// A **text** in a cell.
fn a_text(session: &mut Session, sheet: u64, cell: &str, text: &str) {
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet, "cell": cell, "value": text }))
        .expect("the cell is set");
}

/// A **number** in a cell.
fn a_number(session: &mut Session, sheet: u64, cell: &str, value: f64) {
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet, "cell": cell, "value": value }))
        .expect("the cell is set");
}

/// A sheet of three **spendings**: ann three in 2024, bob five in 2024
/// and ann two in 2025.
fn a_sheet(session: &mut Session) -> u64 {
    let (_, sheet) = a_workbook(session);
    a_text(session, sheet, "A1", "who");
    a_text(session, sheet, "B1", "amount");
    a_text(session, sheet, "C1", "when");
    a_text(session, sheet, "A2", "ann");
    a_number(session, sheet, "B2", 3.0);
    a_number(session, sheet, "C2", 2024.0);
    a_text(session, sheet, "A3", "bob");
    a_number(session, sheet, "B3", 5.0);
    a_number(session, sheet, "C3", 2024.0);
    a_text(session, sheet, "A4", "ann");
    a_number(session, sheet, "B4", 2.0);
    a_number(session, sheet, "C4", 2025.0);
    sheet
}

/// The **rows** of a summary.
fn rows(session: &mut Session, sheet: u64, name: &str) -> Vec<craftkit_sdk::serde_json::Value> {
    let outcome = session
        .execute("grid.pivot.read", &json!({ "sheet": sheet, "name": name }))
        .expect("the pivot is read");
    outcome.data["rows"].as_array().expect("the rows are a list").clone()
}

/// **A pivot gathers the rows and sums the numbers.**
#[test]
fn a_pivot_sums_the_numbers_of_a_group() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by who", "range": "A1:C4", "row": "A", "value": "B" }),
        )
        .expect("the pivot is made");
    let rows = rows(&mut session, sheet, "by who");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["key"], "ann");
    assert_eq!(rows[0]["value"], 5.0);
    assert_eq!(rows[1]["key"], "bob");
    assert_eq!(rows[1]["value"], 5.0);
}

/// **A pivot with a column field spreads the groups over the columns.**
#[test]
fn a_pivot_spreads_the_groups_over_the_columns() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by who and when",
                "range": "A1:C4",
                "row": "A",
                "column": "C",
                "value": "B",
            }),
        )
        .expect("the pivot is made");
    let outcome = session
        .execute("grid.pivot.read", &json!({ "sheet": sheet, "name": "by who and when" }))
        .expect("the pivot is read");
    let columns = outcome.data["columns"].as_array().expect("the columns are a list");
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[0], 2024.0);
    assert_eq!(columns[1], 2025.0);
    let rows = rows(&mut session, sheet, "by who and when");
    assert_eq!(rows[0]["key"], "ann");
    assert_eq!(rows[0]["values"]["2024"], 3.0);
    assert_eq!(rows[0]["values"]["2025"], 2.0);
    assert_eq!(rows[0]["total"], 5.0);
    assert_eq!(rows[1]["key"], "bob");
    assert_eq!(rows[1]["values"]["2024"], 5.0);
    assert!(rows[1]["values"]["2025"].is_null(), "a group with no number has no value");
}

/// **The average is the average of the group.**
#[test]
fn a_pivot_averages_the_numbers_of_a_group() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by who",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "average",
            }),
        )
        .expect("the pivot is made");
    let rows = rows(&mut session, sheet, "by who");
    assert_eq!(rows[0]["key"], "ann");
    assert_eq!(rows[0]["value"], 2.5);
}

/// **The count counts the rows of the group.**
#[test]
fn a_pivot_counts_the_rows_of_a_group() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by who",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "count",
            }),
        )
        .expect("the pivot is made");
    let rows = rows(&mut session, sheet, "by who");
    assert_eq!(rows[0]["key"], "ann");
    assert_eq!(rows[0]["value"], 2.0);
}

/// **A group with no number has no value.**
#[test]
fn a_group_with_no_number_has_no_value() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by who", "range": "A1:C4", "row": "A", "value": "B" }),
        )
        .expect("the pivot is made");
    session
        .execute("grid.cell.clear", &json!({ "sheet": sheet, "cell": "B2" }))
        .expect("the cell is emptied");
    session
        .execute("grid.cell.clear", &json!({ "sheet": sheet, "cell": "B4" }))
        .expect("the cell is emptied");
    let rows = rows(&mut session, sheet, "by who");
    assert_eq!(rows[0]["key"], "ann");
    assert!(rows[0]["value"].is_null(), "a group with no number has no value");
    assert_eq!(rows[1]["key"], "bob");
    assert_eq!(rows[1]["value"], 5.0);
}

/// **A header that does not name a field is refused.**
#[test]
fn a_header_that_does_not_name_a_field_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet, "cell": "B1", "value": 7 }))
        .expect("the cell is set");
    let failure = session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by who", "range": "A1:C4", "row": "A", "value": "B" }),
        )
        .expect_err("the pivot is refused");
    let message = failure.to_string();
    assert!(message.contains("B1"), "the refusal says which cell: {message}");
    assert!(message.contains("a field is named by its header"), "the refusal says why: {message}");
}

/// **A value that is not a number is refused.**
#[test]
fn a_value_that_is_not_a_number_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by who", "range": "A1:C4", "row": "A", "value": "B" }),
        )
        .expect("the pivot is made");
    a_text(&mut session, sheet, "B2", "three");
    let failure = session
        .execute("grid.pivot.read", &json!({ "sheet": sheet, "name": "by who" }))
        .expect_err("the summary is refused");
    let message = failure.to_string();
    assert!(message.contains("B2"), "the refusal says which cell: {message}");
}

/// **A way of putting numbers together that is not one of the five is
/// refused.**
#[test]
fn an_aggregate_that_is_not_one_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let failure = session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by who",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "median",
            }),
        )
        .expect_err("the pivot is refused");
    let message = failure.to_string();
    assert!(
        message
            .contains(
                "sum, average, min, max, count, countNumbers, product, stdDev, stdDevP, var, varP or distinctCount"
            ),
        "the refusal says why: {message}"
    );
}

/// **The summary is derived: a number that is changed is in the
/// summary.**
#[test]
fn the_summary_is_derived_from_the_cells() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by who", "range": "A1:C4", "row": "A", "value": "B" }),
        )
        .expect("the pivot is made");
    a_number(&mut session, sheet, "B2", 30.0);
    let rows = rows(&mut session, sheet, "by who");
    assert_eq!(rows[0]["value"], 32.0);
}

/// **A pivot is taken away and the cells stay.**
#[test]
fn a_pivot_is_taken_away() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by who", "range": "A1:C4", "row": "A", "value": "B" }),
        )
        .expect("the pivot is made");
    session
        .execute("grid.pivot.remove", &json!({ "sheet": sheet, "name": "by who" }))
        .expect("the pivot is taken away");
    let failure = session
        .execute("grid.pivot.read", &json!({ "sheet": sheet, "name": "by who" }))
        .expect_err("there is no pivot now");
    let message = failure.to_string();
    assert!(message.contains("there is no pivot"), "the refusal says why: {message}");
}

/// **A pivot may put the numbers together in more ways than a sum.**
#[test]
fn a_pivot_puts_the_numbers_together_in_more_ways() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    // The **product** of the numbers of a group.
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "the product",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "product",
            }),
        )
        .expect("the pivot is made");
    let made = rows(&mut session, sheet, "the product");
    assert_eq!(made[0]["key"], "ann");
    assert_eq!(made[0]["value"], 6.0, "three times two");
    assert_eq!(made[1]["value"], 5.0, "and five times one");
    // How many of them are **numbers**.
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "the numbers",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "countNumbers",
            }),
        )
        .expect("the pivot is made");
    let counted = rows(&mut session, sheet, "the numbers");
    assert_eq!(counted[0]["value"], 2.0, "two numbers");
    assert_eq!(counted[1]["value"], 1.0, "and one");
}

/// **The spread of a group is the spread of its numbers.**
#[test]
fn a_pivot_measures_the_spread_of_a_group() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "the variance",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "var",
            }),
        )
        .expect("the pivot is made");
    let spread = rows(&mut session, sheet, "the variance");
    assert_eq!(spread[0]["key"], "ann");
    assert_eq!(spread[0]["value"], 0.5, "the variance of three and two");
    assert!(spread[1]["value"].is_null(), "and a group of one number has no variance");
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "the spread",
                "range": "A1:C4",
                "row": "A",
                "value": "B",
                "aggregate": "stdDevP",
            }),
        )
        .expect("the pivot is made");
    let measured = rows(&mut session, sheet, "the spread");
    assert_eq!(measured[0]["value"], 0.5, "the spread of three and two");
}

/// A sheet of **customers**: ann three in 2024, bob five in 2024 and
/// ann two in 2025.
fn a_sheet_of_customers(session: &mut Session) -> u64 {
    let (_, sheet) = a_workbook(session);
    a_text(session, sheet, "A1", "region");
    a_text(session, sheet, "B1", "customer");
    a_text(session, sheet, "A2", "East");
    a_text(session, sheet, "B2", "Alice");
    a_text(session, sheet, "A3", "East");
    a_text(session, sheet, "B3", "Bob");
    a_text(session, sheet, "A4", "East");
    a_text(session, sheet, "B4", "alice");
    a_text(session, sheet, "A5", "West");
    a_text(session, sheet, "B5", "Alice");
    a_text(session, sheet, "A6", "West");
    a_text(session, sheet, "B6", "Charlie");
    sheet
}

/// The **summary** of a pivot.
fn summary_of(session: &mut Session, sheet: u64, name: &str) -> craftkit_sdk::serde_json::Value {
    let outcome = session
        .execute("grid.pivot.read", &json!({ "sheet": sheet, "name": name }))
        .expect("the pivot is read");
    outcome.data.clone()
}

/// **A pivot may count the different values of a group.**
#[test]
fn a_pivot_counts_the_different_values_of_a_group() {
    let mut session = session();
    let sheet = a_sheet_of_customers(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by region",
                "range": "A1:B6",
                "row": "A",
                "value": "B",
                "aggregate": "distinctCount",
            }),
        )
        .expect("the pivot is made");
    let summary = summary_of(&mut session, sheet, "by region");
    assert_eq!(summary["aggregate"], json!("distinctCount"), "the way is said: {summary:?}");
    let rows = summary["rows"].as_array().expect("the rows are a list");
    let east = rows.iter().find(|row| row["key"] == json!("East")).expect("the East is there");
    assert_eq!(east["value"], json!(2.0), "Alice and Bob are two customers: {east:?}");
    let west = rows.iter().find(|row| row["key"] == json!("West")).expect("the West is there");
    assert_eq!(west["value"], json!(2.0), "Alice and Charlie are two customers: {west:?}");
}

/// **A name is a name whatever its case, and an empty cell is not a
/// value.**
#[test]
fn a_name_is_a_name_whatever_its_case() {
    let mut session = session();
    let sheet = a_sheet_of_customers(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by region",
                "range": "A1:B6",
                "row": "A",
                "value": "B",
                "aggregate": "distinctCount",
            }),
        )
        .expect("the pivot is made");
    let rows = rows(&mut session, sheet, "by region");
    let east = rows.iter().find(|row| row["key"] == json!("East")).expect("the East is there");
    assert_eq!(east["value"], json!(2.0), "`alice` is `Alice`: {east:?}");
}

/// **The distinct count of the whole is the distinct count of
/// everything, and not the sum of the counts.**
#[test]
fn the_distinct_count_of_the_whole_is_of_everything() {
    let mut session = session();
    let sheet = a_sheet_of_customers(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by region",
                "range": "A1:B6",
                "row": "A",
                "value": "B",
                "aggregate": "distinctCount",
            }),
        )
        .expect("the pivot is made");
    let summary = summary_of(&mut session, sheet, "by region");
    assert_eq!(
        summary["grand_total"]["total"],
        json!(3.0),
        "Alice, Bob and Charlie are three customers in all: {summary:?}"
    );
}

/// **The way of putting the values together may be changed.**
#[test]
fn the_way_of_putting_the_values_together_may_be_changed() {
    let mut session = session();
    let sheet = a_sheet_of_customers(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({
                "sheet": sheet,
                "name": "by region",
                "range": "A1:B6",
                "row": "A",
                "value": "B",
                "aggregate": "count",
            }),
        )
        .expect("the pivot is made");
    let rows = rows(&mut session, sheet, "by region");
    let east = rows.iter().find(|row| row["key"] == json!("East")).expect("the East is there");
    assert_eq!(east["value"], json!(3.0), "the count says three rows: {east:?}");
    session
        .execute(
            "grid.pivot.set",
            &json!({ "sheet": sheet, "name": "by region", "aggregate": "distinctCount" }),
        )
        .expect("the way is changed");
    let summary = summary_of(&mut session, sheet, "by region");
    assert_eq!(summary["aggregate"], json!("distinctCount"), "the way is said: {summary:?}");
    let rows = summary["rows"].as_array().expect("the rows are a list");
    let east = rows.iter().find(|row| row["key"] == json!("East")).expect("the East is there");
    assert_eq!(east["value"], json!(2.0), "and there are two customers: {east:?}");
}

/// **A way that is not one of the tree's is refused by name.**
#[test]
fn a_way_that_is_not_one_is_refused() {
    let mut session = session();
    let sheet = a_sheet_of_customers(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by region", "range": "A1:B6", "row": "A", "value": "B" }),
        )
        .expect("the pivot is made");
    let outcome = session
        .execute("grid.pivot.set", &json!({ "sheet": sheet, "name": "by region", "aggregate": "median" }));
    assert!(outcome.is_err(), "`median` is not a way of putting numbers together");
    let outcome = session.execute(
        "grid.pivot.set",
        &json!({ "sheet": sheet, "name": "by nobody", "aggregate": "distinctCount" }),
    );
    assert!(outcome.is_err(), "there is no pivot called `by nobody`");
}

/// **A way that puts numbers together needs the column it puts
/// together.**
#[test]
fn a_way_that_puts_numbers_together_needs_the_column() {
    let mut session = session();
    let sheet = a_sheet_of_customers(&mut session);
    session
        .execute(
            "grid.pivot.create",
            &json!({ "sheet": sheet, "name": "by region", "range": "A1:B6", "row": "A", "aggregate": "count" }),
        )
        .expect("the pivot is made");
    let outcome = session.execute(
        "grid.pivot.set",
        &json!({ "sheet": sheet, "name": "by region", "aggregate": "distinctCount" }),
    );
    assert!(outcome.is_err(), "there is no column to put together");
}
