//! The **shape** of the cells of a table.
//!
//! A cell of a table may carry **borders** — a line on each of its four
//! sides — and a **shading** — the colour it is painted with. The shape
//! of a cell is a fact of the **table**, and it says **which cell** it
//! is: the cell at a row and a column.
//!
//! The shape moves with the cell. A **row** that goes in pushes the
//! shapes of the rows below it down, and a row that comes out takes the
//! shapes of that row with it and pulls the shapes of the rows below it
//! up; and the same is true of a column. The rule is the rule of the
//! **merges**, which move in the same way, and the shape of a cell is
//! as much a fact of the cell as the value in it is.
//!
//! A cell with **no shape** is a cell that has neither borders nor a
//! shading, and it is not in the list at all: the list holds the cells
//! that have a shape, and nothing else.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, Session};

/// The **shapes** of the cells of a table, as they are kept.
pub fn shapes_of(node: &Node) -> Vec<Json> {
    node.data.get("cell_shapes").and_then(|shapes| shapes.as_array()).cloned().unwrap_or_default()
}

/// The **shape** of the cell at a place, if it has one.
pub fn shape_at(shapes: &[Json], row: usize, column: usize) -> Option<Json> {
    shapes
        .iter()
        .find(|shape| {
            shape.get("row").and_then(|row| row.as_u64()) == Some(row as u64)
                && shape.get("column").and_then(|column| column.as_u64()) == Some(column as u64)
        })
        .cloned()
}

/// The **shapes** with the **borders** of the cell at a place, and the
/// borders removed when there are none.
///
/// A shape that holds nothing is not a shape, and it goes away.
pub fn with_borders(shapes: &[Json], row: usize, column: usize, borders: Option<Json>) -> Vec<Json> {
    with_a_fact(shapes, row, column, "borders", borders)
}

/// The **shapes** with the **shading** of the cell at a place, and the
/// shading removed when there is none.
pub fn with_shading(shapes: &[Json], row: usize, column: usize, shading: Option<String>) -> Vec<Json> {
    with_a_fact(shapes, row, column, "shading", shading.map(Json::String))
}

/// The **shapes** with the **style** of the cell at a place, and the style
/// removed when there is none.
pub fn with_style(shapes: &[Json], row: usize, column: usize, style: Option<String>) -> Vec<Json> {
    with_a_fact(shapes, row, column, "style", style.map(Json::String))
}

/// The **shapes** with one **fact** of the cell at a place set.
fn with_a_fact(shapes: &[Json], row: usize, column: usize, key: &str, value: Option<Json>) -> Vec<Json> {
    let mut out: Vec<Json> = Vec::with_capacity(shapes.len() + 1);
    let mut found = false;
    for shape in shapes {
        let at = shape.get("row").and_then(|row| row.as_u64()) == Some(row as u64)
            && shape.get("column").and_then(|column| column.as_u64()) == Some(column as u64);
        if !at {
            out.push(shape.clone());
            continue;
        }
        found = true;
        let mut shape = shape.clone();
        match &value {
            Some(value) => shape[key] = value.clone(),
            None => {
                if let Some(map) = shape.as_object_mut() {
                    map.remove(key);
                }
            }
        }
        if holds_nothing(&shape) {
            continue;
        }
        out.push(shape);
    }
    if !found && let Some(value) = value {
        out.push(json!({ "row": row, "column": column, key: value }));
    }
    out.sort_by(|one, other| {
        let row = |shape: &Json| shape.get("row").and_then(|row| row.as_u64()).unwrap_or(0);
        let column = |shape: &Json| shape.get("column").and_then(|column| column.as_u64()).unwrap_or(0);
        (row(one), column(one)).cmp(&(row(other), column(other)))
    });
    out
}

/// Whether a shape **holds nothing**: it names no cell and carries no
/// fact.
fn holds_nothing(shape: &Json) -> bool {
    let Some(map) = shape.as_object() else { return true };
    map.keys().all(|key| key == "row" || key == "column")
}

/// The **shapes** after a **row** goes in at a place.
pub fn after_row_added(shapes: &[Json], at: usize) -> Vec<Json> {
    shapes
        .iter()
        .map(|shape| {
            let mut shape = shape.clone();
            let row = shape.get("row").and_then(|row| row.as_u64()).unwrap_or(0) as usize;
            if row >= at {
                shape["row"] = json!(row + 1);
            }
            shape
        })
        .collect()
}

/// The **shapes** after a **row** comes out: the shape of that row goes
/// with it, and the rows below it come up.
pub fn after_row_removed(shapes: &[Json], row: usize) -> Vec<Json> {
    shapes
        .iter()
        .filter_map(|shape| {
            let at = shape.get("row").and_then(|row| row.as_u64()).unwrap_or(0) as usize;
            if at == row {
                return None;
            }
            let mut shape = shape.clone();
            if at > row {
                shape["row"] = json!(at - 1);
            }
            Some(shape)
        })
        .collect()
}

/// The **shapes** after a **column** goes in at a place.
pub fn after_column_added(shapes: &[Json], at: usize) -> Vec<Json> {
    shapes
        .iter()
        .map(|shape| {
            let mut shape = shape.clone();
            let column = shape.get("column").and_then(|column| column.as_u64()).unwrap_or(0) as usize;
            if column >= at {
                shape["column"] = json!(column + 1);
            }
            shape
        })
        .collect()
}

/// The **shapes** after a **column** comes out: the shape of that
/// column goes with it, and the columns beside it come back.
pub fn after_column_removed(shapes: &[Json], column: usize) -> Vec<Json> {
    shapes
        .iter()
        .filter_map(|shape| {
            let at = shape.get("column").and_then(|column| column.as_u64()).unwrap_or(0) as usize;
            if at == column {
                return None;
            }
            let mut shape = shape.clone();
            if at > column {
                shape["column"] = json!(at - 1);
            }
            Some(shape)
        })
        .collect()
}

/// Put a table's **shapes** back into a table.
pub(crate) fn write_shapes(
    session: &mut Session,
    id: &str,
    table: u64,
    shapes: &[Json],
) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(table) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no table `{table}`"),
        });
    };
    if shapes.is_empty() {
        node.data.as_object_mut().map(|map| map.remove("cell_shapes"));
    } else {
        node.data["cell_shapes"] = Json::Array(shapes.to_vec());
    }
    Ok(())
}
