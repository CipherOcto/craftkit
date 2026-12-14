//! The **chart** of a sheet.
//!
//! A chart is a **picture of a range**: it reads the range of a sheet
//! and shows it as bars, as a line or as a pie. The range is the
//! fact — the chart does not hold numbers of its own — and everything
//! the chart **shows** is **derived**: the categories, the series and
//! the values are worked out from the cells every time they are asked
//! for, so a chart cannot be out of date with the sheet it reads.
//!
//! The shape of the data is the tree's shape:
//!
//! - the **first row** of the range names the **series** — the
//!   columns, one after the first;
//! - the **first column** of the range holds the **categories** —
//!   what each row is about;
//! - the rest are the **values**.
//!
//! The **elements** of a chart are the tree's own: the **title**, the
//! **legend**, the **data labels**, the **gridlines**, the **titles of
//! the axes**, the **smooth** line and the **colours** of the series. They are in the payload of the
//! chart, and the tree's own rules say what they are when a chart is
//! made:
//!
//! - the **legend** is at the **bottom**, and at the **right** for a
//!   **pie**;
//! - the **data labels** are **off**;
//! - the **gridlines** are **on**, and **off** for a **pie**;
//! - the **titles of the axes** are **none**;
//! - the line is **not smooth**;
//! - the **colours** of the series are **none**: a chart with no
//!   colours is a chart whose colours are the front end's business.
//!
//! The rules:
//!
//! - a range of **one row** or **one column** is refused: a chart
//!   needs a name and something to show;
//! - a **kind** that is not one of the seventeen — `column`, `bar`,
//!   `line`, `pie`, `doughnut`, `area`, `scatter`, `bubble`, `radar`,
//!   `histogram`, `waterfall`, `funnel`, `treemap`, `sunburst`,
//!   `boxwhisker`, `stock` and `combo` — is refused;
//! - a cell of a **value** that holds text is **not a number**, and a
//!   value that is not a number is **nothing**: it is not a zero, and
//!   nothing is written as nothing.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Outcome, Session, Text};

use crate::formula::{Area, CellRef, Value};

/// The **kinds** of chart there are.
///
/// A kind is a **value the battery names**: it says what the chart
/// shows, and the numbers it shows are **derived** from the range
/// every time they are asked for. The battery does not draw a chart —
/// it names the kind and derives the numbers of that kind.
pub const KINDS: [&str; 17] = [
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

/// Whether a kind is **round**: a pie and a doughnut are round, and a
/// round chart puts its legend at the right and has no gridlines.
pub fn is_round(kind: &str) -> bool {
    kind == "pie" || kind == "doughnut"
}

/// The **stackings** of a chart there are.
///
/// A chart that is not stacked has none: the tree's own way of saying
/// that is nothing at all.
pub const STACKINGS: [&str; 2] = ["stacked", "percentStacked"];

/// The **positions** of the legend of a chart: the tree's own.
pub const LEGENDS: [&str; 5] = ["none", "bottom", "top", "left", "right"];

/// The **quick layouts** of a chart: the six arrangements the tree
/// holds.
///
/// A layout says where the legend is, whether the data labels are
/// shown, whether the gridlines are shown and whether the axes have
/// titles. It is one command and it says all four at once.
pub const LAYOUTS: u32 = 6;

/// The **layout** of a number: where the legend is, whether the data
/// labels are shown, whether the gridlines are shown, and whether the
/// axes have titles.
pub fn layout_of(number: u32) -> Option<(&'static str, bool, bool, bool)> {
    Some(match number {
        1 => ("right", false, true, false),
        2 => ("top", true, false, false),
        3 => ("bottom", false, true, false),
        4 => ("bottom", true, false, false),
        5 => ("none", false, true, true),
        6 => ("right", false, true, true),
        _ => return None,
    })
}

/// The **elements** of a chart that may be turned on and off: the
/// tree's own.
pub const ELEMENTS: [&str; 7] =
    ["title", "legend", "datalabels", "gridlines", "axistitles", "smooth", "markers"];

/// The position of the legend, from its name.
pub fn legend_of(text: &str) -> Option<&'static str> {
    let wanted = text.trim().to_ascii_lowercase();
    LEGENDS.iter().find(|legend| **legend == wanted).copied()
}

/// The element of a chart, from its name.
///
/// The tree's own names are camel-cased — `dataLabels`, `axisTitles` —
/// and the names of this tree are not: the case is not what a name
/// is.
pub fn element_of(text: &str) -> Option<&'static str> {
    let wanted = text.trim().to_ascii_lowercase();
    ELEMENTS.iter().find(|element| **element == wanted).copied()
}

/// The legend of a chart, if it has one: the tree's own default is the
/// bottom, and the right for a pie.
pub fn legend_of_chart(chart: &Node, kind: &str) -> String {
    match chart.data.get("legend").and_then(|legend| legend.as_str()) {
        Some(legend) => legend.to_string(),
        None => {
            if is_round(kind) {
                "right".to_string()
            } else {
                "bottom".to_string()
            }
        }
    }
}

/// The **stacking** of a chart, as it is written.
pub fn stacking_of(chart: &Node) -> Option<String> {
    chart.data.get("stacking").and_then(|stacking| stacking.as_str()).map(|stacking| stacking.to_string())
}

/// The kind of chart, from its name.
pub fn kind_of(text: &str) -> Option<&'static str> {
    let wanted = text.trim().to_ascii_lowercase();
    KINDS.iter().find(|kind| **kind == wanted).copied()
}

/// The **area** a chart reads.
pub fn area_of(chart: &Node) -> Option<Area> {
    let text = chart.data.get("range").and_then(|range| range.as_str())?;
    crate::merges::parse_area(text).map(|(_, area)| area)
}

