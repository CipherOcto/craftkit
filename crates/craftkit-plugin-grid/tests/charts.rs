//! The **chart** of a sheet: a picture of a range, whose data is
//! derived.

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
fn a_sheet(session: &mut Session) -> u64 {
    let outcome =
        session.execute("grid.workbook.add", &json!({ "name": "the book" })).expect("the workbook is added");
    let workbook = outcome.data["id"].as_u64().expect("the workbook has an id");
    let outcome = session
        .execute("grid.sheet.add", &json!({ "workbook": workbook, "name": "Sheet1" }))
        .expect("the sheet is added");
    outcome.data["id"].as_u64().expect("the sheet has an id")
}

/// A **number** in a cell.
fn a_number(session: &mut Session, sheet: u64, cell: &str, value: f64) {
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet, "cell": cell, "value": value }))
        .expect("the cell is set");
}

/// A **text** in a cell.
fn a_text(session: &mut Session, sheet: u64, cell: &str, text: &str) {
    session
        .execute("grid.cell.set", &json!({ "sheet": sheet, "cell": cell, "value": text }))
        .expect("the cell is set");
}

/// A **chart** of a range.
fn a_chart(session: &mut Session, sheet: u64, range: &str) -> u64 {
    let outcome = session
        .execute("grid.chart.add", &json!({ "sheet": sheet, "range": range }))
        .expect("the chart is added");
    outcome.data["chart"].as_u64().expect("the chart has an id")
}

/// The **chart**, as it is read.
fn chart_of(session: &mut Session, chart: u64) -> craftkit_sdk::serde_json::Value {
    let outcome = session.execute("grid.chart.read", &json!({ "chart": chart })).expect("the chart is read");
    outcome.data.clone()
}

/// **A chart may be added, and it says what it reads.**
#[test]
fn a_chart_may_be_added() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:B4");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["range"], json!("A1:B4"));
    assert_eq!(read["kind"], json!("column"));
}

/// **The first row names the series and the first column holds the
/// categories.**
#[test]
fn the_data_is_the_shape_of_the_range() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "who");
    a_text(&mut session, sheet, "B1", "amount");
    a_text(&mut session, sheet, "A2", "ann");
    a_number(&mut session, sheet, "B2", 3.0);
    a_text(&mut session, sheet, "A3", "bob");
    a_number(&mut session, sheet, "B3", 5.0);
    let chart = a_chart(&mut session, sheet, "A1:B3");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["data"]["categories"], json!(["ann", "bob"]));
    let series = read["data"]["series"].as_array().expect("the series are a list");
    assert_eq!(series.len(), 1);
    assert_eq!(series[0]["name"], json!("amount"));
    assert_eq!(series[0]["values"], json!([3.0, 5.0]));
}

/// **The data is derived: it follows the sheet.**
#[test]
fn the_data_follows_the_sheet() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "who");
    a_text(&mut session, sheet, "B1", "amount");
    a_text(&mut session, sheet, "A2", "ann");
    a_number(&mut session, sheet, "B2", 3.0);
    let chart = a_chart(&mut session, sheet, "A1:B2");
    a_number(&mut session, sheet, "B2", 7.0);
    let read = chart_of(&mut session, chart);
    let series = read["data"]["series"].as_array().expect("the series are a list");
    assert_eq!(series[0]["values"], json!([7.0]), "the chart is not out of date");
}

/// **A value that is not a number is nothing, and not a zero.**
#[test]
fn a_value_that_is_not_a_number_is_nothing() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "who");
    a_text(&mut session, sheet, "B1", "amount");
    a_text(&mut session, sheet, "A2", "ann");
    a_text(&mut session, sheet, "B2", "many");
    let chart = a_chart(&mut session, sheet, "A1:B2");
    let read = chart_of(&mut session, chart);
    let series = read["data"]["series"].as_array().expect("the series are a list");
    assert_eq!(series[0]["values"], json!([null]), "a text is not a zero");
}

/// **A range of one row or one column is refused.**
#[test]
fn a_range_of_one_row_or_one_column_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    for range in ["A1:B1", "A1:A4"] {
        let outcome = session.execute("grid.chart.add", &json!({ "sheet": sheet, "range": range }));
        assert!(outcome.is_err(), "the range {range} is refused");
    }
}

