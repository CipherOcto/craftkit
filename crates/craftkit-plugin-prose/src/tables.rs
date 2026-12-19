//! The **cells** of a table.
//!
//! A table is a **grid**: rows of cells, and every row as long as
//! every other row. A cell holds a **value** — a number, a text, a
//! nothing — and not a tree: a cell that holds blocks is a different
//! thing, and this battery does not pretend to have one.
//!
//! The grid may be **read** a cell at a time, **written** a cell at a
//! time, and it may be **changed** by a row or a column going in or
//! coming out. A table's own **measurements** — a row's height, a
//! column's width and the even division of a space — are facts of the
//! table, and a height or a width of zero or less is refused.
//!
//! # What the port found
//!
//! - **The tree's table is a tree**: every cell holds paragraphs, and
//!   a cell has an identity of its own that a row or a column insert
//!   moves about. Here a cell is a **value in a row**, and a cell is
//!   found by its **row and its column** — there is no cell identity
//!   to keep, and a row that goes in pushes the rows below it down.
//! - **The tree's table is a grid and says so**: a row of one length
//!   beside a row of another is not a table. Here the same, and a
//!   table whose rows are not the same length is **refused** rather
//!   than tidied up: a table that is nearly a grid is a table whose
//!   cells cannot be addressed.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// Whether the **first row** of a table is a **header row**.
///
/// A header row says what the columns are, and it is the row a
/// screen reader reads to know the names of the columns. A table
/// that does not say is a table that does not say.
pub fn has_a_header(node: &Node) -> bool {
    node.data.get("header").and_then(|header| header.as_bool()).unwrap_or(false)
}

/// The **order** of two cells of a column.
///
/// The order is the tree's own:
///
/// - a cell that holds **nothing** comes **last**: a table that is
///   sorted puts the rows that have something first;
/// - a cell that holds a **number** comes before a cell that holds a
///   **text**, and two numbers are ordered by their value;
/// - two **texts** are ordered without regard to their case, and two
///   texts that are the same without regard to their case are ordered
///   by their letters.
fn order_of(one: &Json, other: &Json) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (one, other) {
        (Json::Null, Json::Null) => Ordering::Equal,
        // A cell that holds **nothing** comes last.
        (Json::Null, _) => Ordering::Greater,
        (_, Json::Null) => Ordering::Less,
        // A **number** comes before a **text**.
        (Json::Number(one), Json::Number(other)) => {
            one.as_f64().unwrap_or(0.0).total_cmp(&other.as_f64().unwrap_or(0.0))
        }
        (Json::Number(_), _) => Ordering::Less,
        (_, Json::Number(_)) => Ordering::Greater,
        // Two **texts**: without regard to their case, and then by their
        // letters.
        (Json::String(one), Json::String(other)) => {
            let folded = one.to_lowercase().cmp(&other.to_lowercase());
            if folded == Ordering::Equal { one.cmp(other) } else { folded }
        }
        (one, other) => one.to_string().cmp(&other.to_string()),
    }
}

/// The **width** of a table's grid, in columns.
fn column_count(node: &Node) -> usize {
    node.data
        .get("rows")
        .and_then(|rows| rows.as_array())
        .and_then(|rows| rows.first())
        .and_then(|row| row.as_array())
        .map(|row| row.len())
        .unwrap_or(0)
}

/// The stored **measurements** of a table, padded with nothing to the count.
fn measurements_of(node: &Node, key: &str, count: usize) -> Vec<Json> {
    let stored = node.data.get(key).and_then(|values| values.as_array()).cloned().unwrap_or_default();
    (0..count)
        .map(|index| {
            stored
                .get(index)
                .filter(|value| value.as_f64().is_some_and(|number| number.is_finite() && number > 0.0))
                .cloned()
                .unwrap_or(Json::Null)
        })
        .collect()
}

/// The **heights** of the rows of a table, a row at a time.
pub fn row_heights_of(node: &Node) -> Vec<Json> {
    measurements_of(node, "row_heights", row_count(node))
}

/// The **widths** of the columns of a table, a column at a time.
pub fn column_widths_of(node: &Node) -> Vec<Json> {
    measurements_of(node, "column_widths", column_count(node))
}

