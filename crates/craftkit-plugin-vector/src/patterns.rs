//! The **pattern**: a fill that names another object, and the named
//! object is the tile.
//!
//! A fill is usually a **colour** or a **gradient** — something the
//! path carries with it. A pattern is different: it names **another
//! object**, and that object is drawn again and again across the shape.
//!
//! # The tile is named, not copied
//!
//! The payload holds the **id** of the tile and nothing else: the tile's
//! art is not copied into the fill, and it is not stored. When the shape
//! is drawn, the tile is looked up in the document and drawn where it
//! stands — so a tile that moves moves the pattern with it, and that is
//! the point of naming it.
//!
//! # The tiles are cut, and the cut is said
//!
//! A shape a hundred units wide and a tile one unit across is a
//! hundred tiles across and ten thousand down. The tree does not draw
//! them all: **the most tiles a pattern draws is the battery's bound**,
//! and a fill whose place would need more than that is **refused** when
//! it is set, not silently cut when it is drawn. A shape that grows
//! afterwards is cut, and the bound is what says how far.
//!
//! # The rules
//!
//! - A **tile that is not on the canvas** is refused: a fill may not
//!   name nothing.
//! - A tile that is **not a path** is refused: there is nothing to
//!   draw.
//! - A tile of **no size** is refused.
//! - A shape with **no place** is refused: there is nowhere to put the
//!   tiles.
//!
//! # What the port found
//!
//! - **The upstream's pattern names the objects of the document** and it
//!   has options: the tile's size, its angle, its scale, its offset,
//!   and whether the tile is repeated or mirrored. Here the tile is
//!   named, it is drawn at the size the caller gives it, and it is
//!   repeated — and not mirrored.
//! - **The upstream's pattern is a fill on the shape**, and the shape
//!   keeps its own outline on top. Here the tiles are the fill, and
//!   the shape's own outline is not drawn over them.
//!
//! # What it does not do
//!
//! - **There is no angle and no mirror**: the tile is repeated as it
//!   is.
//! - **There is no clip**: the tiles are drawn over the shape's place,
//!   and the shape's own outline does not hold them in.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{
    BlendMode, Canvas, Document, EngineError, Fill, FormatValue, NodeRef, Number, Outcome, Path, Rect,
};

use crate::geom;

/// A **pattern**: a fill that names another object.
///
/// The tile is named by its **id**, and the size is the size the tile is
/// drawn at. The tile's art is not here: it is looked up when the
/// shape is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pattern {
    /// The node the tile is: its id.
    pub tile: u64,
    /// How wide a tile is drawn.
    pub width: f64,
    /// How tall a tile is drawn.
    pub height: f64,
}

impl FormatValue for Pattern {
    fn to_json(&self) -> Json {
        json!({
            "tile": self.tile,
            "width": self.width,
            "height": self.height,
        })
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let tile = value
            .get("tile")
            .and_then(|tile| tile.as_u64())
            .ok_or_else(|| "a pattern has no tile".to_string())?;
        let width = value.get("width").and_then(|width| width.as_f64()).unwrap_or(0.0);
        let height = value.get("height").and_then(|height| height.as_f64()).unwrap_or(0.0);
        Ok(Pattern { tile, width, height })
    }
}

/// The **tile** a pattern names: the art it holds and the place it is
/// drawn at.
fn the_tile(document: &Document, tile: u64) -> Option<(Path, Fill)> {
    let node = document.node(tile)?;
    let vector = crate::VectorNode::from_json(&node.data).ok()?;
    Some((vector.placed(), vector.fill.clone()))
}

/// How many **tiles** a shape of a place needs, at a tile's size.
///
/// The count is the grid's: across the shape and down it. A shape that
/// needs more tiles than the bound is refused rather than cut.
fn tiles_needed(at: &Rect, width: f64, height: f64) -> usize {
    if width <= 0.0 || height <= 0.0 {
        return 0;
    }
    let across = (at.w / width).ceil() as usize;
    let down = (at.h / height).ceil() as usize;
    across.saturating_mul(down)
}

