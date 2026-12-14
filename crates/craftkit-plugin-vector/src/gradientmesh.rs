//! The **gradient mesh**: a gradient that is a node of its own.
//!
//! A gradient is **colours that change**. The tree's own gradients
//! change along a **line** or out from a **centre**, and that is the
//! shape they have. A **mesh** is the other shape: a grid of points,
//! each with a colour of its own, and the colour **between** the points
//! is mixed from the four that surround it.
//!
//! # The mesh is a node, and the gradient is derived
//!
//! The mesh is a node of its own — `vector.mesh` — and it holds a grid:
//! how many rows, how many columns, and the colour of each point. The
//! **positions** of the points are not held: they are the grid's own
//! positions inside the mesh's place, and the place is the node's.
//!
//! And the gradient is **derived**, never stored: the colour at a point
//! is mixed from the four points of the grid that surround it, and it is
//! mixed again every time the mesh is drawn. A mesh that stored its
//! colours between the points would be a second copy of the truth.
//!
//! # How it is painted
//!
//! The tree's canvas has no smooth shading: it draws a rectangle, a
//! path, a text and a picture, and every one of them is exact. So the
//! mesh is painted **cell by cell**, and a cell's colour is the mesh's
//! own colour at the cell's middle — mixed from the four points around
//! it, every time it is drawn. The mesh is therefore as smooth as the
//! grid it is made of, and the tree says so rather than pretending
//! otherwise.
//!
//! # The rules
//!
//! - A mesh with fewer than **two rows** or fewer than **two columns**
//!   is refused: a grid of one is not a grid.
//! - A **shape with no place** is refused: a mesh is somewhere.
//! - A shape whose fill is **one colour** gives a mesh of that colour:
//!   the mesh is the shape of the gradient and not its colours.
//! - A shape filled with a **gradient** gives a mesh whose points take
//!   the gradient's colour where they stand — the gradient is put down
//!   on the grid, and the grid is what is kept.
//!
//! # What the port found
//!
//! - **The upstream's mesh is a command over a selection**: it makes a
//!   mesh of four rows and four columns by default, it may add lines at
//!   a point, it may take the colours from an embedded picture, and it
//!   has an **appearance** — flat, centred or edged. Here the mesh is a
//!   node with a grid of colours, and the lines and the appearances are
//!   not here.
//! - **The upstream's mesh replaces the object it is made from**; here
//!   the mesh is a node of its own, beside the shape it was made from.
//!
//! # What it does not do
//!
//! - **There is no line**: a mesh's rows and columns are its grid and
//!   nothing else.
//! - **There is no appearance**: the mesh is what its points say.
//! - **The mesh does not take the colours of a picture.**

use craftkit_derive::NodeKind;
use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    BlendMode, Canvas, Colour, Document, EngineError, Fill, FormatValue, Gradient, GradientGeometry, Node,
    NodeRef, Number, Outcome, Point, Rect, Text,
};

/// The **rows** and **columns** a mesh has by default: the upstream's
/// own four by four.
const DEFAULT_ROWS: usize = 4;
const DEFAULT_COLS: usize = 4;

/// A **mesh**: a grid of points, each with a colour.
///
/// The points are **in order**: the first row first, and each row from
/// the left. The positions of the points are not held — they are the
/// grid's own, inside the mesh's place.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// How many rows the mesh has: at least two.
    pub rows: usize,
    /// How many columns the mesh has: at least two.
    pub cols: usize,
    /// The colour of each point, in order.
    pub colours: Vec<Colour>,
}

impl Mesh {
    /// The colour of the point at a row and a column.
    pub fn colour_at(&self, row: usize, col: usize) -> Colour {
        let index = row * self.cols + col;
        self.colours.get(index).copied().unwrap_or(Colour::NONE)
    }

