//! The **live paint** of a path: its **faces**, each with its own
//! fill.
//!
//! A path is not one shape but **several**: the contours of a path cut
//! it into **faces**, and each face may be painted on its own. A face
//! is a **region** of the path, and the region is **derived**: it is
//! worked out from the contours every time the path is drawn, and it is
//! not stored.
//!
//! # Which face
//!
//! A face is named by a **point**: the point is inside it, and the face
//! that holds the point is the face the command means. The point is
//! what the payload holds — the region is derived from it, and not the
//! other way round.
//!
//! # The rules
//!
//! - A **closed** contour bounds a face. A path with no closed contour
//!   has **no face**, and a point that is in no face is **refused**.
//! - The face under a point is the **innermost** contour that holds
//!   it, less the contours inside that one: the face is the region
//!   between them.
//! - Painting a face again **replaces** its fill, and a face may be
//!   **taken away** — and then the region is painted with the path's
//!   own fill again.
//! - A face's fill is the face's own: the path's fill is the path's,
//!   and the two are not the same thing.
//!
//! # What the port found
//!
//! - **The upstream's live paint is a group**: several paths are made
//!   into a Live Paint group, and it has **faces and edges** — the
//!   edges carry the strokes, and they are cut where the paths meet.
//!   Here a **path** has faces, and only the fills.
//! - **The upstream's faces are found by a drag** over the artwork, and
//!   it may erase them, split a stroke, or merge regions. Here a face
//!   is named by a **point**, and there is one command for painting it
//!   and one for taking it away.
//! - **The upstream keeps a fill row on every face**, so a face may
//!   carry several fills and a stroke. Here a face carries **one
//!   fill**.
//!
//! # What it does not do
//!
//! - **There are no edges**: the strokes are the path's, and they are
//!   not cut.
//! - **There is no group**: a path's faces are a path's own.
//! - **A face cannot be erased or merged**: it is painted, or taken
//!   away.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Fill, FormatValue, NodeRef, Number, Outcome, Path, Point, SubPath, Text};

use crate::geom;

/// How finely a contour is sampled when a point is tested against it.
const FLATNESS: f64 = 0.05;

/// A **face** of a path: the point that says which one it is, and the
/// fill that paints it.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// The **point** that says which face this is: it is inside the
    /// face.
    pub at: Point,
    /// The face's own fill.
    pub fill: Fill,
}

impl FormatValue for Face {
    fn to_json(&self) -> Json {
        json!({
            "at": self.at.to_json(),
            "fill": self.fill.to_json(),
        })
    }

    fn from_json(value: &Json) -> Result<Self, String> {
        let at = match value.get("at") {
            Some(at) if !at.is_null() => Point::from_json(at)?,
            _ => return Err("a face is named by a point".to_string()),
        };
        let fill = match value.get("fill") {
            Some(fill) if !fill.is_null() => Fill::from_json(fill)?,
            _ => return Err("a face has a fill".to_string()),
        };
        Ok(Face { at, fill })
    }
}

/// The **closed contours** of a path.
fn closed_of(path: &Path) -> Vec<SubPath> {
    path.subpaths.iter().filter(|subpath| subpath.closed).cloned().collect()
}

/// Whether a **point** is inside a contour.
fn holds(contour: &SubPath, point: Point) -> bool {
    crate::polygon_contains(&geom::flatten(contour, FLATNESS), point)
}

/// The **area** of a contour: how big the region it bounds is.
fn area_of(contour: &SubPath) -> f64 {
    geom::area(&Path { subpaths: vec![contour.clone()], rule: crate::FillRule::NonZero })
}

/// The **face** of a path that holds a point: the region under it.
///
/// The face is the **innermost** contour that holds the point, less the
/// contours inside that one: the region between them.
pub fn face_of(path: &Path, point: Point) -> Option<Path> {
    let contours = closed_of(path);
    if contours.is_empty() {
        return None;
    }
    // The contours that hold the point.
    let holding: Vec<&SubPath> = contours.iter().filter(|contour| holds(contour, point)).collect();
    if holding.is_empty() {
        return None;
    }
    // The **innermost** one: the smallest of them.
    let inner = holding
        .iter()
        .min_by(|one, other| area_of(one).partial_cmp(&area_of(other)).unwrap_or(std::cmp::Ordering::Equal))
        .copied()?;
    // The face: the contour, less the contours inside it.
    let mut face = Path { subpaths: vec![inner.clone()], rule: crate::FillRule::NonZero };
    for contour in &contours {
        if contour.start == inner.start && contour.segments.len() == inner.segments.len() {
            continue;
        }
        // A contour **inside** the inner one is a face of its own.
        if !holds(inner, contour.start) {
            continue;
        }
        let other = Path { subpaths: vec![contour.clone()], rule: crate::FillRule::NonZero };
        if let Ok(less) = geom::boolean(&face, &other, geom::BoolOp::Difference) {
            face = less;
        }
    }
    Some(face)
}

