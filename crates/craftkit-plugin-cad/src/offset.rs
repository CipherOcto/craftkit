//! The **offset** of a curve: the same curve, the requested distance
//! away.
//!
//! An offset is a **new** entity: the one it was made from is not
//! touched, and the offset stands beside it in the same block, on the
//! same layer.
//!
//! # The rules
//!
//! - **The offset is the requested distance.** Every point of the
//!   offset is exactly that far from the curve it was made from: a
//!   line is offset sideways, and a circle or an arc is offset
//!   outwards or inwards.
//! - **The offset goes towards a point.** The caller says which way
//!   the offset lies by naming a **point**, and the offset goes to
//!   that side of the curve. A point that is on the curve says
//!   nothing, and is refused.
//! - **A distance is a number above nothing.** A distance of nothing
//!   is not an offset, and a distance of less than nothing is worse.
//! - **An offset that would be smaller than nothing is refused.** A
//!   circle of a radius of five cannot be offset inwards by ten.
//!
//! # What the port found
//!
//! - **The upstream's offset takes the side as a point too.** It asks
//!   for the distance and the point the offset goes towards, and it
//!   offsets a line, a circle, an arc, an ellipse, a polyline, a
//!   spline, a ray and an infinite line. Here a line, a circle and an
//!   arc are the curves that can be offset exactly.
//! - **The upstream's polyline is joined with a mitre.** The mitre is
//!   where the two offset parts meet, and it is **farther** from the
//!   original than the distance asked for. Here a polyline is
//!   refused: the rule of this tree is that the offset *is* the
//!   requested distance, and a mitred corner is not that.
//! - **The upstream's ellipse is a polyline of the ellipse's own
//!   tessellation**, and its spline is offset the same way. Both are
//!   approximations, and this tree does not approximate.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

/// The **point** of a geometry, if it has one there.
fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    let value = geometry.get(key)?;
    let x = value.get("x")?.as_f64()?;
    let y = value.get("y")?.as_f64()?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// A **point**, read from the caller's JSON.
fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
    let x = value.get("x").and_then(|x| x.as_f64());
    let y = value.get("y").and_then(|y| y.as_f64());
    match (x, y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok((x, y)),
        _ => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a point in the world's units"),
        }),
    }
}

/// A point, written back.
fn written(x: f64, y: f64) -> Json {
    json!({ "x": x, "y": y })
}

/// The **distance** from a point to a centre.
fn away_from(center: (f64, f64), point: (f64, f64)) -> f64 {
    ((point.0 - center.0).powi(2) + (point.1 - center.1).powi(2)).sqrt()
}

/// The **geometry** of a curve, offset by a distance towards a point.
///
/// The answer is the geometry of the offset, or nothing when the curve
/// cannot be offset.
fn offset_of(
    kind: &str,
    geometry: &Json,
    distance: f64,
    towards: (f64, f64),
    id: &str,
) -> Result<Json, EngineError> {
    match kind {
        "cad.entity.line" => {
            let (Some(from), Some(to)) = (point_in(geometry, "from"), point_in(geometry, "to")) else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the line has no ends".to_string(),
                });
            };
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let length = (dx * dx + dy * dy).sqrt();
            if length <= f64::MIN_POSITIVE {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "a line of no length has no side".to_string(),
                });
            }
            // Which **side** the point is on: the cross of the line's
            // own direction with the way to the point.
            let across = dx * (towards.1 - from.1) - dy * (towards.0 - from.0);
            if across.abs() <= f64::MIN_POSITIVE {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the point is on the line and says which side nothing".to_string(),
                });
            }
            let sign = if across > 0.0 { 1.0 } else { -1.0 };
            // The **normal**: the line's own direction, turned a quarter
            // turn, and pointing at the point.
            let (nx, ny) = (sign * -dy / length, sign * dx / length);
            Ok(json!({
                "from": written(from.0 + nx * distance, from.1 + ny * distance),
                "to": written(to.0 + nx * distance, to.1 + ny * distance),
            }))
        }
        "cad.entity.circle" => {
            let Some(center) = point_in(geometry, "center") else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the circle has no centre".to_string(),
                });
            };
            let radius = geometry
                .get("radius")
                .and_then(|radius| radius.as_f64())
                .filter(|radius| radius.is_finite() && *radius > 0.0)
                .ok_or_else(|| EngineError::Failed {
                    id: id.to_string(),
                    message: "the circle has no radius".to_string(),
                })?;
            let new = new_radius(radius, away_from(center, towards), distance, id)?;
            Ok(json!({
                "center": written(center.0, center.1),
                "radius": new,
            }))
        }
        "cad.entity.arc" => {
            let Some(center) = point_in(geometry, "center") else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the arc has no centre".to_string(),
                });
            };
            let Some(radius) = crate::arcs::arc_radius(geometry) else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the arc has no radius".to_string(),
                });
            };
            let (Some(start), Some(end)) = (point_in(geometry, "start"), point_in(geometry, "end")) else {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: "the arc has no ends".to_string(),
                });
            };
            let new = new_radius(radius, away_from(center, towards), distance, id)?;
            // The **ends** of the arc keep their angles and take the new
            // radius: the arc is the same arc, further out.
            let first = (start.1 - center.1).atan2(start.0 - center.0);
            let last = (end.1 - center.1).atan2(end.0 - center.0);
            Ok(json!({
                "center": written(center.0, center.1),
                "radius": new,
                "start": written(center.0 + new * first.cos(), center.1 + new * first.sin()),
                "end": written(center.0 + new * last.cos(), center.1 + new * last.sin()),
            }))
        }
        other => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "this tree offsets a line, a circle or an arc, and not a `{other}`: the offset of the \
                 others would have to be approximated"
            ),
        }),
    }
}