/// Write a table's **measurements**: a list of heights or widths, or no
/// list at all when every one of them is nothing.
fn write_measurements(
    session: &mut Session,
    id: &str,
    table: u64,
    key: &str,
    values: &[Json],
) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(table) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no table `{table}`"),
        });
    };
    if values.iter().all(|value| value.is_null()) {
        if let Some(map) = node.data.as_object_mut() {
            map.remove(key);
        }
    } else {
        node.data[key] = Json::Array(values.to_vec());
    }
    Ok(())
}

/// The **alt text** of a table: what it says about itself.
///
/// A table that says nothing has no alt text, and the answer is
/// nothing and not an empty text that means the same thing.
pub fn alt_of(table: &Node) -> Option<String> {
    table
        .data
        .get("alt")
        .and_then(|alt| alt.as_str())
        .map(|alt| alt.to_string())
        .filter(|alt| !alt.trim().is_empty())
}

commands! {
    /// **Say** what a table is.
    prose.table.alt {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The text that stands for it.
            ///
            /// An empty text takes the alt text away.
            alt: Text,
        },
        run: {
            let id = "prose.table.alt".to_string();
            let table = self.table.0;
            the_table(session, &id, table)?;
            let alt = self.alt.0.trim().to_string();
            let node = session.document_mut()?.node_mut(table);
            let Some(node) = node else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{table}`"),
                });
            };
            if alt.is_empty() {
                // An **empty** value takes the fact away.
                if let Some(map) = node.data.as_object_mut() {
                    map.remove("alt");
                }
            } else {
                node.data["alt"] = json!(alt.clone());
            }
            Ok(Outcome::changed(if alt.is_empty() {
                format!("the table `{table}` says nothing about itself")
            } else {
                format!("the table `{table}` says what it is")
            })
            .with_data(json!({ "table": table, "alt": alt })))

        }
    }

    /// **Say** whether the first row of a table is a header row.
    prose.table.header {
        area: "prose",
        layer: "prose",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// Whether the first row is a header row.
            header: Bool,
        },
        run: {
            let id = "prose.table.header".to_string();
            let table = self.table.0;
            the_table(session, &id, table)?;
            if let Some(node) = session.document_mut()?.node_mut(table) {
                node.data["header"] = json!(self.header.0);
            }
            Ok(Outcome::changed(if self.header.0 {
                format!("the first row of the table `{table}` is a header row")
            } else {
                format!("the first row of the table `{table}` is not a header row")
            })
            .with_data(json!({ "table": table, "header": self.header.0 })))

        }
    }

    /// **Read** a cell of a table.
    prose.table.cell.get {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The table.
            table: NodeRef,
            /// The row the cell is in, counting from nothing.
            row: Number,
            /// The column the cell is in, counting from nothing.
            column: Number,
        },
        run: {
            let id = "prose.table.cell.get".to_string();
            let table = self.table.0;
            let row = index_of(&id, self.row, "row")?;
            let column = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let rows = rows_of(node, &id)?;
            let Some(cells) = rows.get(row) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no row `{row}`"),
                });
            };
            if column >= cells.len() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the row `{row}` of the table `{table}` has no column `{column}`"),
                });
            }
            // The **value** of the cell: what it holds, or what its
            // formula gives.
            let (value, reason) = match crate::formula::value_of(&rows, row, column) {
                Ok(value) => (value, Json::Null),
                Err(why) => (Json::Null, Json::String(why)),
            };
            Ok(Outcome::new(format!("the cell {row},{column} of the table `{table}`"))
                .with_data(json!({
                    "table": table,
                    "row": row,
                    "column": column,
                    "value": value,
                    "reason": reason,
                })))

        }
    }

    /// **Set** a cell of a table.
    prose.table.cell.set {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The row the cell is in, counting from nothing.
            row: Number,
            /// The column the cell is in, counting from nothing.
            column: Number,
            /// What the cell holds.
            value: Json,
        },
        run: {
            let id = "prose.table.cell.set".to_string();
            let table = self.table.0;
            let row = index_of(&id, self.row, "row")?;
            let column = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let mut rows = rows_of(node, &id)?;
            let Some(cells) = rows.get_mut(row) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no row `{row}`"),
                });
            };
            if column >= cells.len() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the row `{row}` of the table `{table}` has no column `{column}`"),
                });
            }
            if crate::formula::formula_of(&self.value).is_some() {
                // A **formula** is set by `prose.table.formula`, which
                // works it out before it stores it.
                return Err(EngineError::Failed {
                    id,
                    message: "a formula is set by prose.table.formula".to_string(),
                });
            }
            cells[column] = self.value.clone();
            write_rows(session, &id, table, &rows)?;
            Ok(Outcome::changed(format!("set the cell {row},{column} of the table `{table}`"))
                .with_data(json!({ "table": table, "row": row, "column": column })))

        }
    }

    /// Put a **formula** in a cell.
    ///
    /// The **value** of the cell is then **derived**: it is worked out
    /// from the formula every time it is asked for, and it is never
    /// stored.
    ///
    /// A formula that cannot be worked out is **refused** — a syntax
    /// error, a function the tree does not have, a cell that is not
    /// there — and it is never stored.
    prose.table.formula {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The row the cell is in, counting from nothing.
            row: Number,
            /// The column the cell is in, counting from nothing.
            column: Number,
            /// The **formula**, as it is written: `=SUM(ABOVE)`.
            formula: Text,
        },
        run: {
            let id = "prose.table.formula".to_string();
            let table = self.table.0;
            let row = index_of(&id, self.row, "row")?;
            let column = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let mut rows = rows_of(node, &id)?;
            let Some(cells) = rows.get(row) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no row `{row}`"),
                });
            };
            if column >= cells.len() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the row `{row}` of the table `{table}` has no column `{column}`"),
                });
            }
            let formula = self.formula.0.trim().to_string();
            if formula.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a formula says something".to_string(),
                });
            }
            if formula.chars().count() > crate::formula::MAX_FORMULA {
                return Err(EngineError::Failed {
                    id,
                    message: format!("a formula is at most {} characters long", crate::formula::MAX_FORMULA),
                });
            }
            // The formula is **worked out** before it is stored: a
            // formula that names a cell that is not there is refused.
            let value = crate::formula::evaluate(&rows, row, column, &formula)
                .map_err(|why| EngineError::Failed { id: id.clone(), message: why })?;
            rows[row][column] = json!({ "formula": formula });
            write_rows(session, &id, table, &rows)?;
            Ok(Outcome::changed(format!("the cell {row},{column} of the table `{table}` has a formula"))
                .with_data(json!({
                    "table": table,
                    "row": row,
                    "column": column,
                    "value": value,
                })))

        }
    }

    /// **Read** the **formula** of a cell, and the value it gives.
    ///
    /// A cell with **no formula** has no value to give, and the answer
    /// says so.
    prose.table.formula.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The table.
            table: NodeRef,
            /// The row the cell is in, counting from nothing.
            row: Number,
            /// The column the cell is in, counting from nothing.
            column: Number,
        },
        run: {
            let id = "prose.table.formula.read".to_string();
            let table = self.table.0;
            let row = index_of(&id, self.row, "row")?;
            let column = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let rows = rows_of(node, &id)?;
            let Some(cells) = rows.get(row) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no row `{row}`"),
                });
            };
            let Some(cell) = cells.get(column) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the row `{row}` of the table `{table}` has no column `{column}`"),
                });
            };
            let formula = crate::formula::formula_of(cell);
            let (value, reason) = match &formula {
                None => (Json::Null, Json::Null),
                Some(formula) => match crate::formula::evaluate(&rows, row, column, formula) {
                    Ok(value) => (Json::from(value), Json::Null),
                    Err(why) => (Json::Null, Json::String(why)),
                },
            };
            Ok(Outcome::new(format!("the cell {row},{column} of the table `{table}`"))
                .with_data(json!({
                    "table": table,
                    "row": row,
                    "column": column,
                    "formula": formula,
                    "value": value,
                    "reason": reason,
                })))

        }
    }

    /// **Sort** the rows of a table by a column.
    ///
    /// The rows come back in the order the sort names, and a column
    /// that is not in the table is **refused**.
    ///
    /// The sort is **stable**: rows whose cells are equal keep the
    /// order they had.
    ///
    /// And the **header row** is not sorted: it is the header, and the
    /// rows under it are the ones that are sorted.
    prose.table.sort {
        area: "prose",
        layer: "prose",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The column the rows are sorted by.
            column: Number,
            /// Whether the order is the other way round.
            descending: Option<Bool>,
        },
        run: {
            let id = "prose.table.sort".to_string();
            let table = self.table.0;
            let column = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let rows = rows_of(node, &id)?;
            // The column must be in the table.
            let width = rows.first().map(|row| row.len()).unwrap_or(0);
            if column >= width {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no column `{column}`"),
                });
            }
            // The **header row** is not sorted.
            let first = if has_a_header(node) { 1 } else { 0 };
            // The **values** the rows are ordered by: what a cell holds,
            // or what its formula gives.
            let mut ordered: Vec<(Json, Vec<Json>)> = Vec::with_capacity(rows.len());
            for (index, row) in rows.iter().enumerate().skip(first) {
                let value = crate::formula::value_of(&rows, index, column)
                    .map_err(|why| EngineError::Failed { id: id.clone(), message: why })?;
                ordered.push((value, row.clone()));
            }
            // The sort is **stable**: rows whose cells are equal keep the
            // order they had.
            let descending = self.descending.map(|descending| descending.0).unwrap_or(false);
            if descending {
                ordered.sort_by(|one, other| order_of(&other.0, &one.0));
            } else {
                ordered.sort_by(|one, other| order_of(&one.0, &other.0));
            }
            let mut sorted: Vec<Vec<Json>> = rows[..first].to_vec();
            sorted.extend(ordered.into_iter().map(|(_, row)| row));
            write_rows(session, &id, table, &sorted)?;
            Ok(Outcome::changed(format!("the rows of the table `{table}` are sorted by the column `{column}`"))
                .with_data(json!({
                    "table": table,
                    "column": column,
                    "descending": descending,
                    // The rows come back in the order the sort names.
                    "rows": sorted,
                })))

        }
    }

    /// Put a **row** in a table.
    prose.table.row.add {
        area: "prose",
        layer: "prose",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// Where the row goes: the rows below it move down. The end of the
            /// table when it is not said.
            at: Option<Number>,
        },
        run: {
            let id = "prose.table.row.add".to_string();
            let table = self.table.0;
            let node = the_table(session, &id, table)?;
            let mut rows = rows_of(node, &id)?;
            let width = rows.first().map(|row| row.len()).unwrap_or(0);
            let at = match &self.at {
                Some(at) => index_of(&id, *at, "row")?,
                None => rows.len(),
            };
            if at > rows.len() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no row `{at}`"),
                });
            }
            // The **merges** move with the rows.
            let merges = crate::merges::merges_after_row_added(&crate::merges::merges_of(node), at);
            // The **shapes** of the cells move with the rows.
            let shapes = crate::cellshapes::after_row_added(&crate::cellshapes::shapes_of(node), at);
            // The **heights** of the rows move with them too.
            let mut heights = row_heights_of(node);
            heights.insert(at, Json::Null);
            let empty: Vec<Json> = (0..width).map(|_| Json::Null).collect();
            rows.insert(at, empty);
            write_rows(session, &id, table, &rows)?;
            write_merges(session, &id, table, &merges)?;
            crate::cellshapes::write_shapes(session, &id, table, &shapes)?;
            write_measurements(session, &id, table, "row_heights", &heights)?;
            Ok(Outcome::changed(format!("put a row in the table `{table}`"))
                .with_data(json!({ "table": table, "at": at, "rows": rows.len() })))

        }
    }

    /// Take a **row** out of a table.
    prose.table.row.remove {
        area: "prose",
        layer: "prose",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The row that goes.
            row: Number,
        },
        run: {
            let id = "prose.table.row.remove".to_string();
            let table = self.table.0;
            let row = index_of(&id, self.row, "row")?;
            let node = the_table(session, &id, table)?;
            let mut rows = rows_of(node, &id)?;
            if row >= rows.len() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no row `{row}`"),
                });
            }
            // A row that is the **first** row of a merge holds the value
            // of the merged cell, and the value would go with it.
            let merges = crate::merges::merges_of(node);
            if merges.iter().any(|merge| merge.row == row) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the row `{row}` of the table `{table}` holds the value of a merged cell"),
                });
            }
            let merges = crate::merges::merges_after_row_removed(&merges, row);
            // The **shapes** of the cells move with the rows: the shape
            // of the row that goes goes with it.
            let shapes = crate::cellshapes::after_row_removed(&crate::cellshapes::shapes_of(node), row);
            // The **height** of the row that goes goes with it.
            let mut heights = row_heights_of(node);
            if row < heights.len() {
                heights.remove(row);
            }
            rows.remove(row);
            write_rows(session, &id, table, &rows)?;
            write_merges(session, &id, table, &merges)?;
            crate::cellshapes::write_shapes(session, &id, table, &shapes)?;
            write_measurements(session, &id, table, "row_heights", &heights)?;
            Ok(Outcome::changed(format!("took a row out of the table `{table}`"))
                .with_data(json!({ "table": table, "row": row, "rows": rows.len() })))

        }
    }

    /// Put a **column** in a table.
    prose.table.column.add {
        area: "prose",
        layer: "prose",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// Where the column goes: the columns beside it move right. The
            /// end of the table when it is not said.
            at: Option<Number>,
        },
        run: {
            let id = "prose.table.column.add".to_string();
            let table = self.table.0;
            let node = the_table(session, &id, table)?;
            let mut rows = rows_of(node, &id)?;
            let width = rows.first().map(|row| row.len()).unwrap_or(0);
            let at = match &self.at {
                Some(at) => index_of(&id, *at, "column")?,
                None => width,
            };
            if at > width {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no column `{at}`"),
                });
            }
            // The **merges** move with the columns.
            let merges = crate::merges::merges_after_column_added(&crate::merges::merges_of(node), at);
            // The **shapes** of the cells move with the columns.
            let shapes = crate::cellshapes::after_column_added(&crate::cellshapes::shapes_of(node), at);
            // The **widths** of the columns move with them too.
            let mut widths = column_widths_of(node);
            widths.insert(at, Json::Null);
            for row in rows.iter_mut() {
                row.insert(at, Json::Null);
            }
            write_rows(session, &id, table, &rows)?;
            write_merges(session, &id, table, &merges)?;
            crate::cellshapes::write_shapes(session, &id, table, &shapes)?;
            write_measurements(session, &id, table, "column_widths", &widths)?;
            Ok(Outcome::changed(format!("put a column in the table `{table}`"))
                .with_data(json!({ "table": table, "at": at, "width": width + 1 })))

        }
    }

    /// **Read** the **style** of a table.
    ///
    /// The style of a table is the style the table is **in**, and it is
    /// the same style a paragraph is in: a style is a node and the style
    /// of a block is an edge. A table with no style says so.
    prose.table.style.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The table.
            table: NodeRef,
        },
        run: {
            let id = "prose.table.style.read".to_string();
            let table = self.table.0;
            the_table(session, &id, table)?;
            let style = style_of(session.document(), table);
            let name = style.as_ref().map(|style| style.name.clone());
            Ok(Outcome::new(match &name {
                Some(name) => format!("the table `{table}` is in the style `{name}`"),
                None => format!("the table `{table}` is in no style"),
            })
            .with_data(json!({
                "table": table,
                "style": style.as_ref().map(|style| style.id),
                "name": name,
            })))

        }
    }

    /// Take a **column** out of a table.
    prose.table.column.remove {
        area: "prose",
        layer: "prose",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The column that goes.
            column: Number,
        },
        run: {
            let id = "prose.table.column.remove".to_string();
            let table = self.table.0;
            let column = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let mut rows = rows_of(node, &id)?;
            let width = rows.first().map(|row| row.len()).unwrap_or(0);
            if column >= width {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no column `{column}`"),
                });
            }
            // A column that is the **first** column of a merge holds the
            // value of the merged cell, and the value would go with it.
            let merges = crate::merges::merges_of(node);
            if merges.iter().any(|merge| merge.column == column) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the column `{column}` of the table `{table}` holds the value of a merged cell"
                    ),
                });
            }
            let merges = crate::merges::merges_after_column_removed(&merges, column);
            // The **shapes** of the cells move with the columns: the
            // shape of the column that goes goes with it.
            let shapes = crate::cellshapes::after_column_removed(&crate::cellshapes::shapes_of(node), column);
            // The **width** of the column that goes goes with it.
            let mut widths = column_widths_of(node);
            if column < widths.len() {
                widths.remove(column);
            }
            for row in rows.iter_mut() {
                row.remove(column);
            }
            write_rows(session, &id, table, &rows)?;
            write_merges(session, &id, table, &merges)?;
            crate::cellshapes::write_shapes(session, &id, table, &shapes)?;
            write_measurements(session, &id, table, "column_widths", &widths)?;
            Ok(Outcome::changed(format!("took a column out of the table `{table}`"))
                .with_data(json!({ "table": table, "column": column, "width": width - 1 })))

        }
    }
    /// **Set** the height of a row of a table.
    ///
    /// The row is counted from nothing, and the height is a number above
    /// zero: a height of zero or less is refused.
    prose.table.row.height {
        area: "prose",
        layer: "prose",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The row, counting from nothing.
            row: Number,
            /// The height: a number above zero.
            height: Number,
        },
        run: {
            let id = "prose.table.row.height".to_string();
            let table = self.table.0;
            let row_index = index_of(&id, self.row, "row")?;
            let node = the_table(session, &id, table)?;
            let rows = rows_of(node, &id)?;
            if row_index >= rows.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the table `{table}` has no row `{row_index}`"),
                });
            }
            let height = self.height.0;
            if !height.is_finite() || height <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a height is a number above zero".to_string(),
                });
            }
            let mut heights = row_heights_of(node);
            heights[row_index] = json!(height);
            write_measurements(session, &id, table, "row_heights", &heights)?;
            Ok(Outcome::changed(format!("the row `{row_index}` of the table `{table}` is {height} high"))
                .with_data(json!({ "table": table, "row": row_index, "height": height })))

        }
    }

    /// **Set** the width of a column of a table.
    ///
    /// The column is counted from nothing, and the width is a number above
    /// zero: a width of zero or less is refused.
    prose.table.column.width {
        area: "prose",
        layer: "prose",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The column, counting from nothing.
            column: Number,
            /// The width: a number above zero.
            width: Number,
        },
        run: {
            let id = "prose.table.column.width".to_string();
            let table = self.table.0;
            let column_index = index_of(&id, self.column, "column")?;
            let node = the_table(session, &id, table)?;
            let rows = rows_of(node, &id)?;
            let columns = rows.first().map(|row| row.len()).unwrap_or(0);
            if column_index >= columns {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the table `{table}` has no column `{column_index}`"),
                });
            }
            let width = self.width.0;
            if !width.is_finite() || width <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a width is a number above zero".to_string(),
                });
            }
            let mut widths = column_widths_of(node);
            widths[column_index] = json!(width);
            write_measurements(session, &id, table, "column_widths", &widths)?;
            Ok(Outcome::changed(format!("the column `{column_index}` of the table `{table}` is {width} wide"))
                .with_data(json!({ "table": table, "column": column_index, "width": width })))

        }
    }

    /// **Distribute** a table's rows or columns evenly.
    ///
    /// The room the caller gives is divided by the count of the rows or
    /// the columns, and every one of them is that even number. The
    /// distribution answers with the even number it divided to.
    prose.table.distribute {
        area: "prose",
        layer: "prose",
        icon: "align",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The axis: `rows` or `columns`.
            axis: Text,
            /// The room to divide evenly: a number above zero.
            total: Number,
        },
        run: {
            let id = "prose.table.distribute".to_string();
            let table = self.table.0;
            let node = the_table(session, &id, table)?;
            let rows = rows_of(node, &id)?;
            let axis = self.axis.0.trim().to_ascii_lowercase();
            if axis != "rows" && axis != "columns" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("`{axis}` is not an axis: it is `rows` or `columns`"),
                });
            }
            let total = self.total.0;
            if !total.is_finite() || total <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a total is a number above zero".to_string(),
                });
            }
            let (key, count) = if axis == "rows" {
                ("row_heights", rows.len())
            } else {
                ("column_widths", rows.first().map(|row| row.len()).unwrap_or(0))
            };
            if count == 0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the table `{table}` has no {axis} to distribute"),
                });
            }
            let even = total / count as f64;
            if !even.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the even share would not be a number".to_string(),
                });
            }
            let values = vec![json!(even); count];
            write_measurements(session, &id, table, key, &values)?;
            Ok(Outcome::changed(format!(
                "divided {total} evenly among the {axis} of the table `{table}`: {even} each"
            ))
            .with_data(json!({
                "table": table,
                "axis": axis,
                "total": total,
                "count": count,
                "even": even,
            })))

        }
    }
}

/// The **rows** of a table: how many there are.
pub fn row_count(node: &Node) -> usize {
    node.data.get("rows").and_then(|rows| rows.as_array()).map(|rows| rows.len()).unwrap_or(0)
}

/// The **rows** of a table: a grid, or an error.
///
/// Every row must be as long as every other row: a table that is not
/// a grid has no cell at some place, and a cell that is not there
/// cannot be read or written.
pub(crate) fn rows_of(node: &Node, id: &str) -> Result<Vec<Vec<Json>>, EngineError> {
    let rows = node.data.get("rows").and_then(|rows| rows.as_array()).cloned().unwrap_or_default();
    let mut grid: Vec<Vec<Json>> = Vec::with_capacity(rows.len());
    let mut width: Option<usize> = None;
    for row in rows {
        let Some(cells) = row.as_array() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a row of a table is a list of cells".to_string(),
            });
        };
        match width {
            None => width = Some(cells.len()),
            Some(width) if width != cells.len() => {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the rows of a table are the same length".to_string(),
                });
            }
            Some(_) => {}
        }
        grid.push(cells.clone());
    }
    Ok(grid)
}

/// The **table** a node is, if it is one.
pub(crate) fn the_table<'a>(session: &'a Session, id: &str, node: u64) -> Result<&'a Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no table `{node}`"),
        });
    };
    if found.kind != "prose.block.table" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{node}` is a `{}` and not a table", found.kind),
        });
    }
    Ok(found)
}

