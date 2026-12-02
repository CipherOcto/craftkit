//! The **measure** of a path: how far apart two points are, how long the
//! boundary of a shape is, and how much room it takes.
//!
//! A **path** is a list of points in order — the tree's own word for it,
//! and `src/geometry.rs` is where the word is kept — and a path is
//! measured from the **caller's** points and not from an entity of the
//! drawing. The measures of an entity are in `src/measurements.rs`, and
//! the two give the **same answers**: the area of a path of points is the
//! area of the closed polyline of those points, the perimeter of a path
//! is the length of it, and the distance between two points is the
//! length of the line between them.
//!
//! # The rules
//!
//! - **A path closes when its last point is its first one again.** The
//!   closing vertex is dropped, and the boundary is closed by the edge
//!   that joins the last point to the first.
//! - **A perimeter is of a closed boundary, and an area is what a closed
//!   boundary encloses.** A path that does not close encloses nothing,
//!   and it is **refused** rather than answered with a zero: a zero is
//!   a number, and a number that means "this was not asked properly"
//!   is a lie.
//! - **The vertices of a path are different points**, and the boundary
//!   of an area does not **cross itself**. Both are refused by name.
//! - **A distance is between two points**, and two points that are the
//!   same point are not a distance.
//! - **Every number is derived.** It is worked out from the points every
//!   time it is asked for, and it is never stored.
//!
//! # What the port found
//!
//! - **The upstream measures a page of a PDF, and it measures it in a
//!   scale.** A page is in points, and the upstream carries a scale —
//!   a factor for x, a factor for y, a unit, a precision — so that a
//!   reading may be in millimetres. Here the drawing is already in the
//!   world's units, so a path is measured in them and there is no scale
//!   to carry: a scale would be a second unit system, and the tree has
//!   one.
//! - **The upstream closes an open polygon for the area**, and it does
//!   not say so: the vertices are closed by an edge the caller did not
//!   ask for. Here the caller says it — the path closes when its last
//!   point is its first one again — and a path that does not close is
//!   refused.
//! - **The upstream writes a measurement into the document** as an
//!   annotation, and reads it back. Here a measurement is **derived**:
//!   it is worked out from the points every time it is asked for, and
//!   it is never stored. What is stored would be a second copy of the
//!   geometry, and a second copy is a copy that can be wrong.
//! - **The upstream measures an open polyline's length** as a
//!   *perimeter*. Here a perimeter is of a closed boundary, and the
//!   length of an open path is the length of the path — the answer the
//!   tree gives for a polyline already.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Outcome};

use crate::geometry::{SAME, cross_of, point_of};
use crate::measurements::distance;
use crate::regions::signed_area;

/// How many points a path may hold.
///
/// The tree's own bound on a hostile list: a path is measured, and the
/// measure of a path of a million points is a million points of work.
const MAX_PATH_POINTS: usize = 2048;

/// An **edge** of a path's boundary: its two ends.
type Edge = ((f64, f64), (f64, f64));

/// How far a point may be from the origin.
///
/// The world's units are metres, and a point a billion metres away is a
/// number the tree can hold and not a place a drawing has.
const MAX_COORD: f64 = 1.0e9;

/// The **points** of a path, read from the caller's JSON.
fn path_points(value: &Json, id: &str) -> Result<Vec<(f64, f64)>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the points of a path are a list of points".to_string(),
        });
    };
    if list.len() > MAX_PATH_POINTS {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("a path holds at most {MAX_PATH_POINTS} points"),
        });
    }
    let mut held: Vec<(f64, f64)> = Vec::with_capacity(list.len());
    for one in list {
        let (x, y) = point_of(one, id, "a point of a path")?;
        if x.abs() > MAX_COORD || y.abs() > MAX_COORD {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("a point of a path is within {MAX_COORD} of the origin"),
            });
        }
        held.push((x, y));
    }
    Ok(held)
}

/// Whether two points are the **same** point.
fn same(one: (f64, f64), other: (f64, f64)) -> bool {
    (one.0 - other.0).abs() <= SAME && (one.1 - other.1).abs() <= SAME
}

/// The **loop** of a path: its points without the closing vertex, when
/// the path closes.
///
/// A path closes when its **last point is its first one again**: the
/// closing vertex is dropped, and the boundary is closed by the edge
/// that joins the last point to the first.
fn loop_of(points: &[(f64, f64)]) -> Option<Vec<(f64, f64)>> {
    if points.len() < 2 {
        return None;
    }
    let last = points.len() - 1;
    if !same(points[0], points[last]) {
        return None;
    }
    Some(points[..last].to_vec())
}