/// **A kind that is not a kind is refused.**
#[test]
fn a_kind_that_is_not_one_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let outcome =
        session.execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:B4", "kind": "spiral" }));
    assert!(outcome.is_err(), "`spiral` is not a kind of chart");
}

/// **The kind, the title and the range may be changed.**
#[test]
fn the_chart_may_be_changed() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "who");
    a_text(&mut session, sheet, "B1", "amount");
    a_text(&mut session, sheet, "A2", "ann");
    a_number(&mut session, sheet, "B2", 3.0);
    let chart = a_chart(&mut session, sheet, "A1:B2");
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "kind": "pie", "title": "the amounts" }))
        .expect("the chart is changed");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["kind"], json!("pie"));
    assert_eq!(read["title"], json!("the amounts"));
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "range": "A1:B3" }))
        .expect("the range is changed");
    assert_eq!(chart_of(&mut session, chart)["range"], json!("A1:B3"));
}

/// **A chart may be taken away.**
#[test]
fn a_chart_may_be_taken_away() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:B4");
    session.execute("grid.chart.remove", &json!({ "chart": chart })).expect("the chart is taken away");
    let outcome = session.execute("grid.chart.read", &json!({ "chart": chart }));
    assert!(outcome.is_err(), "the chart is not there");
}

/// **A node that is not a chart is refused.**
#[test]
fn a_node_that_is_not_a_chart_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let outcome = session.execute("grid.chart.read", &json!({ "chart": sheet }));
    assert!(outcome.is_err(), "a sheet is not a chart");
}

/// **A chart may read its range the other way round**: the first row
/// holds the categories and the rows after it are the series.
#[test]
fn a_chart_may_read_its_range_by_rows() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "who");
    a_text(&mut session, sheet, "B1", "ann");
    a_text(&mut session, sheet, "C1", "bob");
    a_text(&mut session, sheet, "A2", "amount");
    a_number(&mut session, sheet, "B2", 3.0);
    a_number(&mut session, sheet, "C2", 5.0);
    let outcome = session
        .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:C2", "switch_row_column": true }))
        .expect("the chart is added");
    let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
    let read = chart_of(&mut session, chart);
    // The **categories** are the cells of the first row, and the
    // **series** are the rows after it.
    assert_eq!(read["data"]["categories"], json!(["ann", "bob"]));
    let series = read["data"]["series"].as_array().expect("the series are a list");
    assert_eq!(series.len(), 1);
    assert_eq!(series[0]["name"], json!("amount"));
    assert_eq!(series[0]["values"], json!([3.0, 5.0]));
}

/// **The way a chart reads its range may be changed after it is made.**
#[test]
fn the_way_a_chart_reads_its_range_may_be_changed() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "who");
    a_text(&mut session, sheet, "B1", "ann");
    a_text(&mut session, sheet, "A2", "amount");
    a_number(&mut session, sheet, "B2", 3.0);
    let chart = a_chart(&mut session, sheet, "A1:B2");
    // By **columns**: the categories are the first column.
    let read = chart_of(&mut session, chart);
    assert_eq!(read["data"]["categories"], json!(["amount"]));
    // Switched: the categories are the first row.
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "switch_row_column": true }))
        .expect("the chart is set");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["data"]["categories"], json!(["ann"]));
}

/// A chart's **series may have a colour**: the list is the tree's own,
/// and a chart with fewer colours than series takes them again.
#[test]
fn the_series_of_a_chart_may_have_a_colour() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "name");
    a_text(&mut session, sheet, "B1", "one");
    a_text(&mut session, sheet, "C1", "two");
    a_text(&mut session, sheet, "A2", "ann");
    a_number(&mut session, sheet, "B2", 1.0);
    a_number(&mut session, sheet, "C2", 2.0);
    let chart = a_chart(&mut session, sheet, "A1:C2");
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "colours": ["#ff0000", "#00ff00"] }))
        .expect("the colours are set");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["colours"][0].as_str(), Some("#ff0000"), "the first colour is kept");
    assert_eq!(read["seriesColours"][0].as_str(), Some("#ff0000"), "the first series has it");
    assert_eq!(read["seriesColours"][1].as_str(), Some("#00ff00"), "and the second the other");
    // A chart with **one** colour and two series: the colour is taken
    // again.
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "colours": ["#0000ff"] }))
        .expect("the colours are set");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["seriesColours"][0].as_str(), Some("#0000ff"), "the first series has it");
    assert_eq!(read["seriesColours"][1].as_str(), Some("#0000ff"), "and the second the same");
}

