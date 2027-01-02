//! **Step and Repeat**: copy a path into a grid of cells, or to fill a
//! sheet.
//!
//! The grid is `rows` by `columns`, read left to right and top to
//! bottom, and the **first cell is the path itself**. Neighbours are
//! spaced by the `gap` between their **bounds**, not between their
//! centres: a `gap_x` between columns and a `gap_y` between rows. A
//! negative gap lets neighbours overlap, and must be smaller than the
//! width or height it is between, so the pitch is positive.
//!
//! With `fill`, the sheet says how much room there is: the path is moved
//! to the sheet's top-left corner plus `margin`, and the grid becomes as
//! many cells as fit in the sheet, `rows` and `columns` ignored.
//!
//! With `rotate`, every other column (`columns`) or every other row
//! (`rows`) is turned a half turn about the centre of its cell.
//!
//! # The rules
//!
//! - A grid of more than `10_000` cells is refused by name.
//! - `rows` and `columns` are whole numbers from one to `10_000`, and
//!   anything else is refused by name.
//! - There is no artboard in the tree: `fill` needs a **sheet** to say
//!   where the room is, and a sheet without `fill` is refused.
//! - A `margin` is only used with `fill`, is zero by default and is not
//!   negative.
//! - A negative gap must be smaller than the width or height it is
//!   between; a path with no area to repeat and a grid that does not fit
//!   the sheet are refused.
//! - The rotation is `none`, `columns` or `rows`, and anything else is
//!   refused by name.
//!
//! # What the port found
//!
//! - **The upstream repeats the whole selection and groups multiple
//!   roots before copying.** Here the selection is one path, and every
//!   copy is a path of its own with a new id.
//! - **The upstream has an artboard to use as the sheet**, and pixel
//!   snapping for aligned objects. The tree has no artboard and no pixel
//!   grid: `sheet` is given explicitly, and the gaps are exact.
//! - **The upstream measures contour spacing, bridges a cut and moves
//!   the cut to a layer.** The tree has no cutting add-on, no contour
//!   spacing and no layers to extract to; the spacing is between the
//!   bounds.
//! - **The upstream's object limit counts every object inside each copy
//!   and refuses more than 250 000 copies.** Here a copy is one node,
//!   and the bound is the tree's own `10_000` cells.
//!
//! # What it does not do
//!
//! - **The spacing is between bounds**, not between contours.
//! - **There is no cut layer, cut stroke or bridges.**
//! - **One path at a time is repeated**, not a selection.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Point, Text};

use crate::geom;

/// The most cells a grid may hold.
const MAX_CELLS: usize = 10_000;
/// A small allowance for rounding in the sheet and gap arithmetic.
const EPS: f64 = 1e-9;

/// Which cells of the grid are turned by a half turn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Alternate {
    None,
    Columns,
    Rows,
}

/// One cell of a layout: its place in the grid, the offset of its
/// top-left corner from the first cell's, and whether its copy is turned
/// by a half turn about the cell's centre.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Cell {
    row: usize,
    col: usize,
    dx: f64,
    dy: f64,
    turned: bool,
}

/// How many items of `size` with `gap` between them fit in `room` (all
/// at least zero).
fn fit_count(room: f64, size: f64, gap: f64) -> usize {
    if !(room.is_finite() && size.is_finite() && gap.is_finite()) || size <= 0.0 || room < size - EPS {
        return 0;
    }
    (((room + gap) / (size + gap)) + EPS).floor().max(0.0) as usize
}

/// The `(rows, columns)` of items `w` × `h` with gaps `gx`, `gy` that
/// fit a sheet `sw` × `sh` inside `margin` on every side.
fn fill_counts(sw: f64, sh: f64, margin: f64, w: f64, h: f64, gx: f64, gy: f64) -> (usize, usize) {
    let m = margin.max(0.0);
    (fit_count(sh - 2.0 * m, h, gy), fit_count(sw - 2.0 * m, w, gx))
}