/// The **radius** of an offset curve: the radius moved by the
/// distance, inwards or outwards.
fn new_radius(radius: f64, away: f64, distance: f64, id: &str) -> Result<f64, EngineError> {
    if (away - radius).abs() <= f64::MIN_POSITIVE {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the point is on the curve and says which side nothing".to_string(),
        });
    }
    let new = if away > radius { radius + distance } else { radius - distance };
    if new <= 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the offset of this curve would be smaller than nothing".to_string(),
        });
    }
    Ok(new)
}

commands! {
    /// **Offset** a curve by a distance.
    ///
    /// The offset is a **new** entity: it stands in the same block, on
    /// the same layer, and the curve it was made from is not touched.
    /// The offset goes **towards the point** the caller names, and it
    /// is exactly the distance asked for.
    cad.entity.offset {
        area: "cad",
        layer: "cad",
        icon: "copy",
        mutates,
        undoable,
        params: {
            /// The curve to offset.
            entity: NodeRef,
            /// How far the offset is: above nothing.
            distance: Number,
            /// The **point** the offset goes towards.
            towards: Json,
            /// What to call the offset. The curve's own name and
            /// `offset` when it is not said.
            name: Option<Text>,
        },
        run: {
            let id = "cad.entity.offset".to_string();
            let entity = self.entity.0;
            let node = crate::modify::the_entity(session, &id, entity)?;
            let kind = node.kind.clone();
            let source_name = node.name.clone();
            let Some(geometry) = node.data.get("geometry") else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the entity `{entity}` has no geometry"),
                });
            };
            let distance = self.distance.0;
            if !distance.is_finite() || distance <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: "a distance is a number above nothing".to_string(),
                });
            }
            let towards = point_of(&self.towards, &id, "the point the offset goes towards")?;
            let new = offset_of(&kind, geometry, distance, towards, &id)?;
            let block = crate::block_of(session.document(), entity).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the entity `{entity}` is in no block"),
            })?;
            // The **layer** of the curve: the offset is on it too.
            let layer = session
                .document()
                .relations_from(entity, Some(craftkit_sdk::layer::ON_LAYER))
                .first()
                .map(|relation| relation.to);
            let name = self.name.as_ref().map(|name| name.0.clone()).unwrap_or_else(|| {
                format!("{source_name} (offset)")
            });
            let made = crate::add_entity(session, block, &name, &kind, new, "cad.entity.offset")?;
            if let Some(layer) = layer {
                let label =
                    session.document().node(layer).map(|node| node.name.clone()).unwrap_or_default();
                session.document_mut()?.add_relation(craftkit_sdk::Relation::with_payload(
                    made,
                    layer,
                    craftkit_sdk::layer::ON_LAYER,
                    json!({ "layer": label }),
                ));
            }
            Ok(Outcome::changed(format!("offset the entity `{entity}`"))
                .with_data(json!({
                    "entity": made,
                    "source": entity,
                    "name": name,
                    "distance": distance,
                })))

        }
    }
}