    /// The colour **between** the points: the four points that surround
    /// a place, mixed.
    ///
    /// The place is given in the mesh's own **grid**: `across` from zero
    /// to one, and `down` from zero to one. The four points around it
    /// are mixed by how near each of them the place is, and the sum of
    /// those weights is one.
    pub fn colour_between(&self, across: f64, down: f64) -> Colour {
        let cols = self.cols.max(2);
        let rows = self.rows.max(2);
        // The **cell** the place is in, and how far into it the place
        // is: two fractions, each from zero to one.
        let cell_x = (across * (cols - 1) as f64).clamp(0.0, (cols - 1) as f64);
        let cell_y = (down * (rows - 1) as f64).clamp(0.0, (rows - 1) as f64);
        let col = (cell_x.floor() as usize).min(cols - 2);
        let row = (cell_y.floor() as usize).min(rows - 2);
        let fx = cell_x - col as f64;
        let fy = cell_y - row as f64;
        // The **four** points, and how much each of them is worth.
        let top_left = self.colour_at(row, col);
        let top_right = self.colour_at(row, col + 1);
        let bottom_left = self.colour_at(row + 1, col);
        let bottom_right = self.colour_at(row + 1, col + 1);
        let top = mix(top_left, top_right, fx);
        let bottom = mix(bottom_left, bottom_right, fx);
        mix(top, bottom, fy)
    }

    /// The **cell** of the grid at a row and a column: the rectangle it
    /// covers, inside the mesh's place.
    pub fn cell_at(&self, at: &Rect, row: usize, col: usize) -> Rect {
        let rows = self.rows.max(1) as f64;
        let cols = self.cols.max(1) as f64;
        let x = at.x + at.w * col as f64 / cols;
        let y = at.y + at.h * (rows - 1.0 - row as f64) / rows;
        let w = at.w / cols;
        let h = at.h / rows;
        Rect::new(x, y, w, h)
    }
}

/// Two colours mixed: the first one, and the second one at `amount`.
fn mix(one: Colour, other: Colour, amount: f64) -> Colour {
    let amount = amount.clamp(0.0, 1.0);
    let mut channels = [0.0f32; 4];
    for (channel, value) in channels.iter_mut().enumerate() {
        let first = one.0[channel] as f64;
        let second = other.0[channel] as f64;
        *value = (first + (second - first) * amount) as f32;
    }
    Colour(channels)
}

impl FormatValue for Mesh {
    fn to_json(&self) -> Json {
        json!({
            "rows": self.rows,
            "cols": self.cols,
            "colours": self.colours.iter().map(|colour| colour.to_json()).collect::<Vec<_>>(),
        })
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let rows = value.get("rows").and_then(|rows| rows.as_u64()).unwrap_or(0) as usize;
        let cols = value.get("cols").and_then(|cols| cols.as_u64()).unwrap_or(0) as usize;
        let colours = match value.get("colours") {
            Some(colours) => colours
                .as_array()
                .ok_or_else(|| "a mesh's colours are not a list".to_string())?
                .iter()
                .map(Colour::from_json)
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        Ok(Mesh { rows, cols, colours })
    }
}

/// The kind of a **mesh**: a gradient that is a node of its own.
#[derive(NodeKind)]
#[node_kind(kind = "vector.mesh", label = "Mesh", layer = "vector", evaluates, place)]
pub struct VectorMeshKind;

impl VectorMeshKind {
    /// How a mesh is drawn: **cell by cell**, and a cell's colour is
    /// the mesh's own colour at the cell's middle.
    fn paint(node: &Node, _document: &Document, canvas: &mut dyn Canvas) {
        let Ok(mesh) = Mesh::from_json(&node.data) else { return };
        let Some(at) = node.rect else { return };
        if mesh.rows < 2 || mesh.cols < 2 {
            return;
        }
        for row in 0..mesh.rows - 1 {
            for col in 0..mesh.cols - 1 {
                // The colour at the **middle** of the cell: the four
                // points around it, mixed.
                let across = (col as f64 + 0.5) / (mesh.cols - 1) as f64;
                let down = (row as f64 + 0.5) / (mesh.rows - 1) as f64;
                let colour = mesh.colour_between(across, down);
                canvas.rect(mesh.cell_at(&at, row, col), Fill::Solid(colour), BlendMode::Normal);
            }
        }
    }

    /// Where a mesh **is**: the node's own place.
    fn place(node: &Node, _document: &Document) -> Option<Rect> {
        node.rect
    }

    /// Whether a point is inside a mesh: inside its place.
    fn hit(node: &Node, _document: &Document, point: Point) -> bool {
        node.rect.map(|at| at.contains(point)).unwrap_or(false)
    }

    /// What a mesh **means**: the grid it is made of.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let mesh = Mesh::from_json(&node.data).ok()?;
        Some(json!({
            "rows": mesh.rows,
            "cols": mesh.cols,
            "points": mesh.colours.len(),
        }))
    }
}