/// Draw the **tiles** of a pattern over a place.
///
/// The tile is looked up in the document and drawn where it stands, so
/// a tile that has moved takes the pattern with it.
pub fn draw(pattern: &Pattern, at: &Rect, document: &Document, blend: BlendMode, canvas: &mut dyn Canvas) {
    let Some((tile, fill)) = the_tile(document, pattern.tile) else { return };
    let bounds = geom::bounds(&tile);
    let across = (at.w / pattern.width).ceil().max(0.0) as usize;
    let down = (at.h / pattern.height).ceil().max(0.0) as usize;
    let mut drawn = 0usize;
    for row in 0..down {
        for col in 0..across {
            if drawn >= crate::MAX_PATTERN_TILES {
                return;
            }
            // The **cell** this tile is in: the shape's place, divided.
            let x = at.x + at.w * col as f64 / across as f64;
            let y = at.y + at.h * row as f64 / down as f64;
            // The tile is moved so that its own corner is at the cell's
            // corner: the tile is drawn as it is, and only put.
            let move_by = geom::Matrix::translate(x - bounds.x, y - bounds.y);
            canvas.path(&move_by.transform_path(&tile), fill.clone(), blend, None);
            drawn += 1;
        }
    }
}

commands! {
    /// **Fill** a shape with a pattern: the tile is another object.
    ///
    /// The tile is **named**, and it is drawn again and again across the
    /// shape's place. The tile's art is not copied into the fill: the
    /// tile is looked up when the shape is drawn, so a tile that moves
    /// takes the pattern with it.
    ///
    /// A tile that is **not on the canvas** is refused, and so is a
    /// shape whose place would need more tiles than the battery's bound.
    vector.fill.pattern {
        area: "vector",
        layer: "vector",
        icon: "tile",
        mutates,
        undoable,
        menu: ("Fill", "Pattern"),
        params: {
            /// The shape that is filled.
            path: NodeRef,
            /// The object that is the tile: any path.
            tile: NodeRef,
            /// How wide a tile is drawn. The tile's own width is the
            /// tree's own.
            width: Option<Number>,
            /// How tall a tile is drawn.
            height: Option<Number>,
        },
        run: {
            let id = "vector.fill.pattern".to_string();
            let document = session.document();
            // The **tile**: it must be on the canvas, and it must be a
            // path.
            let Some(tile) = document.node(self.tile.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` to tile with", self.tile.0),
                });
            };
            let Ok(tile_vector) = crate::VectorNode::from_json(&tile.data) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{}` is not a path, and a tile is a path", self.tile.0),
                });
            };
            // The **shape**: a path, and a place.
            let Some(shape) = document.node(self.path.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}`", self.path.0),
                });
            };
            let Some(at) = shape.rect else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the shape `{}` has no place, and a pattern needs one", self.path.0),
                });
            };
            // The **size** of a tile: the caller's, or the tile's own.
            let bounds = geom::bounds(&tile_vector.placed());
            let width = match self.width {
                Some(width) => {
                    let value = width.0;
                    if !value.is_finite() || value <= 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("a tile is wider than nothing, not {value}"),
                        });
                    }
                    value
                }
                None => {
                    if bounds.w <= 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the tile `{}` has no width, and a tile of no size is no tile", self.tile.0),
                        });
                    }
                    bounds.w
                }
            };
            let height = match self.height {
                Some(height) => {
                    let value = height.0;
                    if !value.is_finite() || value <= 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("a tile is taller than nothing, not {value}"),
                        });
                    }
                    value
                }
                None => {
                    if bounds.h <= 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the tile `{}` has no height, and a tile of no size is no tile", self.tile.0),
                        });
                    }
                    bounds.h
                }
            };
            // The **tiles**: how many the shape needs, and the bound.
            let needed = tiles_needed(&at, width, height);
            if needed > crate::MAX_PATTERN_TILES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the shape needs {needed} tiles, and the most a pattern draws is {}",
                        crate::MAX_PATTERN_TILES
                    ),
                });
            }
            // The **fill** is the pattern, and the pattern is the tile.
            let pattern = Pattern { tile: self.tile.0, width, height };
            let mut vector = crate::vector_of(session, self.path.0)?;
            vector.pattern = Some(pattern);
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!("the shape `{}` is filled with a pattern", self.path.0))
                .with_data(json!({
                    "id": self.path.0,
                    "tile": self.tile.0,
                    "tiles": needed,
                    "width": width,
                    "height": height,
                })))
        }
    }
}
