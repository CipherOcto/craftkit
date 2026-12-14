//! The **slices**: the document cut apart, and each slice on its own.
//!
//! A drawing that is too big for one sheet is **cut** into pieces, and
//! each piece is written out on its own. A piece is a **band**: a
//! horizontal slice of the drawing, and the cut is a straight line.
//!
//! # The cut
//!
//! The bands are the drawing's own box, divided into bands of the
//! **height** the caller says. The bands run from the **bottom** of the
//! drawing upwards — the world has its y up — and each one is written
//! out on its own.
//!
//! A path that does not reach a band is not in that band's file, and a
//! path that reaches it is **cut** to it: the file holds the part of the
//! path that is in the band, and not the whole path.
//!
//! # The rules
//!
//! - A drawing with **no path** is refused: there is nothing to cut.
//! - A height of **nothing** is refused: a band of no height is no band.
//! - More bands than the battery's **bound** is refused: a cut of a
//!   thousand pieces is not a cut.
//!
//! # What the port found
//!
//! - **The upstream's slices are named**: the caller says what the
//!   slices are and where they go, and the export writes each of them.
//!   Here the cut is a straight cut into bands, and the names are the
//!   numbers of the bands.
//! - **The upstream may write a slice in several formats.** Here a
//!   slice is written as an **SVG**, the tree's own drawing format.
//!
//! # What it does not do
//!
//! - **The cut is straight**: a band is a band, and a shape that is cut
//!   across is cut across.
//! - **The slices are not laid out**: each file holds its own band, and
//!   the files do not know about one another.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Document, EngineError, FormatValue, Outcome, Path, Point, Rect, Segment, SubPath, Text};

use crate::geom;

/// The **band** of the drawing: the rectangle a slice covers.
///
/// The band's rectangle is a **path**, because a path is what a cut is
/// made of: the paths of the drawing are cut against it.
pub fn band_path(band: &Rect) -> Path {
    let points = [
        Point::new(band.x, band.y),
        Point::new(band.x + band.w, band.y),
        Point::new(band.x + band.w, band.y + band.h),
        Point::new(band.x, band.y + band.h),
    ];
    let segments = vec![
        Segment::Line { to: points[1] },
        Segment::Line { to: points[2] },
        Segment::Line { to: points[3] },
        Segment::Line { to: points[0] },
    ];
    Path {
        subpaths: vec![SubPath { start: points[0], segments, closed: true }],
        rule: crate::FillRule::NonZero,
    }
}

/// The **box** of the drawing: the box of all its paths.
fn box_of(document: &Document) -> Option<Rect> {
    let mut box_ = Rect::new(0.0, 0.0, 0.0, 0.0);
    let mut any = false;
    for node in document.walk() {
        if node.kind != "vector.path" {
            continue;
        }
        let Ok(vector) = crate::VectorNode::from_json(&node.data) else { continue };
        let bounds = geom::bounds(&vector.placed());
        if !bounds.x.is_finite() || !bounds.w.is_finite() {
            continue;
        }
        if !any {
            box_ = bounds;
            any = true;
            continue;
        }
        let min_x = box_.x.min(bounds.x);
        let min_y = box_.y.min(bounds.y);
        let max_x = (box_.x + box_.w).max(bounds.x + bounds.w);
        let max_y = (box_.y + box_.h).max(bounds.y + bounds.h);
        box_ = Rect::new(min_x, min_y, max_x - min_x, max_y - min_y);
    }
    if any { Some(box_) } else { None }
}

/// The **bands** of a box: the cut, from the bottom upwards.
fn bands_of(box_: &Rect, height: f64) -> Vec<Rect> {
    let mut bands = Vec::new();
    let mut y = box_.y;
    while y < box_.y + box_.h {
        let band_height = height.min(box_.y + box_.h - y);
        bands.push(Rect::new(box_.x, y, box_.w, band_height));
        y += band_height;
    }
    bands
}

commands! {
    /// **Cut** the drawing into slices, and write each one out.
    ///
    /// The bands run from the **bottom** of the drawing upwards, and each
    /// one is written as an **SVG file** of its own. A path that reaches
    /// a band is cut to it, and a path that does not reach it is not in
    /// that file.
    ///
    /// A drawing with **no path** is refused, and so is a height of
    /// nothing and a cut of more slices than the battery's bound.
    vector.export.slices {
        area: "vector",
        layer: "vector",
        icon: "file",
        mutates,
        undoable,
        menu: ("File", "Slices"),
        params: {
            /// The folder the slices are written into.
            to: Text,
            /// How tall a slice is: in the world's units.
            height: craftkit_sdk::Number,
        },
        run: {
            let id = "vector.export.slices".to_string();
            let folder = self.to.0.clone();
            if folder.trim().is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the folder the slices are written into is empty".to_string(),
                });
            }
            let height = self.height.0;
            if !height.is_finite() || height <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a slice is taller than nothing, not {height}"),
                });
            }
            let document = session.document();
            // The **drawing**: a box to cut, and paths to cut.
            let Some(box_) = box_of(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the document holds no path to cut".to_string(),
                });
            };
            let bands = bands_of(&box_, height);
            if bands.len() > crate::MAX_SLICES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the cut makes {} slices, and the most a cut makes is {}",
                        bands.len(),
                        crate::MAX_SLICES
                    ),
                });
            }
            let path = std::path::Path::new(&folder);
            std::fs::create_dir_all(path).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the folder `{}` cannot be made: {error}", folder),
            })?;
            // The **slices**: each band written out on its own.
            let mut written = Vec::new();
            for (index, band) in bands.iter().enumerate() {
                let (file, paths) = crate::svgexport::the_svg_of(document, Some(band)).map_err(|error| {
                    EngineError::Failed {
                        id: id.clone(),
                        message: format!("the slice {} cannot be written: {error}", index + 1),
                    }
                })?;
                if paths == 0 {
                    continue;
                }
                let name = format!("slice-{}.svg", index + 1);
                let file_path = path.join(&name);
                std::fs::write(&file_path, file).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the slice `{}` cannot be written: {error}", file_path.display()),
                })?;
                written.push(json!({
                    "file": file_path.to_string_lossy(),
                    "paths": paths,
                    "band": { "x": band.x, "y": band.y, "w": band.w, "h": band.h },
                }));
            }
            if written.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the cut makes no slice with a path in it".to_string(),
                });
            }
            Ok(Outcome::changed(format!("the drawing is cut into {} slices", written.len()))
                .with_data(json!({ "folder": folder, "slices": written })))
        }
    }
}