/// The colours of a chart are **colours**: a colour that is not one is
/// refused.
#[test]
fn the_colours_of_a_chart_are_colours() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    a_text(&mut session, sheet, "A1", "name");
    a_text(&mut session, sheet, "B1", "one");
    a_text(&mut session, sheet, "A2", "ann");
    a_number(&mut session, sheet, "B2", 1.0);
    let chart = a_chart(&mut session, sheet, "A1:B2");
    let failure = session
        .execute("grid.chart.set", &json!({ "chart": chart, "colours": ["red"] }))
        .expect_err("the colour is refused");
    let message = failure.to_string();
    assert!(message.contains("is not a colour"), "the refusal says why: {message}");
    let failure = session
        .execute("grid.chart.set", &json!({ "chart": chart, "colours": "red" }))
        .expect_err("the colours are refused");
    let message = failure.to_string();
    assert!(message.contains("a list of them"), "the refusal says why: {message}");
}

/// The **stacking** of a chart may be set, and it is read back.
#[test]
fn the_stacking_of_a_chart_may_be_set() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:B4");
    let read = chart_of(&mut session, chart);
    assert_eq!(
        read["stacking"],
        craftkit_sdk::serde_json::Value::Null,
        "a chart is not stacked to begin with"
    );
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "stacking": "stacked" }))
        .expect("the chart is stacked");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["stacking"].as_str(), Some("stacked"), "the chart is stacked");
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "stacking": "percentStacked" }))
        .expect("the chart is stacked to a hundred percent");
    let read = chart_of(&mut session, chart);
    assert_eq!(
        read["stacking"].as_str(),
        Some("percentStacked"),
        "the chart is stacked to a hundred percent"
    );
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "stacking": "" }))
        .expect("the chart is not stacked");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["stacking"], craftkit_sdk::serde_json::Value::Null, "the chart is not stacked");
}

/// A **stacking** that is not one of the tree's is refused.
#[test]
fn a_stacking_that_is_not_one_of_the_trees_is_refused() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:B4");
    let error = session
        .execute("grid.chart.set", &json!({ "chart": chart, "stacking": "sideways" }))
        .expect_err("that is not a stacking");
    assert!(error.to_string().contains("stacked"), "the refusal says what is one: {error}");
}

/// The **markers** of a chart may be turned on and off.
#[test]
fn the_markers_of_a_chart_may_be_turned_on_and_off() {
    let mut session = session();
    let sheet = a_sheet(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:B4");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["markers"].as_bool(), Some(false), "a chart has no markers to begin with");
    session
        .execute("grid.chart.element", &json!({ "chart": chart, "element": "markers" }))
        .expect("the markers are turned on");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["markers"].as_bool(), Some(true), "the markers are on");
    session
        .execute("grid.chart.element", &json!({ "chart": chart, "element": "markers", "on": false }))
        .expect("the markers are turned off");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["markers"].as_bool(), Some(false), "the markers are off");
}

/// The **kinds** of chart the battery names.
const KINDS: [&str; 17] = [
    "column",
    "bar",
    "line",
    "pie",
    "doughnut",
    "area",
    "scatter",
    "bubble",
    "radar",
    "histogram",
    "waterfall",
    "funnel",
    "treemap",
    "sunburst",
    "boxwhisker",
    "stock",
    "combo",
];

/// A **sheet** with a range of numbers in it.
fn a_sheet_of_numbers(session: &mut Session) -> u64 {
    let sheet = a_sheet(session);
    a_text(session, sheet, "A1", "who");
    a_text(session, sheet, "B1", "amount");
    a_text(session, sheet, "C1", "other");
    a_text(session, sheet, "A2", "ann");
    a_number(session, sheet, "B2", 3.0);
    a_number(session, sheet, "C2", 4.0);
    a_text(session, sheet, "A3", "bob");
    a_number(session, sheet, "B3", 5.0);
    a_number(session, sheet, "C3", 6.0);
    a_text(session, sheet, "A4", "cid");
    a_number(session, sheet, "B4", 8.0);
    a_number(session, sheet, "C4", 9.0);
    sheet
}