/// The **edges** of a closed path: its boundary, as pairs of points.
fn edges_of(loop_points: &[(f64, f64)]) -> Vec<Edge> {
    let count = loop_points.len();
    (0..count).map(|index| (loop_points[index], loop_points[(index + 1) % count])).collect()
}

/// The **perimeter** of a closed path: every edge of its boundary.
fn perimeter_of(edges: &[Edge]) -> f64 {
    edges.iter().map(|(from, to)| distance(*from, *to)).sum()
}

/// Whether the boundary of a closed path **crosses itself**.
///
/// Two edges that share a vertex are neighbours and not a crossing, so
/// the first and the last edge are left out of the pairs: they meet at
/// the vertex the path closes on.
fn crosses_itself(edges: &[Edge]) -> bool {
    let count = edges.len();
    for index in 0..count {
        for other in index + 2..count {
            if index == 0 && other + 1 == count {
                continue;
            }
            if cross_of(edges[index], edges[other]).is_some() {
                return true;
            }
        }
    }
    false
}

commands! {
    /// The **distance** between two points.
    cad.measure.path.distance {
        area: "cad",
        layer: "cad",
        icon: "ruler",
        params: {
            /// The points of the path: two of them.
            points: Json,
        },
        run: {
            let id = "cad.measure.path.distance".to_string();
            let points = path_points(&self.points, &id)?;
            if points.len() != 2 {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "a distance is between two points, and {} were given",
                        points.len()
                    ),
                });
            }
            let from = points[0];
            let to = points[1];
            if same(from, to) {
                return Err(EngineError::Failed {
                    id,
                    message: "the two points of a distance are two points".to_string(),
                });
            }
            let length = distance(from, to);
            Ok(Outcome::new(format!("the two points are {length} apart"))
                .with_data(json!({
                    "distance": length,
                    "dx": to.0 - from.0,
                    "dy": to.1 - from.1,
                })))

        }
    }

    /// The **perimeter** of a closed path.
    cad.measure.path.perimeter {
        area: "cad",
        layer: "cad",
        icon: "line",
        params: {
            /// The points of the path: the last one is the first one again.
            points: Json,
        },
        run: {
            let id = "cad.measure.path.perimeter".to_string();
            let points = path_points(&self.points, &id)?;
            let Some(loop_points) = loop_of(&points) else {
                return Err(EngineError::Failed {
                    id,
                    message: "a perimeter is of a closed boundary, and this path does not close"
                        .to_string(),
                });
            };
            let edges = edges_of(&loop_points);
            for (from, to) in &edges {
                if same(*from, *to) {
                    return Err(EngineError::Failed {
                        id,
                        message: "the vertices of a path are different points".to_string(),
                    });
                }
            }
            let perimeter = perimeter_of(&edges);
            Ok(Outcome::new(format!("the path's perimeter is {perimeter}"))
                .with_data(json!({ "perimeter": perimeter })))

        }
    }

    /// The **area** a closed path encloses.
    cad.measure.path.area {
        area: "cad",
        layer: "cad",
        icon: "polygon",
        params: {
            /// The points of the path: the last one is the first one again.
            points: Json,
        },
        run: {
            let id = "cad.measure.path.area".to_string();
            let points = path_points(&self.points, &id)?;
            let Some(loop_points) = loop_of(&points) else {
                return Err(EngineError::Failed {
                    id,
                    message: "a path that does not close encloses nothing".to_string(),
                });
            };
            if loop_points.len() < 3 {
                return Err(EngineError::Failed {
                    id,
                    message: "an area is a boundary, and fewer than three points enclose nothing"
                        .to_string(),
                });
            }
            let edges = edges_of(&loop_points);
            for (from, to) in &edges {
                if same(*from, *to) {
                    return Err(EngineError::Failed {
                        id,
                        message: "the vertices of a path are different points".to_string(),
                    });
                }
            }
            if crosses_itself(&edges) {
                return Err(EngineError::Failed {
                    id,
                    message: "the boundary of a path does not cross itself".to_string(),
                });
            }
            let area = signed_area(&loop_points).abs();
            if area <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the path encloses nothing".to_string(),
                });
            }
            Ok(Outcome::new(format!("the path encloses {area}"))
                .with_data(json!({ "area": area })))

        }
    }
}