/// The **colour** a gradient has at a place, in the world.
///
/// The gradient's own geometry says where it starts and where it ends,
/// and the place is measured along that line — or out from its centre.
fn colour_of(gradient: &Gradient, at: Point) -> Colour {
    let t = match gradient.geometry {
        GradientGeometry::Linear { from, to } => {
            let dx = to.x - from.x;
            let dy = to.y - from.y;
            let length = (dx * dx + dy * dy).sqrt();
            if length <= f64::EPSILON {
                0.0
            } else {
                ((at.x - from.x) * dx + (at.y - from.y) * dy) / (length * length)
            }
        }
        GradientGeometry::Radial { centre, radius } => {
            if radius <= f64::EPSILON {
                0.0
            } else {
                ((at.x - centre.x).powi(2) + (at.y - centre.y).powi(2)).sqrt() / radius
            }
        }
    };
    gradient.colour_at_parameter(t.clamp(0.0, 1.0))
}

commands! {
    /// **Fill** a shape with a gradient mesh.
    ///
    /// The shape's fill is put down on a **grid**, and the grid is what
    /// is kept: the mesh is a node of its own, and the gradient it
    /// carries is mixed from its points every time it is drawn.
    ///
    /// A mesh with fewer than **two rows** or fewer than **two columns**
    /// is refused, and so is a shape with no place.
    vector.fill.gradientmesh {
        area: "vector",
        layer: "vector",
        icon: "mesh",
        mutates,
        undoable,
        menu: ("Fill", "Gradient Mesh"),
        params: {
            /// The shape the mesh is made from: a path.
            path: NodeRef,
            /// How many rows the mesh has: at least two, and the
            /// tree's own is four.
            rows: Option<Number>,
            /// How many columns the mesh has: at least two, and the
            /// tree's own is four.
            cols: Option<Number>,
            /// What to call the mesh.
            name: Option<Text>,
        },
        run: {
            let id = "vector.fill.gradientmesh".to_string();
            let bound = crate::MAX_MESH_ROWS;
            let rows = match self.rows {
                Some(rows) => {
                    let value = rows.0;
                    if !value.is_finite() || value < 2.0 || value > bound as f64 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the mesh has from two to {bound} rows, not {value}"),
                        });
                    }
                    value.round() as usize
                }
                None => DEFAULT_ROWS,
            };
            let cols = match self.cols {
                Some(cols) => {
                    let value = cols.0;
                    if !value.is_finite() || value < 2.0 || value > bound as f64 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the mesh has from two to {bound} columns, not {value}"),
                        });
                    }
                    value.round() as usize
                }
                None => DEFAULT_COLS,
            };
            // The **shape**: a path, and a place.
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
                    message: format!("the shape `{}` has no place, and a mesh needs one", self.path.0),
                });
            };
            let Ok(vector) = crate::VectorNode::from_json(&node.data) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{}` is not a path", self.path.0),
                });
            };
            // The **colours**: the shape's own fill, put down on the
            // grid. A gradient is put down where it stands; one colour
            // is put down everywhere.
            let mut colours = Vec::with_capacity(rows * cols);
            for row in 0..rows {
                for col in 0..cols {
                    let across = col as f64 / (cols - 1) as f64;
                    let down = row as f64 / (rows - 1) as f64;
                    let point = Point::new(
                        at.x + at.w * across,
                        at.y + at.h * (1.0 - down),
                    );
                    let colour = match &vector.fill {
                        Fill::Solid(colour) => *colour,
                        Fill::Gradient(gradient) => colour_of(gradient, point),
                    };
                    colours.push(colour);
                }
            }
            let mesh = Mesh { rows, cols, colours };
            let name = match &self.name {
                Some(name) => name.0.clone(),
                None => format!("mesh {}", self.path.0),
            };
            let id_node = session.document_mut()?.add_node_with(
                name,
                "vector.mesh",
                Some(at),
                mesh.to_json(),
            );
            Ok(Outcome::changed(format!("the shape `{}` is filled with a gradient mesh", self.path.0))
                .with_data(json!({
                    "id": id_node,
                    "rows": rows,
                    "cols": cols,
                    "points": rows * cols,
                })))
        }
    }
}