/// The **count** of the entries of a view: every list in it, at every
/// depth.
fn entries_of(value: &craftkit_sdk::serde_json::Value) -> usize {
    match value {
        craftkit_sdk::serde_json::Value::Array(list) => {
            list.len() + list.iter().map(entries_of).sum::<usize>()
        }
        craftkit_sdk::serde_json::Value::Object(map) => map.values().map(entries_of).sum(),
        _ => 0,
    }
}

/// **Every kind the battery names may be a chart, and every kind has
/// a view, and the view is not empty.**
#[test]
fn every_kind_has_a_view_and_the_view_is_not_empty() {
    for kind in KINDS {
        let mut session = session();
        let sheet = a_sheet_of_numbers(&mut session);
        let outcome = session
            .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:C4", "kind": kind }))
            .unwrap_or_else(|error| panic!("the kind `{kind}` is refused: {error}"));
        let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
        let read = chart_of(&mut session, chart);
        assert_eq!(read["kind"], json!(kind), "the chart is of the kind it was asked for");
        let view = &read["view"];
        assert!(!view.is_null(), "the kind `{kind}` has a view");
        assert!(entries_of(view) > 0, "the view of the kind `{kind}` is not empty: {view}");
    }
}

/// **The view of a kind is derived from the range, every time it is
/// asked for.**
#[test]
fn the_view_follows_the_sheet() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let outcome = session
        .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:B4", "kind": "pie" }))
        .expect("the chart is added");
    let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
    let read = chart_of(&mut session, chart);
    let slices = read["view"]["slices"].as_array().expect("the chart has slices");
    assert_eq!(slices.len(), 3, "one slice for each category");
    assert_eq!(slices[0]["value"], json!(3.0));
    a_number(&mut session, sheet, "B2", 30.0);
    let read = chart_of(&mut session, chart);
    let slices = read["view"]["slices"].as_array().expect("the chart has slices");
    assert_eq!(slices[0]["value"], json!(30.0), "the view follows the sheet");
}

/// **The shares of a pie are the shares of the whole.**
#[test]
fn the_shares_of_a_pie_are_the_shares_of_the_whole() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let outcome = session
        .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:B4", "kind": "pie" }))
        .expect("the chart is added");
    let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
    let read = chart_of(&mut session, chart);
    let slices = read["view"]["slices"].as_array().expect("the chart has slices");
    let total: f64 = slices.iter().map(|slice| slice["share"].as_f64().unwrap_or(0.0)).sum();
    assert!((total - 1.0).abs() < 1e-9, "the shares are the shares of the whole: {total}");
}

/// **The bins of a histogram hold every value.**
#[test]
fn the_bins_of_a_histogram_hold_every_value() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let outcome = session
        .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:B4", "kind": "histogram" }))
        .expect("the chart is added");
    let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
    let read = chart_of(&mut session, chart);
    let bins = read["view"]["bins"].as_array().expect("the chart has bins");
    assert!(!bins.is_empty(), "the histogram has bins");
    let counted: u64 = bins.iter().map(|bin| bin["count"].as_u64().unwrap_or(0)).sum();
    assert_eq!(counted, 3, "every value fell in a bin");
}

/// **The five numbers of a box and a whisker are in order.**
#[test]
fn the_five_numbers_of_a_box_are_in_order() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let outcome = session
        .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:B4", "kind": "boxwhisker" }))
        .expect("the chart is added");
    let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
    let read = chart_of(&mut session, chart);
    let boxes = read["view"]["boxes"].as_array().expect("the chart has boxes");
    assert_eq!(boxes.len(), 1, "one box for the one series");
    let number = |name: &str| boxes[0][name].as_f64().expect("the box has the number");
    assert_eq!(number("min"), 3.0);
    assert_eq!(number("max"), 8.0);
    assert!(number("q1") <= number("median"), "the first quartile is below the median");
    assert!(number("median") <= number("q3"), "the median is below the third quartile");
}

/// **The kind of a chart may be changed, and the view follows the
/// kind.**
#[test]
fn the_kind_may_be_changed_and_the_view_follows() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:C4");
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "kind": "scatter" }))
        .expect("the kind is changed");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["kind"], json!("scatter"));
    let points = read["view"]["points"].as_array().expect("the chart has points");
    assert_eq!(points.len(), 6, "a point for each value of each series");
    assert_eq!(points[0]["series"], json!("amount"));
}

