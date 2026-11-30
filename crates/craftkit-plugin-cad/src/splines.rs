//! The **spline**: a drawn entity with its own geometry.
//!
//! A **spline** is a list of **control points**, and the curve runs
//! through every one of them: each point is a **knot**, and the curve
//! leaves it in the direction of its neighbours.
//!
//! # What the port found
//!
//! - **The upstream's spline is a NURBS** — knots, weights and a degree
//!   — **and this tree's is not.** The house rule is that the tree's
//!   own rules win: a curve that passes through the points it is given
//!   is a curve the tree can draw, hit and measure, and a NURBS with
//!   weights is a curve the tree would have to carry a whole model
//!   for. The difference is written down here rather than hidden.
//! - **The curve is a chain of cubic segments.** Every pair of
//!   neighbouring points is one segment, and the tangent at a point is
//!   half of the way from the point before it to the point after it —
//!   so the curve arrives at a knot and leaves it in one direction.
//! - **The file's knots and weights are not read**, and the file's own
//!   degree is not written: the **control points** are what crosses
//!   the file, and the curve is worked out from them on both sides.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// How many points a **segment** of a spline is drawn with.
const SPLINE_SEGMENTS: usize = 16;

/// The **points** of a spline: the points of the curve.
///
/// The curve runs through every control point, and the points of the
/// curve are worked out from the tangents at the knots.
pub(crate) fn spline_points(geometry: &Json) -> Vec<(f64, f64)> {
    let Some(list) = geometry.get("control").and_then(|control| control.as_array()) else {
        return Vec::new();
    };
    let control: Vec<(f64, f64)> = list
        .iter()
        .filter_map(|value| {
            let x = value.get("x").and_then(|x| x.as_f64())?;
            let y = value.get("y").and_then(|y| y.as_f64())?;
            (x.is_finite() && y.is_finite()).then_some((x, y))
        })
        .collect();
    if control.len() < 2 {
        return control;
    }
    // The **tangent** at every knot: it says which way the curve goes
    // there. At the ends it is half of the way to the next one.
    let tangents: Vec<(f64, f64)> = control
        .iter()
        .enumerate()
        .map(|(index, _)| {
            let (before, after) = match index {
                0 => (control[0], control[1]),
                _ if index + 1 == control.len() => (control[index - 1], control[index]),
                _ => (control[index - 1], control[index + 1]),
            };
            ((after.0 - before.0) / 2.0, (after.1 - before.1) / 2.0)
        })
        .collect();
    let mut points = Vec::with_capacity((control.len() - 1) * SPLINE_SEGMENTS + 1);
    for index in 0..control.len() - 1 {
        let start = control[index];
        let end = control[index + 1];
        // The **controls** of the cubic: a third of the tangent, at
        // each end.
        let one = (start.0 + tangents[index].0 / 3.0, start.1 + tangents[index].1 / 3.0);
        let two = (end.0 - tangents[index + 1].0 / 3.0, end.1 - tangents[index + 1].1 / 3.0);
        for step in 0..SPLINE_SEGMENTS {
            points.push(cubic_at(start, one, two, end, step as f64 / SPLINE_SEGMENTS as f64));
        }
    }
    points.push(control[control.len() - 1]);
    points
}

/// The point of a **cubic** at a place along it.
fn cubic_at(start: (f64, f64), one: (f64, f64), two: (f64, f64), end: (f64, f64), at: f64) -> (f64, f64) {
    let rest = 1.0 - at;
    let (first, second, third, fourth) =
        (rest * rest * rest, 3.0 * rest * rest * at, 3.0 * rest * at * at, at * at * at);
    (
        first * start.0 + second * one.0 + third * two.0 + fourth * end.0,
        first * start.1 + second * one.1 + third * two.1 + fourth * end.1,
    )
}

/// The **point** a value is.
fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
    let x = value.get("x").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
    let y = value.get("y").and_then(|y| y.as_f64()).unwrap_or(f64::NAN);
    if !x.is_finite() || !y.is_finite() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a point in the world's units"),
        });
    }
    Ok((x, y))
}

commands! {
    /// Put a **spline** in a block.
    ///
    /// The spline's geometry is its **control points**: the curve runs
    /// through every one of them, and a set of points that is not a
    /// set of points is refused.
    cad.entity.spline.add {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The block it goes in.
            block: NodeRef,
            /// What to call it.
            name: Text,
            /// Its **control points**: `[{ "x": …, "y": … }, …]`.
            control: Json,
        },
        run: {
            let id = "cad.entity.spline.add".to_string();
            let Some(list) = self.control.as_array() else {
                return Err(EngineError::Failed {
                    id,
                    message: "the control points of a spline are a list of points".to_string(),
                });
            };
            let mut control = Vec::with_capacity(list.len());
            for value in list {
                let (x, y) = point_of(value, &id, "a control point of a spline")?;
                control.push(json!({ "x": x, "y": y }));
            }
            if control.len() < 2 {
                return Err(EngineError::Failed {
                    id,
                    message: "a spline is made of points, and this one is made of none".to_string(),
                });
            }
            let geometry = json!({ "control": control });
            let entity = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.entity.spline",
                geometry,
                "cad.entity.spline.add",
            )?;
            Ok(Outcome::changed(format!("added the spline `{}`", self.name.0))
                .with_data(json!({ "id": entity, "name": self.name.0 })))

        }
    }
}