/// The **kind** of a chart.
pub fn kind_of_chart(chart: &Node) -> String {
    chart.data.get("kind").and_then(|kind| kind.as_str()).unwrap_or("column").to_string()
}

/// The **count** of the series of a chart, from the data the tree read.
fn series_count(data: &Json) -> usize {
    data.get("series").and_then(|series| series.as_array()).map(|series| series.len()).unwrap_or(0)
}

/// The **colours** of a chart: the list the tree keeps, in order.
///
/// The colours are the tree's own: `#rrggbb`.
pub fn colours_of(chart: &Node) -> Vec<String> {
    let Some(list) = chart.data.get("colours").and_then(|colours| colours.as_array()) else {
        return Vec::new();
    };
    list.iter().filter_map(|colour| colour.as_str().map(|colour| colour.to_string())).collect()
}

/// The **colour** of each **series** of a chart: the list of the
/// chart's colours, taken in turn.
///
/// A chart with fewer colours than series takes the colours again, from
/// the first: the colours are a list and the series are more of them.
pub fn series_colours(chart: &Node, series: usize) -> Vec<Json> {
    let colours = colours_of(chart);
    (0..series)
        .map(|index| match colours.is_empty() {
            true => Json::Null,
            false => json!(colours[index % colours.len()]),
        })
        .collect()
}

/// A **trendline** of a chart: a fit of the line of a series.
#[derive(Debug, Clone, PartialEq)]
pub struct Trendline {
    /// The **series** the fit is of: the place of the series in the
    /// chart's series, counted from zero.
    pub series: u32,
    /// The **kind** of the fit: `linear`, `exponential`,
    /// `logarithmic`, `power`, `polynomial` or `movingAverage`.
    pub kind: String,
    /// The **order** of the polynomial, when the fit is a polynomial.
    pub order: Option<u32>,
    /// The **period** of the moving average, when the fit is one.
    pub period: Option<u32>,
    /// The **name** the fit is shown under, when it has one of its own.
    pub name: Option<String>,
    /// How far the fit is carried **forward**.
    pub forward: f64,
    /// How far the fit is carried **backward**.
    pub backward: f64,
    /// The **intercept**, when the file says it.
    pub intercept: Option<f64>,
    /// Whether the **equation** of the fit is shown.
    pub equation: bool,
    /// Whether the **r squared** of the fit is shown.
    pub r_squared: bool,
}