/// **A round chart puts its legend at the right, and has no
/// gridlines.**
#[test]
fn a_round_chart_puts_its_legend_at_the_right() {
    for kind in ["pie", "doughnut"] {
        let mut session = session();
        let sheet = a_sheet_of_numbers(&mut session);
        let outcome = session
            .execute("grid.chart.add", &json!({ "sheet": sheet, "range": "A1:B4", "kind": kind }))
            .expect("the chart is added");
        let chart = outcome.data["chart"].as_u64().expect("the chart has an id");
        let read = chart_of(&mut session, chart);
        assert_eq!(read["legend"], json!("right"), "the legend of a {kind} is at the right");
        assert_eq!(read["gridlines"], json!(false), "a {kind} has no gridlines");
    }
}

/// **A quick layout is one command that says the legend, the data
/// labels, the gridlines and the titles of the axes at once.**
#[test]
fn a_quick_layout_says_four_things_at_once() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:C4");
    session
        .execute("grid.chart.design", &json!({ "chart": chart, "layout": "4" }))
        .expect("the layout is set");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["legend"], json!("bottom"), "the legend is at the bottom: {read:?}");
    assert_eq!(read["dataLabels"], json!(true), "the data labels are shown: {read:?}");
    assert_eq!(read["gridlines"], json!(false), "the gridlines are not: {read:?}");
    assert_eq!(read["xTitle"], json!(null), "and the axes have no titles: {read:?}");
    session
        .execute("grid.chart.design", &json!({ "chart": chart, "layout": "6" }))
        .expect("the layout is set");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["legend"], json!("right"), "the legend is at the right: {read:?}");
    assert_eq!(read["gridlines"], json!(true), "the gridlines are shown: {read:?}");
    assert_eq!(read["xTitle"], json!("Axis Title"), "and the axes have titles: {read:?}");
}

/// **A layout that is not one of the tree's six is refused by name.**
#[test]
fn a_layout_that_is_not_one_is_refused() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:C4");
    for layout in ["0", "7", "sideways"] {
        let outcome = session.execute("grid.chart.design", &json!({ "chart": chart, "layout": layout }));
        assert!(outcome.is_err(), "`{layout}` is not a layout of a chart");
    }
}

/// **The colour behind the series and the colour of their edges are
/// facts of the chart.**
#[test]
fn the_colours_of_the_design_are_kept() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:C4");
    session
        .execute("grid.chart.design", &json!({ "chart": chart, "fill": "#112233", "outline": "#445566" }))
        .expect("the design is set");
    let read = chart_of(&mut session, chart);
    assert_eq!(read["fill"], json!("#112233"), "the colour behind: {read:?}");
    assert_eq!(read["outline"], json!("#445566"), "and the colour of the edges: {read:?}");
    let outcome = session.execute("grid.chart.design", &json!({ "chart": chart, "fill": "blue" }));
    assert!(outcome.is_err(), "`blue` is not a colour");
    let outcome = session.execute("grid.chart.design", &json!({ "chart": chart, "outline": "none" }));
    assert!(outcome.is_err(), "`none` is not a colour of a chart");
}

/// **Changing the kind of a chart keeps its data, and re-picking the
/// range changes it.**
#[test]
fn changing_the_kind_keeps_the_data_and_the_range_changes_it() {
    let mut session = session();
    let sheet = a_sheet_of_numbers(&mut session);
    let chart = a_chart(&mut session, sheet, "A1:B4");
    let before = chart_of(&mut session, chart);
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "kind": "bar" }))
        .expect("the kind is changed");
    let after = chart_of(&mut session, chart);
    assert_eq!(after["kind"], json!("bar"), "the kind is changed: {after:?}");
    assert_eq!(after["data"], before["data"], "and the data is the data: {after:?}");
    session
        .execute("grid.chart.set", &json!({ "chart": chart, "range": "A1:C4" }))
        .expect("the range is changed");
    let after = chart_of(&mut session, chart);
    assert_eq!(after["range"], json!("A1:C4"), "the range is changed: {after:?}");
    let series = after["data"]["series"].as_array().expect("the series are a list");
    assert_eq!(series.len(), 2, "and the data is the data of the new range: {after:?}");
}