/// An **index** a command is about: a whole number, counting from
/// nothing.
pub(crate) fn index_of(id: &str, number: Number, what: &str) -> Result<usize, EngineError> {
    if !number.0.is_finite() || number.0 < 0.0 || number.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("a {what} is a whole number"),
        });
    }
    Ok(number.0 as usize)
}

/// The **cell** a command is about: the table, and the row and the
/// column the cell is in.
///
/// A cell that is not there is refused: a table whose rows are not the
/// same length has no cell at some place.
pub(crate) fn the_cell(
    session: &Session,
    id: &str,
    table: u64,
    row: usize,
    column: usize,
) -> Result<(), EngineError> {
    let node = the_table(session, id, table)?;
    let rows = rows_of(node, id)?;
    let Some(cells) = rows.get(row) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the table `{table}` has no row `{row}`"),
        });
    };
    if column >= cells.len() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the row `{row}` of the table `{table}` has no column `{column}`"),
        });
    }
    Ok(())
}

/// The **style** of a table: the style it is in, and its name.
///
/// The style of a block is a **relation**, and a table is a block: the
/// style of a table is the style the block carries.
pub fn style_of(document: &craftkit_sdk::Document, table: u64) -> Option<Node> {
    let relation = document
        .relations
        .iter()
        .find(|relation| relation.kind == "prose.styled_by" && relation.from == table)?;
    document.node(relation.to).cloned()
}

/// Put a table's **merges** back into a table.
pub(crate) fn write_merges(
    session: &mut Session,
    id: &str,
    table: u64,
    merges: &[crate::merges::Merge],
) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(table) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no table `{table}`"),
        });
    };
    node.data["merges"] = crate::merges::merges_into(merges);
    Ok(())
}

/// Put a table's **rows** back into a table.
pub(crate) fn write_rows(
    session: &mut Session,
    id: &str,
    table: u64,
    rows: &[Vec<Json>],
) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(table) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no table `{table}`"),
        });
    };
    node.data["rows"] = Json::Array(rows.iter().map(|row| Json::Array(row.clone())).collect());
    Ok(())
}