/// Whether two regions are the **same** face.
pub fn same_face(one: &Path, other: &Path) -> bool {
    let (one, other) = (geom::bounds(one), geom::bounds(other));
    let near = |left: f64, right: f64| (left - right).abs() < 0.001;
    near(one.x, other.x) && near(one.y, other.y) && near(one.w, other.w) && near(one.h, other.h)
}

/// The **point** a command names, and whether it is a place at all.
fn point_of(x: Number, y: Number, id: &str) -> Result<Point, EngineError> {
    let point = Point::new(x.0, y.0);
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a point says where the face is, across and down".to_string(),
        });
    }
    Ok(point)
}

commands! {
    /// **Paint** the face of a path that is under a point.
    ///
    /// The **point** is inside the face, and the face that holds it is
    /// the face that is painted. The face's **own** fill is the colour
    /// that is named: the path's fill is the path's, and the two are
    /// not the same thing.
    ///
    /// A point that is in **no face** is refused.
    vector.paint.live {
        area: "vector",
        layer: "vector",
        icon: "brush",
        mutates,
        undoable,
        menu: ("Path", "Live Paint"),
        params: {
            /// The path whose face is painted.
            path: NodeRef,
            /// The point inside the face, across.
            x: Number,
            /// The point inside the face, down.
            y: Number,
            /// The colour of the face, as `#rrggbb`.
            colour: Text,
        },
        run: {
            let id = "vector.paint.live".to_string();
            let point = point_of(self.x, self.y, &id)?;
            let colour = crate::parse_colour(&self.colour.0)?;
            let mut vector = crate::vector_of(session, self.path.0)?;
            let placed = vector.placed();
            let Some(region) = crate::livepaint::face_of(&placed, point) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no face under ({}, {})", point.x, point.y),
                });
            };
            // The face that is there is painted again: the faces of the
            // same region are **one** face.
            vector.faces.retain(|face| {
                match crate::livepaint::face_of(&placed, face.at) {
                    Some(other) => !crate::livepaint::same_face(&other, &region),
                    None => true,
                }
            });
            vector.faces.push(crate::livepaint::Face { at: point, fill: Fill::Solid(colour) });
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!("the face under ({}, {}) is painted", point.x, point.y))
                .with_data(json!({ "path": self.path.0, "at": { "x": point.x, "y": point.y } })))
        }
    }

    /// **Take away** the face of a path that is under a point.
    ///
    /// The region is painted with the path's **own** fill again, and
    /// the face is gone.
    ///
    /// A point that is in **no face** is refused.
    vector.paint.live.clear {
        area: "vector",
        layer: "vector",
        icon: "brush",
        mutates,
        undoable,
        menu: ("Path", "Live Paint"),
        params: {
            /// The path whose face is taken away.
            path: NodeRef,
            /// The point inside the face, across.
            x: Number,
            /// The point inside the face, down.
            y: Number,
        },
        run: {
            let id = "vector.paint.live.clear".to_string();
            let point = point_of(self.x, self.y, &id)?;
            let mut vector = crate::vector_of(session, self.path.0)?;
            let placed = vector.placed();
            let Some(region) = crate::livepaint::face_of(&placed, point) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no face under ({}, {})", point.x, point.y),
                });
            };
            let before = vector.faces.len();
            vector.faces.retain(|face| {
                match crate::livepaint::face_of(&placed, face.at) {
                    Some(other) => !crate::livepaint::same_face(&other, &region),
                    None => true,
                }
            });
            if vector.faces.len() == before {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the face under ({}, {}) is not painted", point.x, point.y),
                });
            }
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!("the face under ({}, {}) is taken away", point.x, point.y))
                .with_data(json!({ "path": self.path.0, "at": { "x": point.x, "y": point.y } })))
        }
    }

    /// **Read** the faces of a path, and what they are painted with.
    ///
    /// The reader beside the setter: the faces a path has, the point
    /// that names each one, and the area of the region it holds.
    vector.paint.live.read {
        area: "vector",
        layer: "vector",
        icon: "brush",
        params: {
            /// The path whose faces are read.
            path: NodeRef,
        },
        run: {
            let vector = crate::vector_of(session, self.path.0)?;
            let placed = vector.placed();
            let faces: Vec<Json> = vector
                .faces
                .iter()
                .map(|face| {
                    let region = crate::livepaint::face_of(&placed, face.at);
                    json!({
                        "at": { "x": face.at.x, "y": face.at.y },
                        "fill": face.fill.to_json(),
                        "area": region.as_ref().map(geom::area).unwrap_or(0.0),
                        "missing": region.is_none(),
                    })
                })
                .collect();
            Ok(Outcome::new(format!("the path `{}` has {} face(s)", self.path.0, faces.len()))
                .with_data(json!({ "path": self.path.0, "faces": faces })))
        }
    }
}