/// The **trendlines** of a chart: the fits of the lines of its series.
pub fn trendlines_of(chart: &Node) -> Vec<Trendline> {
    let Some(list) = chart.data.get("trendlines").and_then(|trendlines| trendlines.as_array()) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|trendline| {
            Some(Trendline {
                series: trendline.get("series")?.as_u64()? as u32,
                kind: trendline.get("kind")?.as_str()?.to_string(),
                order: trendline.get("order").and_then(|order| order.as_u64()).map(|order| order as u32),
                period: trendline
                    .get("period")
                    .and_then(|period| period.as_u64())
                    .map(|period| period as u32),
                name: trendline.get("name").and_then(|name| name.as_str()).map(|name| name.to_string()),
                forward: trendline.get("forward").and_then(|forward| forward.as_f64()).unwrap_or(0.0),
                backward: trendline.get("backward").and_then(|backward| backward.as_f64()).unwrap_or(0.0),
                intercept: trendline.get("intercept").and_then(|intercept| intercept.as_f64()),
                equation: trendline.get("equation").and_then(|equation| equation.as_bool()).unwrap_or(false),
                r_squared: trendline.get("r_squared").and_then(|value| value.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}

/// The **trendlines** of a chart, as they are given back.
pub fn trendlines_json(trendlines: &[Trendline]) -> Vec<Json> {
    trendlines
        .iter()
        .map(|trendline| {
            json!({
                "series": trendline.series,
                "kind": trendline.kind,
                "order": trendline.order,
                "period": trendline.period,
                "name": trendline.name,
                "forward": trendline.forward,
                "backward": trendline.backward,
                "intercept": trendline.intercept,
                "equation": trendline.equation,
                "r_squared": trendline.r_squared,
            })
        })
        .collect()
}

/// The **title** of a chart, if it has one.
pub fn title_of(chart: &Node) -> Json {
    chart.data.get("title").cloned().unwrap_or(Json::Null)
}

/// A **series** of a chart: its name and its values.
#[derive(Debug, Clone)]
pub struct Series {
    /// The name of the series: the cell of the header row.
    pub name: String,
    /// The values of the series, one for each category.
    pub values: Vec<Option<f64>>,
}

/// Whether a chart reads its range **by rows**: the first row holds
/// the categories and the rows after it are the series.
pub fn reads_by_rows(chart: &Node) -> bool {
    chart.data.get("rows").and_then(|rows| rows.as_bool()).unwrap_or(false)
}

/// The **data** of a chart: its categories and its series.
///
/// The categories are the cells of the first column, and the series are
/// the columns after it — or, when the chart reads **by rows**, the
/// categories are the cells of the first row and the series are the
/// rows after it.
/// The **data** of a chart, read by rows or by columns.
pub fn data_of_rows(sheet: &Node, area: &Area, rows: bool) -> (Vec<String>, Vec<Series>) {
    let cells = crate::cells_of(sheet);
    let text_of = |cell: CellRef| -> String {
        match cells.get(cell).and_then(|cell| cell.value.clone()) {
            Some(Value::Text(text)) => text,
            Some(Value::Number(number)) => {
                if number.fract() == 0.0 && number.abs() < 1e15 {
                    format!("{}", number as i64)
                } else {
                    format!("{number}")
                }
            }
            Some(Value::Bool(value)) => value.to_string(),
            Some(Value::Error(message)) => message,
            None | Some(Value::Empty) => String::new(),
        }
    };
    let number_of = |cell: CellRef| -> Option<f64> {
        match cells.get(cell).and_then(|cell| cell.value.clone()) {
            Some(Value::Number(number)) => Some(number),
            _ => None,
        }
    };
    if rows {
        // The **categories** are the cells of the first row, and the
        // **series** are the rows after it.
        let categories: Vec<String> = (area.start.col + 1..=area.end.col)
            .map(|col| text_of(CellRef { col, row: area.start.row }))
            .collect();
        let mut series: Vec<Series> = Vec::new();
        for row in area.start.row + 1..=area.end.row {
            let name = text_of(CellRef { col: area.start.col, row });
            let values: Vec<Option<f64>> =
                (area.start.col + 1..=area.end.col).map(|col| number_of(CellRef { col, row })).collect();
            series.push(Series { name, values });
        }
        return (categories, series);
    }
    let categories: Vec<String> = (area.start.row + 1..=area.end.row)
        .map(|row| text_of(CellRef { col: area.start.col, row }))
        .collect();
    let mut series: Vec<Series> = Vec::new();
    for column in area.start.col + 1..=area.end.col {
        let name = text_of(CellRef { col: column, row: area.start.row });
        let values: Vec<Option<f64>> =
            (area.start.row + 1..=area.end.row).map(|row| number_of(CellRef { col: column, row })).collect();
        series.push(Series { name, values });
    }
    (categories, series)
}

/// The **data** of a chart, as it is reported.
pub fn data_to_json(categories: &[String], series: &[Series]) -> Json {
    let series: Vec<Json> = series
        .iter()
        .map(|series| {
            json!({
                "name": series.name,
                "values": series.values.iter().map(|value| match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                }).collect::<Vec<Json>>(),
            })
        })
        .collect();
    json!({ "categories": categories, "series": series })
}

/// The **view** of a chart: the numbers that the chart's kind means.
///
/// The view is **derived**: it is worked out from the data of the
/// range every time it is asked for, and it is never stored. Every
/// kind has a view of its own, and the view of a kind over a range of
/// numbers is never empty.
pub fn view_of(kind: &str, categories: &[String], series: &[Series]) -> Json {
    match kind {
        "pie" | "doughnut" => view_of_slices(categories, series),
        "scatter" | "bubble" => view_of_points(kind, categories, series),
        "radar" => view_of_radar(categories, series),
        "histogram" => view_of_histogram(series),
        "waterfall" => view_of_waterfall(categories, series),
        "funnel" => view_of_funnel(categories, series),
        "treemap" => view_of_treemap(categories, series),
        "sunburst" => view_of_sunburst(categories, series),
        "boxwhisker" => view_of_boxwhisker(series),
        "stock" => view_of_stock(categories, series),
        "combo" => view_of_combo(categories, series),
        _ => view_of_series(categories, series),
    }
}

/// The **values** of a series that are numbers.
fn numbers_of(series: &Series) -> Vec<f64> {
    series.values.iter().filter_map(|value| *value).collect()
}

/// The **value** of a series at an index: nothing when there is none.
fn value_at(series: &Series, index: usize) -> Option<f64> {
    series.values.get(index).copied().flatten()
}

/// The **share** of a value of a total: a total of nothing gives
/// nothing.
fn share_of(value: f64, total: f64) -> f64 {
    if total == 0.0 { 0.0 } else { value / total }
}

/// The **view** of the kinds that show a category and a value for
/// each of them: the columns, the bars, the lines and the areas.
fn view_of_series(categories: &[String], series: &[Series]) -> Json {
    data_to_json(categories, series)
}

/// The **view** of a **pie** and of a **doughnut**: the slices of the
/// round chart, each with its share of the whole.
fn view_of_slices(categories: &[String], series: &[Series]) -> Json {
    let first = series.first();
    let total: f64 = first.map(|one| numbers_of(one).into_iter().sum()).unwrap_or(0.0);
    let slices: Vec<Json> = categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let value = first.and_then(|one| value_at(one, index));
            json!({
                "category": category,
                "value": match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
                "share": match value {
                    Some(value) => json!(share_of(value, total)),
                    None => Json::Null,
                },
            })
        })
        .collect();
    json!({ "slices": slices })
}

/// The **view** of a **scatter** and of a **bubble**: the points.
///
/// The size of a bubble is the value of the **next** series at the
/// same place, and the value itself where the chart has no next
/// series.
fn view_of_points(kind: &str, categories: &[String], series: &[Series]) -> Json {
    let mut points: Vec<Json> = Vec::new();
    for (index, one) in series.iter().enumerate() {
        for (place, category) in categories.iter().enumerate() {
            let value = value_at(one, place);
            let mut point = json!({
                "category": category,
                "series": one.name,
                "value": match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
            });
            if kind == "bubble" {
                let size = match series.get(index + 1) {
                    Some(next) => value_at(next, place),
                    None => value,
                };
                point["size"] = match size {
                    Some(size) => json!(size),
                    None => Json::Null,
                };
            }
            points.push(point);
        }
    }
    json!({ "points": points })
}

/// The **view** of a **radar**: the axes of the round chart, and the
/// values of each series on them.
fn view_of_radar(categories: &[String], series: &[Series]) -> Json {
    let mut radar = view_of_series(categories, series);
    radar["axes"] = json!(categories);
    radar
}

/// The **view** of a **histogram**: the bins, and how many values
/// fell in each of them.
///
/// The **number of bins** is derived: the root of the count of the
/// values, and one bin where every value is the same.
fn view_of_histogram(series: &[Series]) -> Json {
    let mut values: Vec<f64> = series.iter().flat_map(numbers_of).collect();
    values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    if values.is_empty() {
        return json!({ "bins": Vec::<Json>::new() });
    }
    let low = values[0];
    let high = values[values.len() - 1];
    let span = high - low;
    let count = if span > 0.0 { (values.len() as f64).sqrt().ceil().max(1.0) as usize } else { 1 };
    let width = span / count as f64;
    let mut bins: Vec<Json> = Vec::new();
    for index in 0..count {
        let from = low + width * index as f64;
        let to = if index + 1 == count { high } else { low + width * (index + 1) as f64 };
        let last = index + 1 == count;
        let in_bin = values.iter().filter(|value| match last {
            true => **value >= from && **value <= to,
            false => **value >= from && **value < to,
        });
        bins.push(json!({ "from": from, "to": to, "count": in_bin.count() }));
    }
    json!({ "bins": bins })
}

/// The **view** of a **waterfall**: the steps, and the total that
/// each of them leaves behind.
fn view_of_waterfall(categories: &[String], series: &[Series]) -> Json {
    let first = series.first();
    let mut total = 0.0;
    let steps: Vec<Json> = categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let value = first.and_then(|one| value_at(one, index));
            if let Some(value) = value {
                total += value;
            }
            json!({
                "category": category,
                "value": match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
                "total": total,
            })
        })
        .collect();
    json!({ "steps": steps })
}

