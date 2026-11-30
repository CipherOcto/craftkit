//! The **polygon**: a closed shape with an arbitrary number of sides.
//!
//! A polygon is either **its vertices**, or the **facts** a regular
//! polygon is made of — the number of its sides, its center and its
//! radius — and the vertices are worked out from the facts when they
//! are there. A derived value is derived and is not stored twice.
//!
//! # What the port found
//!
//! - **The upstream's polygon is two things**: a regular polygon —
//!   sides, a center and a radius, with a flag for whether the circle
//!   goes through its vertices or through the middle of its sides — and
//!   a polygon made of an edge. Here the polygon is **its vertices**,
//!   and the regular one is the vertices worked out from the facts.
//! - **A polygon closes.** Its last side joins its last vertex to its
//!   first, and there is no flag for it: a shape with a gap in it is
//!   not a polygon, and the polyline is the thing that has the flag.
//! - **Too few points is not a polygon.** A polygon of two sides is a
//!   line, and a line is the line's own kind.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Text};

/// The **vertices** of a polygon.
///
/// The vertices are the points the polygon was given, or the points a
/// regular polygon's facts make.
pub(crate) fn polygon_points(geometry: &Json) -> Vec<(f64, f64)> {
    if let Some(list) = geometry.get("points").and_then(|points| points.as_array()) {
        return list
            .iter()
            .filter_map(|value| {
                let x = value.get("x").and_then(|x| x.as_f64())?;
                let y = value.get("y").and_then(|y| y.as_f64())?;
                (x.is_finite() && y.is_finite()).then_some((x, y))
            })
            .collect();
    }
    regular_points(geometry)
}

/// The **vertices** of a **regular** polygon.
///
/// The sides, the center and the radius make the polygon, and the
/// first vertex is at the angle that was given. When the circle goes
/// through the **middle of the sides**, the vertices are half a side
/// away from the angles.
fn regular_points(geometry: &Json) -> Vec<(f64, f64)> {
    let Some(sides) = geometry.get("sides").and_then(|sides| sides.as_u64()) else { return Vec::new() };
    let sides = sides as usize;
    if sides < 3 {
        return Vec::new();
    }
    let Some(center) = point_in(geometry, "center") else { return Vec::new() };
    let Some(radius) = geometry.get("radius").and_then(|radius| radius.as_f64()) else { return Vec::new() };
    if !radius.is_finite() || radius <= 0.0 {
        return Vec::new();
    }
    let angle = geometry.get("angle").and_then(|angle| angle.as_f64()).unwrap_or(0.0);
    if !angle.is_finite() {
        return Vec::new();
    }
    // The circle through the **middle of the sides** puts the vertices
    // half a side away from the angles.
    let inscribed = geometry.get("inscribed").and_then(|inscribed| inscribed.as_bool()).unwrap_or(false);
    let step = std::f64::consts::TAU / sides as f64;
    let first = if inscribed { angle } else { angle + step / 2.0 };
    (0..sides)
        .map(|index| {
            let at = first + step * index as f64;
            (center.0 + radius * at.cos(), center.1 + radius * at.sin())
        })
        .collect()
}

/// The **point** of a geometry, if it has one there.
fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    let value = geometry.get(key)?;
    let x = value.get("x").and_then(|x| x.as_f64())?;
    let y = value.get("y").and_then(|y| y.as_f64())?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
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
    /// Put a **polygon** in a block.
    ///
    /// The polygon is either its **vertices** — three of them at least
    /// — or the facts a regular polygon is made of: its number of
    /// sides, its center and its radius.
    cad.entity.polygon.add {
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
            /// Its **vertices**: `[{ "x": …, "y": … }, …]`. When they
            /// are not given, the polygon is a **regular** one.
            points: Option<Json>,
            /// How many sides a regular polygon has.
            sides: Option<Number>,
            /// The center of a regular polygon.
            center: Option<Json>,
            /// The radius of a regular polygon.
            radius: Option<Number>,
            /// Where the first vertex of a regular polygon is, in
            /// degrees.
            angle: Option<Number>,
            /// Whether the circle of a regular polygon goes through its
            /// **vertices** or through the middle of its sides.
            inscribed: Option<Bool>,
        },
        run: {
            let id = "cad.entity.polygon.add".to_string();
            let geometry = polygon_geometry(
                &id,
                self.points.as_ref(),
                self.sides,
                self.center.as_ref(),
                self.radius,
                self.angle,
                self.inscribed,
            )?;
            let entity = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.entity.polygon",
                geometry,
                "cad.entity.polygon.add",
            )?;
            Ok(Outcome::changed(format!("added the polygon `{}`", self.name.0))
                .with_data(json!({ "id": entity, "name": self.name.0 })))

        }
    }
}

/// The **geometry** of a polygon: its vertices, or its facts.
///
/// **Nothing is optional here but the truth.** A polygon that was given
/// its vertices keeps them, and a regular polygon keeps the facts it
/// was made of — the vertices of a regular polygon are worked out from
/// them every time they are wanted.
fn polygon_geometry(
    id: &str,
    points: Option<&Json>,
    sides: Option<Number>,
    center: Option<&Json>,
    radius: Option<Number>,
    angle: Option<Number>,
    inscribed: Option<Bool>,
) -> Result<Json, EngineError> {
    // The **vertices**, when they were given.
    if let Some(list) = points.and_then(|points| points.as_array())
        && !list.is_empty()
    {
        let mut vertices = Vec::with_capacity(list.len());
        for value in list {
            let (x, y) = point_of(value, id, "a vertex of a polygon")?;
            vertices.push(json!({ "x": x, "y": y }));
        }
        if vertices.len() < 3 {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a polygon is made of three sides at least, and this one is made of fewer"
                    .to_string(),
            });
        }
        return Ok(json!({ "points": vertices }));
    }
    // The **facts** of a regular polygon.
    let Some(sides) = sides else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a polygon is made of its vertices or of its sides, a center and a radius".to_string(),
        });
    };
    let sides = whole(sides, id, "the number of sides of a polygon")?;
    if sides < 3 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a polygon is made of three sides at least, and this one is made of fewer".to_string(),
        });
    }
    let Some(center) = center else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a regular polygon has a center".to_string(),
        });
    };
    let (x, y) = point_of(center, id, "the center of a polygon")?;
    let Some(radius) = radius else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a regular polygon has a radius".to_string(),
        });
    };
    let radius = whole(radius, id, "the radius of a polygon")?;
    if radius == 0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a polygon with a radius of nothing is a point".to_string(),
        });
    }
    let angle = match angle {
        None => 0,
        Some(angle) => whole(angle, id, "the angle of a polygon")?,
    };
    Ok(json!({
        "sides": sides,
        "center": { "x": x, "y": y },
        "radius": radius,
        "angle": angle,
        "inscribed": inscribed.map(|inscribed| inscribed.0).unwrap_or(false),
    }))
}

/// A number that is **whole**: the sides of a polygon are a count, and
/// the radius and the angle of one are not fractions.
fn whole(number: Number, id: &str, what: &str) -> Result<i64, EngineError> {
    let value = number.0;
    if !value.is_finite() || value.fract() != 0.0 {
        return Err(EngineError::Failed { id: id.to_string(), message: format!("{what} is a whole number") });
    }
    Ok(value as i64)
}
