//! The **envelope**: a shape bent through a mesh, and the mesh does the
//! bending.
//!
//! A **mesh** is a grid of points, and the grid's points are where the
//! thing that is bent is *mapped*: the shape's box is divided into the
//! grid, and every point of the shape is moved to where the grid says
//! its place is.
//!
//! # The mesh is built on the spot
//!
//! The envelope's mesh is **derived** from the shape: a grid of three
//! rows and three columns over the shape's own box, and the **middle**
//! row of it is pulled **up** by the amount the caller says. The grid's
//! corners are the box's corners, and the grid's middle is the pull.
//!
//! So the mesh is not stored: it is worked out every time the shape is
//! bent, and the shape's own points are the only thing that changes.
//!
//! # The rules
//!
//! - A shape with **no place** is refused: there is nothing to bend.
//! - A shape that is **not a path** is refused.
//! - A pull that is **not a number** is refused.
//!
//! # What the port found
//!
//! - **The upstream's envelope is a mesh of its own**: it has rows and
//!   columns of control points, the caller drags them, and the shape is
//!   bent through them. Here the grid is three by three, and the pull
//!   is the one thing the caller says.
//! - **The upstream may bend in several ways**: a bulge, a twist, a
//!   taper. Here the shape is **pulled** through the middle of its own
//!   box, and the grid of three rows and three columns does the
//!   bending.
//!
//! # What it does not do
//!
//! - **There is no grid the caller drags**: the mesh is built on the
//!   spot.
//! - **There is one bend**: the middle is pulled up, and nothing else
//!   is bent.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Path, Point, Rect, Segment};

/// The **rows** and **columns** of the envelope's mesh: three by three.
///
/// The corners, the middle of each side, and the middle of it all: a
/// grid of three by three is the smallest grid that has a middle.
const MESH_ROWS: usize = 3;
const MESH_COLS: usize = 3;

/// The **grid** of the envelope: the points of the mesh, over the
/// shape's box.
///
/// The middle row is pulled **up** by `pull`, and the rest of the grid
/// is the box's own corners.
fn mesh_of(at: &Rect, pull: f64) -> Vec<Vec<Point>> {
    let mut grid = Vec::with_capacity(MESH_ROWS);
    for row in 0..MESH_ROWS {
        let mut line = Vec::with_capacity(MESH_COLS);
        let down = row as f64 / (MESH_ROWS - 1) as f64;
        for col in 0..MESH_COLS {
            let across = col as f64 / (MESH_COLS - 1) as f64;
            let mut point = Point::new(at.x + at.w * across, at.y + at.h * down);
            // The **middle row** is pulled up.
            if row == 1 {
                point.y += pull;
            }
            line.push(point);
        }
        grid.push(line);
    }
    grid
}

/// The **point** of the grid at a place: the four points around it,
/// mixed.
///
/// The place is given in the grid's own **coordinates**: `across` and
/// `down`, each from zero to one.
fn point_of(grid: &[Vec<Point>], across: f64, down: f64) -> Point {
    let cell_x = (across * (MESH_COLS - 1) as f64).clamp(0.0, (MESH_COLS - 1) as f64);
    let cell_y = (down * (MESH_ROWS - 1) as f64).clamp(0.0, (MESH_ROWS - 1) as f64);
    let col = (cell_x.floor() as usize).min(MESH_COLS - 2);
    let row = (cell_y.floor() as usize).min(MESH_ROWS - 2);
    let fx = cell_x - col as f64;
    let fy = cell_y - row as f64;
    let top = mix(grid[row][col], grid[row][col + 1], fx);
    let bottom = mix(grid[row + 1][col], grid[row + 1][col + 1], fx);
    mix(top, bottom, fy)
}

/// Two points mixed: the first one, and the second one at `amount`.
fn mix(one: Point, other: Point, amount: f64) -> Point {
    let amount = amount.clamp(0.0, 1.0);
    Point::new(one.x + (other.x - one.x) * amount, one.y + (other.y - one.y) * amount)
}

/// The **bent** path: every point of it moved through the mesh.
fn bent(path: &Path, at: &Rect, pull: f64) -> Path {
    let grid = mesh_of(at, pull);
    let move_point = |point: Point| -> Point {
        let across = ((point.x - at.x) / at.w).clamp(0.0, 1.0);
        let down = ((point.y - at.y) / at.h).clamp(0.0, 1.0);
        point_of(&grid, across, down)
    };
    let mut bent = path.clone();
    for subpath in &mut bent.subpaths {
        subpath.start = move_point(subpath.start);
        for segment in &mut subpath.segments {
            match segment {
                Segment::Line { to } => *to = move_point(*to),
                Segment::Cubic { c1, c2, to } => {
                    *c1 = move_point(*c1);
                    *c2 = move_point(*c2);
                    *to = move_point(*to);
                }
            }
        }
    }
    bent
}

commands! {
    /// **Bend** a shape through an envelope.
    ///
    /// The shape's box is divided into a **mesh** of three rows and
    /// three columns, and the **middle** of that mesh is pulled up by
    /// the amount the caller says. Every point of the shape is moved to
    /// where the mesh says its place is, and the shape's own geometry
    /// is what changes.
    ///
    /// A shape with **no place** is refused, and so is a shape that is
    /// not a path.
    vector.transform.envelope {
        area: "vector",
        layer: "vector",
        icon: "mesh",
        mutates,
        undoable,
        menu: ("Path", "Envelope"),
        params: {
            /// The shape that is bent.
            path: NodeRef,
            /// How far the middle of the shape is pulled up: in the
            /// world's units. The tree's own is a quarter of the shape's
            /// height.
            pull: Option<Number>,
        },
        run: {
            let id = "vector.transform.envelope".to_string();
            let document = session.document();
            let Some(node) = document.node(self.path.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}`", self.path.0),
                });
            };
            let Some(at) = node.rect else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the shape `{}` has no place, and a bend needs one", self.path.0),
                });
            };
            let Ok(mut vector) = crate::vector_of(session, self.path.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{}` is not a path", self.path.0),
                });
            };
            // The **pull**: the caller's, or a quarter of the shape's
            // own height.
            let pull = match self.pull {
                Some(pull) => {
                    let value = pull.0;
                    if !value.is_finite() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the pull is a number, not {value}"),
                        });
                    }
                    value
                }
                None => at.h / 4.0,
            };
            // The **bend**: the path's own points, moved through the
            // mesh.
            let bent = bent(&vector.path, &at, pull);
            let rect = crate::geom::bounds(&bent);
            vector.path = bent;
            crate::write_back(session, self.path.0, &vector)?;
            // The place of the shape is the place of the bent shape.
            session.document_mut()?.node_mut(self.path.0).map(|node| node.rect = Some(rect)).ok_or_else(
                || EngineError::Failed {
                    id: id.clone(),
                    message: format!("the shape `{}` is not there", self.path.0),
                },
            )?;
            Ok(Outcome::changed(format!("the shape `{}` is bent", self.path.0)).with_data(json!({
                "id": self.path.0,
                "pull": pull,
                "rows": MESH_ROWS,
                "cols": MESH_COLS,
            })))
        }
    }
}