/// The **view** of a **funnel**: the stages, and the share of the
/// first stage each of them holds.
fn view_of_funnel(categories: &[String], series: &[Series]) -> Json {
    let first = series.first();
    let top = first.and_then(|one| value_at(one, 0)).unwrap_or(0.0);
    let stages: Vec<Json> = categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let value = first.and_then(|one| value_at(one, index));
            json!({
                "category": category,
                "value": match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
                "share": match value {
                    Some(value) => json!(share_of(value, top)),
                    None => Json::Null,
                },
            })
        })
        .collect();
    json!({ "stages": stages })
}

/// The **view** of a **treemap**: the items, and the share of the
/// whole each of them holds.
fn view_of_treemap(categories: &[String], series: &[Series]) -> Json {
    let first = series.first();
    let total: f64 = first.map(|one| numbers_of(one).into_iter().sum()).unwrap_or(0.0);
    let items: Vec<Json> = categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let value = first.and_then(|one| value_at(one, index));
            json!({
                "category": category,
                "value": match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
                "share": match value {
                    Some(value) => json!(share_of(value, total)),
                    None => Json::Null,
                },
            })
        })
        .collect();
    json!({ "items": items })
}

/// The **view** of a **sunburst**: the root, and the children under
/// it.
///
/// The tree holds no hierarchy of its own: the children of the root
/// are the categories of the range, one ring deep.
fn view_of_sunburst(categories: &[String], series: &[Series]) -> Json {
    let first = series.first();
    let children: Vec<Json> = categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let value = first.and_then(|one| value_at(one, index));
            json!({
                "name": category,
                "value": match value {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
            })
        })
        .collect();
    let total: f64 = first.map(|one| numbers_of(one).into_iter().sum()).unwrap_or(0.0);
    json!({
        "root": {
            "name": first.map(|one| one.name.clone()).unwrap_or_default(),
            "value": total,
            "children": children,
        }
    })
}

/// The **view** of a **box and a whisker**: the five numbers of each
/// series.
fn view_of_boxwhisker(series: &[Series]) -> Json {
    let boxes: Vec<Json> = series
        .iter()
        .map(|one| {
            let mut numbers = numbers_of(one);
            numbers.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
            let quartile = |part: f64| match quantile(&numbers, part) {
                Some(value) => json!(value),
                None => Json::Null,
            };
            json!({
                "series": one.name,
                "min": match numbers.first() {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
                "q1": quartile(0.25),
                "median": quartile(0.5),
                "q3": quartile(0.75),
                "max": match numbers.last() {
                    Some(value) => json!(value),
                    None => Json::Null,
                },
            })
        })
        .collect();
    json!({ "boxes": boxes })
}

/// The **part** of a sorted list of numbers: the number between the
/// two that surround it.
fn quantile(numbers: &[f64], part: f64) -> Option<f64> {
    if numbers.is_empty() {
        return None;
    }
    let place = part * (numbers.len() as f64 - 1.0);
    let low = place.floor() as usize;
    let high = place.ceil() as usize;
    if low == high {
        return Some(numbers[low]);
    }
    let weight = place - low as f64;
    Some(numbers[low] * (1.0 - weight) + numbers[high] * weight)
}

/// The **view** of a **stock**: the candles.
///
/// A candle is four series — the **open**, the **high**, the **low**
/// and the **close** — and a series the chart does not have is
/// nothing, and not a zero.
fn view_of_stock(categories: &[String], series: &[Series]) -> Json {
    let candles: Vec<Json> = categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let at = |which: usize| series.get(which).and_then(|one| value_at(one, index));
            let of = |value: Option<f64>| match value {
                Some(value) => json!(value),
                None => Json::Null,
            };
            json!({
                "category": category,
                "open": of(at(0)),
                "high": of(at(1)),
                "low": of(at(2)),
                "close": of(at(3)),
            })
        })
        .collect();
    json!({ "candles": candles })
}

/// The **view** of a **combo**: the categories and the series, and
/// the **form** each series is drawn in.
///
/// The first series of a combo is a column and the rest are lines.
fn view_of_combo(categories: &[String], series: &[Series]) -> Json {
    let mut combo = view_of_series(categories, series);
    let forms: Vec<Json> = series
        .iter()
        .enumerate()
        .map(|(index, one)| {
            let form = if index == 0 { "column" } else { "line" };
            json!({ "name": one.name, "form": form })
        })
        .collect();
    combo["forms"] = json!(forms);
    combo
}