/// The cells of a `rows` × `cols` grid of items `w` × `h` with gaps `gx`
/// between columns and `gy` between rows, in reading order.
fn layout(w: f64, h: f64, gx: f64, gy: f64, rows: usize, cols: usize, alt: Alternate) -> Vec<Cell> {
    (0..rows)
        .flat_map(|row| (0..cols).map(move |col| (row, col)))
        .map(|(row, col)| Cell {
            row,
            col,
            dx: col as f64 * (w + gx),
            dy: row as f64 * (h + gy),
            turned: match alt {
                Alternate::None => false,
                Alternate::Columns => col % 2 == 1,
                Alternate::Rows => row % 2 == 1,
            },
        })
        .collect()
}

/// A whole count from one to [`MAX_CELLS`].
fn the_count(value: Option<Number>, name: &str, id: &str) -> Result<usize, EngineError> {
    match value {
        None => Ok(1),
        Some(number) => {
            let number = number.0;
            if !number.is_finite() || number.fract() != 0.0 || number < 1.0 || number > MAX_CELLS as f64 {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("`{name}` is a whole number from 1 to {MAX_CELLS}"),
                });
            }
            Ok(number as usize)
        }
    }
}

commands! {
    /// **Step and Repeat** a path into a grid of copies, or to fill a
    /// sheet.
    ///
    /// The grid is `rows` by `columns`, the first cell being the path
    /// itself, with `gap` between neighbours' bounds (`gap_x` across,
    /// `gap_y` down, each defaulting to `gap`).
    ///
    /// With `fill`, the path is moved to the top-left corner of `sheet`
    /// plus `margin` and the grid becomes as many cells as fit there.
    ///
    /// With `rotate`, every other column or every other row is turned a
    /// half turn about the centre of its cell.
    vector.path.step.repeat {
        area: "vector",
        layer: "vector",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Path", "Step and Repeat"),
        params: {
            /// The path to repeat.
            path: NodeRef,
            /// How many rows, the first cell being the path itself. One
            /// when it is not said; ignored with `fill`.
            rows: Option<Number>,
            /// How many columns, the first cell being the path itself. One
            /// when it is not said; ignored with `fill`.
            columns: Option<Number>,
            /// Fill the sheet: rows and columns are as many as fit,
            /// ignoring `rows` and `columns`.
            fill: Option<Bool>,
            /// The room to fill: `{x, y, width, height}`. Needed when
            /// filling, and refused without `fill`.
            sheet: Option<Json>,
            /// The margin inside the sheet on every side, with `fill`
            /// only. Zero by default; not negative.
            margin: Option<Number>,
            /// The gap between neighbours' bounds, both axes. Zero by
            /// default; a negative gap overlaps neighbours.
            gap: Option<Number>,
            /// The gap between columns; `gap` when it is not said.
            gap_x: Option<Number>,
            /// The gap between rows; `gap` when it is not said.
            gap_y: Option<Number>,
            /// The half turn: `none` (the default), `columns` or `rows`.
            rotate: Option<Text>,
        },
        run: {
            let id = "vector.path.step.repeat".to_string();
            let path = self.path.0;
            let fill = self.fill.is_some_and(|fill| fill.0);
            let alt = match &self.rotate {
                Some(rotate) => {
                    let rotate = rotate.0.trim().to_ascii_lowercase();
                    match rotate.as_str() {
                        "none" => Alternate::None,
                        "columns" => Alternate::Columns,
                        "rows" => Alternate::Rows,
                        _ => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!(
                                    "`{rotate}` is not a rotation: the rotations are none, columns, rows"
                                ),
                            });
                        }
                    }
                }
                None => Alternate::None,
            };
            let rows = the_count(self.rows, "rows", &id)?;
            let columns = the_count(self.columns, "columns", &id)?;
            let gap = self.gap.map_or(0.0, |gap| gap.0);
            let gx = self.gap_x.map_or(gap, |gap| gap.0);
            let gy = self.gap_y.map_or(gap, |gap| gap.0);
            if !gap.is_finite() || !gx.is_finite() || !gy.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the gap is a finite number".to_string(),
                });
            }
            if !fill && self.sheet.is_some() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a sheet is only used when filling".to_string(),
                });
            }
            if !fill && self.margin.is_some() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a margin is only used when filling".to_string(),
                });
            }
            let margin = self.margin.map_or(0.0, |margin| margin.0);
            if fill && (!margin.is_finite() || margin < 0.0) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the margin of a sheet is zero or more".to_string(),
                });
            }
            let sheet = if fill {
                let Some(value) = &self.sheet else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "filling needs a sheet: give its x, y, width and height".to_string(),
                    });
                };
                let number = |name: &str| {
                    value
                        .get(name)
                        .and_then(|value| value.as_f64())
                        .filter(|value| value.is_finite())
                };
                let (Some(x), Some(y), Some(width), Some(height)) =
                    (number("x"), number("y"), number("width"), number("height"))
                else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the sheet says where it is and how big: x, y, width and height"
                            .to_string(),
                    });
                };
                if width <= 0.0 || height <= 0.0 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the sheet needs a positive width and height".to_string(),
                    });
                }
                Some((x, y, width, height))
            } else {
                None
            };
            let vector = crate::vector_of(session, path)?;
            let placed = vector.placed();
            let bounds = geom::bounds(&placed);
            let (w, h) = (bounds.w, bounds.h);
            if !(w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the path has no area to repeat".to_string(),
                });
            }
            if w + gx <= EPS || h + gy <= EPS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a negative gap must be smaller than the width or height it is between"
                        .to_string(),
                });
            }
            let (rows, columns, origin) = match sheet {
                Some((sx, sy, sw, sh)) => {
                    let (rows, columns) = fill_counts(sw, sh, margin, w, h, gx, gy);
                    if rows == 0 || columns == 0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the path does not fit the sheet".to_string(),
                        });
                    }
                    (rows, columns, (sx + margin - bounds.x, sy + margin - bounds.y))
                }
                None => (rows, columns, (0.0, 0.0)),
            };
            if rows.saturating_mul(columns) > MAX_CELLS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("more than {MAX_CELLS} copies"),
                });
            }
            let cells = layout(w, h, gx, gy, rows, columns, alt);
            let node = session.document().node(path).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{path}`"),
            })?;
            let base_name = node.name.clone();
            let moved = origin.0 != 0.0 || origin.1 != 0.0;
            if moved {
                let mut original = vector.clone();
                original.transform = original.transform.then(&geom::Matrix::translate(origin.0, origin.1));
                crate::write_back(session, path, &original)?;
            }
            let centre = Point::new(bounds.x + w / 2.0, bounds.y + h / 2.0);
            let mut copies: Vec<u64> = Vec::with_capacity(cells.len().saturating_sub(1));
            for cell in &cells {
                if cell.row == 0 && cell.col == 0 {
                    continue;
                }
                let at = geom::Matrix::translate(origin.0 + cell.dx, origin.1 + cell.dy);
                let move_by = if cell.turned {
                    let about = Point::new(centre.x + origin.0 + cell.dx, centre.y + origin.1 + cell.dy);
                    at.then(&geom::Matrix::rotate_about(about, std::f64::consts::PI))
                } else {
                    at
                };
                let copy = crate::a_copy(
                    session,
                    &vector,
                    move_by,
                    format!("{base_name} step {}-{}", cell.col, cell.row),
                )?;
                copies.push(copy);
            }
            let count = cells.len();
            let changed = count > 1 || moved;
            let mut ids = Vec::with_capacity(count);
            ids.push(path);
            ids.extend(&copies);
            Ok(Outcome::changed(format!(
                "{count} cell(s) of the path: {rows} by {columns}"
            ))
            .changed_if(changed)
            .with_data(json!({
                "path": path,
                "ids": ids,
                "rows": rows,
                "columns": columns,
                "count": count,
            })))
        }
    }
}