/// The **sheet** a chart is in.
pub(crate) fn sheet_of(session: &Session, id: &str, chart: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(chart) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no chart `{chart}`"),
        });
    };
    if node.kind != "grid.chart" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{chart}` is a `{}` and not a chart", node.kind),
        });
    }
    let Some(sheet) = session
        .document()
        .walk()
        .find(|node| node.kind == "grid.sheet" && node.children.iter().any(|child| child.id == chart))
    else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the chart `{chart}` is in no sheet"),
        });
    };
    Ok(sheet.clone())
}

commands! {
    /// **Add** a chart to a sheet.
    ///
    /// The chart reads a range: the first row names the series, the first
    /// column holds the categories and the rest are the values.
    grid.chart.add {
        area: "grid",
        layer: "grid",
        icon: "chart",
        mutates,
        undoable,
        params: {
            /// The sheet the chart is in.
            sheet: NodeRef,
            /// The range the chart reads: `A1:C10`.
            range: Text,
            /// The kind of chart: `column`, `bar`, `line`, `pie`,
            /// `doughnut`, `area`, `scatter`, `bubble`, `radar`,
            /// `histogram`, `waterfall`, `funnel`, `treemap`,
            /// `sunburst`, `boxwhisker`, `stock` or `combo`.
            kind: Option<Text>,
            /// The title of the chart.
            title: Option<Text>,
            /// Where the legend is: `none`, `bottom`, `top`, `left` or `right`.
            legend: Option<Text>,
            /// Whether the data labels are shown.
            data_labels: Option<Bool>,
            /// Whether the gridlines are shown.
            gridlines: Option<Bool>,
            /// The title of the axis of the categories.
            x_title: Option<Text>,
            /// The title of the axis of the values.
            y_title: Option<Text>,
            /// Whether the chart reads its range **by rows**: the first
            /// row holds the categories and the rows after it are the
            /// series.
            switch_row_column: Option<Bool>,
        },
        run: {
            let id = "grid.chart.add".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let area = crate::fill::area_at(self.range.0.trim(), &id)?;
            if area.start.row == area.end.row || area.start.col == area.end.col {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the range {} is one row or one column, and a chart needs a name and something to show",
                        self.range.0.trim()
                    ),
                });
            }
            let kind = match &self.kind {
                Some(kind) => match kind_of(&kind.0) {
                    Some(kind) => kind.to_string(),
                    None => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{}` is not a kind of chart: it is one of {}",
                                kind.0.trim(),
                                KINDS.join(", ")
                            ),
                        });
                    }
                },
                None => "column".to_string(),
            };
            let title =
                self.title.as_ref().map(|title| title.0.trim().to_string()).filter(|title| !title.is_empty());
            // The **legend**: the tree's own default is the bottom, and
            // the right for a pie.
            let legend = match &self.legend {
                Some(legend) => match legend_of(&legend.0) {
                    Some(legend) => legend.to_string(),
                    None => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{}` is not a place for the legend: it is one of {}",
                                legend.0.trim(),
                                LEGENDS.join(", ")
                            ),
                        });
                    }
                },
                None => {
                    if is_round(&kind) {
                        "right".to_string()
                    } else {
                        "bottom".to_string()
                    }
                }
            };
            let name = title.clone().unwrap_or_else(|| "the chart".to_string());
            let chart = session.document_mut()?.add_node_with_under(
                Some(sheet),
                name,
                "grid.chart",
                None,
                json!({
                    "range": area.to_text(),
                    "kind": kind.clone(),
                    "stacking": Json::Null,
                    "title": title,
                    "legend": legend,
                    "dataLabels": self.data_labels.map(|on| on.0).unwrap_or(false),
                    "gridlines": self.gridlines.map(|on| on.0).unwrap_or(!is_round(&kind)),
                    "xTitle": self.x_title.as_ref().map(|title| title.0.trim().to_string()),
                    "yTitle": self.y_title.as_ref().map(|title| title.0.trim().to_string()),
                    "smooth": false,
                    "markers": false,
                    "rows": self.switch_row_column.map(|flag| flag.0).unwrap_or(false),
                    "fill": Json::Null,
                    "outline": Json::Null,
                }),
            );
            Ok(Outcome::changed(format!("the chart reads {}", area.to_text()))
                .with_data(json!({ "chart": chart, "range": area.to_text(), "kind": kind })))

        }
    }

    /// **Read** a chart: what it reads and what it shows.
    ///
    /// The data is **derived**: it is worked out from the cells of the
    /// sheet, every time it is asked for.
    grid.chart.read {
        area: "grid",
        layer: "grid",
        icon: "chart",
        params: {
            /// The chart.
            chart: NodeRef,
        },
        run: {
            let id = "grid.chart.read".to_string();
            let chart = self.chart.0;
            let Some(node) = session.document().node(chart).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no chart `{chart}`"),
                });
            };
            if node.kind != "grid.chart" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{chart}` is a `{}` and not a chart", node.kind),
                });
            }
            let sheet = sheet_of(session, &id, chart)?;
            let area = area_of(&node);
            let (categories, series) = match area {
                Some(area) => data_of_rows(&sheet, &area, reads_by_rows(&node)),
                None => (Vec::new(), Vec::new()),
            };
            let data = data_to_json(&categories, &series);
            let kind = kind_of_chart(&node);
            // The **view**: the numbers the kind means, worked out from
            // the range every time they are asked for.
            let view = view_of(&kind, &categories, &series);
            Ok(Outcome::new(format!("the chart `{chart}` reads a range")).with_data(json!({
                "chart": chart,
                "range": match area {
                    Some(area) => json!(area.to_text()),
                    None => Json::Null,
                },
                "kind": kind.clone(),
                "stacking": match stacking_of(&node) {
                    Some(stacking) => json!(stacking),
                    None => Json::Null,
                },
                "title": title_of(&node),
                "legend": legend_of_chart(&node, &kind),
                "dataLabels": element_on(&node, "dataLabels"),
                "gridlines": element_on(&node, "gridlines"),
                "xTitle": node.data.get("xTitle").cloned().unwrap_or(Json::Null),
                "yTitle": node.data.get("yTitle").cloned().unwrap_or(Json::Null),
                "smooth": element_on(&node, "smooth"),
                "markers": element_on(&node, "markers"),
                "colours": colours_of(&node),
                "seriesColours": series_colours(&node, series_count(&data)),
                "fill": node.data.get("fill").cloned().unwrap_or(Json::Null),
                "outline": node.data.get("outline").cloned().unwrap_or(Json::Null),
                "trendlines": trendlines_json(&trendlines_of(&node)),
                "data": data,
                "view": view,
            })))

        }
    }

    /// **Change** a chart: its range, its kind or its title.
    ///
    /// What is not said stays as it was.
    grid.chart.set {
        area: "grid",
        layer: "grid",
        icon: "chart",
        mutates,
        undoable,
        params: {
            /// The chart.
            chart: NodeRef,
            /// The range the chart reads.
            range: Option<Text>,
            /// The kind of chart: one of the kinds the battery names —
            /// `column`, `bar`, `line`, `pie`, `doughnut`, `area`,
            /// `scatter`, `bubble`, `radar`, `histogram`, `waterfall`,
            /// `funnel`, `treemap`, `sunburst`, `boxwhisker`, `stock` or
            /// `combo`.
            kind: Option<Text>,
            /// The **stacking** of the chart: `stacked` or
            /// `percentStacked`. Without it, the chart is not stacked.
            stacking: Option<Text>,
            /// The title of the chart.
            title: Option<Text>,
            /// Where the legend is: `none`, `bottom`, `top`, `left` or `right`.
            legend: Option<Text>,
            /// Whether the data labels are shown.
            data_labels: Option<Bool>,
            /// Whether the gridlines are shown.
            gridlines: Option<Bool>,
            /// The title of the axis of the categories.
            x_title: Option<Text>,
            /// The title of the axis of the values.
            y_title: Option<Text>,
            /// Whether the chart reads its range **by rows**: the first
            /// row holds the categories and the rows after it are the
            /// series.
            switch_row_column: Option<Bool>,
            /// The **colours** of the series, as `#rrggbb`. A chart with
            /// fewer colours than series takes the colours again, from
            /// the first.
            colours: Option<Json>,
        },
        run: {
            let id = "grid.chart.set".to_string();
            let chart = self.chart.0;
            let Some(node) = session.document().node(chart).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no chart `{chart}`"),
                });
            };
            if node.kind != "grid.chart" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{chart}` is a `{}` and not a chart", node.kind),
                });
            }
            let mut range = area_of(&node).map(|area| area.to_text());
            let mut kind = kind_of_chart(&node);
            let mut title = title_of(&node);
            if let Some(text) = &self.range {
                let area = crate::fill::area_at(text.0.trim(), &id)?;
                if area.start.row == area.end.row || area.start.col == area.end.col {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the range {} is one row or one column, and a chart needs a name and something to show",
                            text.0.trim()
                        ),
                    });
                }
                range = Some(area.to_text());
            }
            if let Some(text) = &self.kind {
                let Some(new_kind) = kind_of(&text.0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{}` is not a kind of chart: it is one of {}",
                            text.0.trim(),
                            KINDS.join(", ")
                        ),
                    });
                };
                kind = new_kind.to_string();
            }
            if let Some(text) = &self.title {
                let text = text.0.trim().to_string();
                title = if text.is_empty() { Json::Null } else { json!(text) };
            }
            // The **stacking**: nothing at all means that the chart is
            // not stacked.
            let mut stacking = stacking_of(&node);
            if let Some(text) = &self.stacking {
                let text = text.0.trim();
                if text.is_empty() {
                    stacking = None;
                } else {
                    let Some(stacking_text) = STACKINGS.iter().find(|known| **known == text) else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{text}` is not a stacking of a chart: it is one of {}",
                                STACKINGS.join(", ")
                            ),
                        });
                    };
                    stacking = Some(stacking_text.to_string());
                }
            }
            // The **colours** of the series: a list of the tree's own
            // colours.
            let mut colours = colours_of(&node);
            if let Some(list) = &self.colours {
                let Some(list) = list.as_array() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the colours of a chart are a list of them".to_string(),
                    });
                };
                let mut read = Vec::new();
                for colour in list {
                    let Some(text) = colour.as_str() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the colours of a chart are a list of them".to_string(),
                        });
                    };
                    let Some(colour) = crate::colours::colour_of(text) else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`{}` is not a colour: a colour is `#rrggbb`", text.trim()),
                        });
                    };
                    match colour {
                        Some(colour) => read.push(colour),
                        None => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "the colour of a series is a colour, and `none` is not one"
                                    .to_string(),
                            });
                        }
                    }
                }
                colours = read;
            }
            // The **legend**.
            let mut legend = legend_of_chart(&node, &kind);
            if let Some(text) = &self.legend {
                let Some(place) = legend_of(&text.0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{}` is not a place for the legend: it is one of {}",
                            text.0.trim(),
                            LEGENDS.join(", ")
                        ),
                    });
                };
                legend = place.to_string();
            }
            if let Some(node) = session.document_mut()?.node_mut(chart) {
                node.data["range"] = match &range {
                    Some(range) => json!(range),
                    None => Json::Null,
                };
                node.data["kind"] = json!(kind.clone());
                node.data["stacking"] = match &stacking {
                    Some(stacking) => json!(stacking),
                    None => Json::Null,
                };
                node.data["title"] = title.clone();
                node.data["legend"] = json!(legend.clone());
                node.data["colours"] = json!(colours.clone());
                if let Some(on) = self.data_labels {
                    node.data["dataLabels"] = json!(on.0);
                }
                if let Some(on) = self.gridlines {
                    node.data["gridlines"] = json!(on.0);
                }
                if let Some(text) = &self.x_title {
                    let text = text.0.trim().to_string();
                    node.data["xTitle"] = if text.is_empty() { Json::Null } else { json!(text) };
                }
                if let Some(text) = &self.y_title {
                    let text = text.0.trim().to_string();
                    node.data["yTitle"] = if text.is_empty() { Json::Null } else { json!(text) };
                }
                if let Some(flag) = self.switch_row_column {
                    node.data["rows"] = json!(flag.0);
                }
            }
            Ok(Outcome::changed(format!("the chart `{chart}` is set")).with_data(json!({
                "chart": chart,
                "range": range,
                "kind": kind,
            })))

        }
    }

    /// **Turn** an **element** of a chart on or off.
    ///
    /// The tree's own: the elements of a chart are the **title**, the
    /// **legend**, the **data labels**, the **gridlines**, the **titles of
    /// the axes**, the **smooth** line and the **markers** — and an element
    /// that is not one of them is refused.
    ///
    /// The rules:
    ///
    /// - the element is turned **on** unless it is said to be off;
    /// - the **title** is the title the chart has, or `Chart Title` when
    ///   it has none, and an empty title when the title is turned off;
    /// - the **legend** is `none` when it is turned off, and it is put
    ///   where it is said to be when it is turned on;
    /// - the **titles of the axes** are the titles the chart has, or
    ///   `Axis Title` when it has none, and they are taken away when they
    ///   are turned off.
    /// **Change** the **design** of a chart: its quick layout, the
    /// colour behind its series and the colour of their edges.
    ///
    /// The **quick layouts** are the tree's own six: each one says where
    /// the legend is, whether the data labels are shown, whether the
    /// gridlines are shown and whether the axes have titles, and a
    /// layout is **one command** that says all four at once. A layout
    /// that is not one of the six is refused by name.
    ///
    /// The **colours** are the tree's own: `#rrggbb`. A colour that is
    /// not a colour is refused by name, and so is `none` where a colour
    /// is asked for.
    ///
    /// What is not said stays as it was.
    grid.chart.design {
        area: "grid",
        layer: "grid",
        icon: "chart",
        mutates,
        undoable,
        params: {
            /// The chart.
            chart: NodeRef,
            /// The quick layout: `1` to `6`.
            layout: Option<Text>,
            /// The colour behind the series of the chart.
            fill: Option<Text>,
            /// The colour of the edges of the series of the chart.
            outline: Option<Text>,
        },
        run: {
            let id = "grid.chart.design".to_string();
            let chart = self.chart.0;
            let Some(node) = session.document().node(chart).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no chart `{chart}`"),
                });
            };
            if node.kind != "grid.chart" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{chart}` is a `{}` and not a chart", node.kind),
                });
            }
            // The **quick layout**: the four things it says.
            let mut legend = legend_of_chart(&node, &kind_of_chart(&node));
            let mut labels = element_on(&node, "dataLabels");
            let mut gridlines = element_on(&node, "gridlines");
            let mut laid_out = false;
            let mut axes = false;
            if let Some(text) = &self.layout {
                let text = text.0.trim();
                let Ok(number) = text.parse::<u32>() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{text}` is not a layout of a chart: it is a number from one to {LAYOUTS}"
                        ),
                    });
                };
                let Some((place, labels_on, gridlines_on, axes_on)) = layout_of(number) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{number}` is not a layout of a chart: it is a number from one to {LAYOUTS}"
                        ),
                    });
                };
                legend = place.to_string();
                labels = labels_on;
                gridlines = gridlines_on;
                laid_out = true;
                axes = axes_on;
            }
            // The **colours**: the colour behind the series and the
            // colour of their edges.
            let mut fill = node.data.get("fill").and_then(|fill| fill.as_str()).map(str::to_string);
            let mut outline =
                node.data.get("outline").and_then(|outline| outline.as_str()).map(str::to_string);
            for (given, colour) in [(&self.fill, &mut fill), (&self.outline, &mut outline)] {
                let Some(given) = given else { continue };
                let text = given.0.trim();
                let Some(read) = crate::colours::colour_of(text) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("`{text}` is not a colour: a colour is `#rrggbb`"),
                    });
                };
                let Some(read) = read else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the colour of a chart is a colour, and `none` is not one".to_string(),
                    });
                };
                *colour = Some(read);
            }
            // The **titles of the axes**: the ones the chart has, or the
            // tree's own when the layout says the axes have titles, and
            // none when it says they do not.
            let axis = |name: &str| {
                node.data
                    .get(name)
                    .and_then(|title| title.as_str())
                    .map(|title| title.to_string())
                    .filter(|title| !title.is_empty())
            };
            let (x_title, y_title) = match (laid_out, axes) {
                (true, true) => (
                    axis("xTitle").or_else(|| Some("Axis Title".to_string())),
                    axis("yTitle").or_else(|| Some("Axis Title".to_string())),
                ),
                (true, false) => (None, None),
                // Without a **layout** the titles of the axes are the
                // ones the chart has.
                (false, _) => (axis("xTitle"), axis("yTitle")),
            };
            if let Some(node) = session.document_mut()?.node_mut(chart) {
                node.data["legend"] = json!(legend.clone());
                node.data["dataLabels"] = json!(labels);
                node.data["gridlines"] = json!(gridlines);
                if laid_out {
                    node.data["xTitle"] = match &x_title {
                        Some(title) => json!(title),
                        None => Json::Null,
                    };
                    node.data["yTitle"] = match &y_title {
                        Some(title) => json!(title),
                        None => Json::Null,
                    };
                }
                node.data["fill"] = match &fill {
                    Some(colour) => json!(colour),
                    None => Json::Null,
                };
                node.data["outline"] = match &outline {
                    Some(colour) => json!(colour),
                    None => Json::Null,
                };
            }
            Ok(Outcome::changed(format!("the design of the chart `{chart}` is set")).with_data(json!({
                "chart": chart,
                "legend": legend,
                "dataLabels": labels,
                "gridlines": gridlines,
                "fill": fill,
                "outline": outline,
            })))

        }
    }

    grid.chart.element {
        area: "grid",
        layer: "grid",
        icon: "chart",
        mutates,
        undoable,
        params: {
            /// The chart.
            chart: NodeRef,
            /// The element: `title`, `legend`, `dataLabels`, `gridlines`,
            /// `axisTitles`, `smooth` or `markers`.
            element: Text,
            /// Whether the element is on; it is on unless it is said to be
            /// off.
            on: Option<Bool>,
            /// Where the legend is: `bottom`, `top`, `left` or `right`.
            position: Option<Text>,
        },
        run: {
            let id = "grid.chart.element".to_string();
            let chart = self.chart.0;
            let Some(node) = session.document().node(chart).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no chart `{chart}`"),
                });
            };
            if node.kind != "grid.chart" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{chart}` is a `{}` and not a chart", node.kind),
                });
            }
            let Some(element) = element_of(&self.element.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "`{}` is not an element of a chart: it is one of {}",
                        self.element.0.trim(),
                        ELEMENTS.join(", ")
                    ),
                });
            };
            let on = self.on.map(|on| on.0).unwrap_or(true);
            let kind = kind_of_chart(&node);
            // The **legend**: where it is put.
            let mut legend = legend_of_chart(&node, &kind);
            if element == "legend"
                && on
                && let Some(text) = &self.position
            {
                let Some(place) = legend_of(&text.0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{}` is not a place for the legend: it is one of {}",
                            text.0.trim(),
                            LEGENDS.join(", ")
                        ),
                    });
                };
                legend = place.to_string();
            }
            if element == "legend" && !on {
                legend = "none".to_string();
            }
            // The **title**: the one it has, or the tree's own.
            let title = if element == "title" {
                if on {
                    node.data
                        .get("title")
                        .and_then(|title| title.as_str())
                        .map(|title| title.to_string())
                        .filter(|title| !title.is_empty())
                        .unwrap_or_else(|| "Chart Title".to_string())
                } else {
                    String::new()
                }
            } else {
                node.data
                    .get("title")
                    .and_then(|title| title.as_str())
                    .map(|title| title.to_string())
                    .unwrap_or_default()
            };
            // The **titles of the axes**.
            let axis = |name: &str| {
                node.data
                    .get(name)
                    .and_then(|title| title.as_str())
                    .map(|title| title.to_string())
                    .filter(|title| !title.is_empty())
            };
            let (x_title, y_title) = if element == "axistitles" {
                if on {
                    (
                        axis("xTitle").or_else(|| Some("Axis Title".to_string())),
                        axis("yTitle").or_else(|| Some("Axis Title".to_string())),
                    )
                } else {
                    (None, None)
                }
            } else {
                (axis("xTitle"), axis("yTitle"))
            };
            if let Some(node) = session.document_mut()?.node_mut(chart) {
                node.data["legend"] = json!(legend.clone());
                if element == "title" {
                    node.data["title"] = if title.is_empty() { Json::Null } else { json!(title.clone()) };
                }
                if element == "datalabels" {
                    node.data["dataLabels"] = json!(on);
                }
                if element == "gridlines" {
                    node.data["gridlines"] = json!(on);
                }
                if element == "smooth" {
                    node.data["smooth"] = json!(on);
                }
                if element == "markers" {
                    node.data["markers"] = json!(on);
                }
                if element == "axistitles" {
                    node.data["xTitle"] = match &x_title {
                        Some(title) => json!(title),
                        None => Json::Null,
                    };
                    node.data["yTitle"] = match &y_title {
                        Some(title) => json!(title),
                        None => Json::Null,
                    };
                }
            }
            Ok(Outcome::changed(format!("the element `{element}` of the chart `{chart}` is set")).with_data(
                json!({
                    "chart": chart,
                    "element": element,
                    "on": on,
                    "legend": legend,
                }),
            ))

        }
    }

    /// **Take** a chart away.
    grid.chart.remove {
        area: "grid",
        layer: "grid",
        icon: "chart",
        mutates,
        undoable,
        params: {
            /// The chart.
            chart: NodeRef,
        },
        run: {
            let id = "grid.chart.remove".to_string();
            let chart = self.chart.0;
            let Some(node) = session.document().node(chart).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no chart `{chart}`"),
                });
            };
            if node.kind != "grid.chart" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{chart}` is a `{}` and not a chart", node.kind),
                });
            }
            session.document_mut()?.remove_node(chart);
            Ok(Outcome::changed(format!("the chart `{chart}` is taken away"))
                .with_data(json!({ "chart": chart })))

        }
    }
}

/// Whether an **element** of a chart is on: the tree's own default is
/// that the data labels and the smooth line are off, and that the
/// gridlines are on.
pub fn element_on(chart: &Node, key: &str) -> bool {
    match chart.data.get(key) {
        Some(value) => value.as_bool().unwrap_or(false),
        None => key == "gridlines",
    }
}
