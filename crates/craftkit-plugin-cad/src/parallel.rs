//! Whether two **lines** are parallel, and how far from it they are.
//!
//! Two lines are parallel when their directions are proportional. This
//! command answers how far off parallel they are and how far apart they
//! lie:
//!
//! - the **angle** between the two directions, in degrees from nothing
//!   to a right angle;
//! - the **offset**, how far the second line moves sideways over its
//!   own length — the length of its direction vector across the first
//!   line's direction;
//! - the **length** of the second line;
//! - the **distance** from the first line, extended both ways, to the
//!   second line's start and end;
//! - and the **tolerance** the offset is counted against.
//!
//! # What the port found
//!
//! - **A line far from the origin is parallel to its twin.** The
//!   coordinates themselves have rounding, so two lines drawn parallel
//!   at survey coordinates differ by a little without anyone having
//!   moved them. The default tolerance is that rounding — a small
//!   factor of the larger coordinate, grown over the second line's
//!   length and added to the second line's own rounding — and a
//!   tolerance the caller gives replaces it.
//! - **A tiny or a huge line is measured without underflow or
//!   overflow.** The cross product is taken plainly when it can be,
//!   and again from scaled vectors when one of the products would lose
//!   itself; the default tolerance is a ratio taken in whichever order
//!   stays finite; and a pair whose answer would not be a finite
//!   number is refused rather than reported as infinite.
//! - **A direction does not have a way round.** The second line may run
//!   either way and it is the same bearing: the angle is the angle
//!   between the two lines, from nothing to a right angle.
//! - **Upstream may pick a straight segment of a polyline.** This tree
//!   names the entity, and a line is the entity with one direction; a
//!   polyline's segment is picked by a front end, and the command
//!   refuses what is not a line by name.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

/// A **point** in the drawing's plane.
type Point = (f64, f64);

/// The **two ends** of a line.
type Ends = (Point, Point);

/// A **failure** of the command, naming it.
fn failed(id: &str, message: String) -> EngineError {
    EngineError::Failed { id: id.to_string(), message }
}

/// How far `w` reaches sideways from `u`'s direction: |u × w| / |u|.
///
/// The plain products keep an exact zero for proportional directions
/// and every offset they can hold; only when a product would overflow
/// or underflow from two nonzero factors is the measurement taken again
/// from scaled vectors, which cannot overflow on the way.
fn sideways(u: (f64, f64), w: (f64, f64), lu: f64) -> f64 {
    let lost = |a: f64, b: f64| {
        let product = a * b;
        !product.is_finite() || (a != 0.0 && b != 0.0 && product.abs() < f64::MIN_POSITIVE)
    };
    if !lost(u.0, w.1) && !lost(u.1, w.0) {
        let cross = u.0 * w.1 - u.1 * w.0;
        if cross.is_finite() {
            return cross.abs() / lu;
        }
    }
    let sw = w.0.abs().max(w.1.abs());
    if sw == 0.0 {
        return 0.0;
    }
    ((u.0 / lu) * (w.1 / sw) - (u.1 / lu) * (w.0 / sw)).abs() * sw
}

/// The **angle** between two directions, in degrees from nothing to a
/// right angle.
///
/// Both directions are scaled to their largest component first, so
/// neither line's length rounds the angle away; an offset of exactly
/// nothing is an angle of exactly nothing.
fn angle(u: (f64, f64), w: (f64, f64), offset: f64) -> f64 {
    if offset == 0.0 {
        return 0.0;
    }
    let unit = |v: (f64, f64)| {
        let largest = v.0.abs().max(v.1.abs());
        (v.0 / largest, v.1 / largest)
    };
    let (du, dw) = (unit(u), unit(w));
    let cross = (du.0 * dw.1 - du.1 * dw.0).abs();
    let dot = (du.0 * dw.0 + du.1 * dw.1).abs();
    cross.atan2(dot).to_degrees()
}

/// `k × num / den`, in whichever order keeps every step in a number's
/// range, so it is infinite only when the result itself is.
fn scaled(k: f64, num: f64, den: f64) -> f64 {
    [k * (num / den), k / den * num, k * num / den]
        .into_iter()
        .find(|value| value.is_finite())
        .unwrap_or(f64::INFINITY)
}

/// The **largest coordinate** of two points, at least one.
fn size(a: (f64, f64), b: (f64, f64)) -> f64 {
    [a.0.abs(), a.1.abs(), b.0.abs(), b.1.abs()].into_iter().fold(1.0, f64::max)
}

/// How parallel two **segments** are.
struct Report {
    parallel: bool,
    exact: bool,
    angle: f64,
    offset: f64,
    length: f64,
    start: f64,
    end: f64,
    tolerance: f64,
}

/// Compare the second segment with the first.
///
/// Nothing when either has no length, or the lines are too large to
/// measure, or one of the numbers would not be finite.
fn compare((a1, a2): Ends, (b1, b2): Ends, tolerance: Option<f64>) -> Option<Report> {
    let u = (a2.0 - a1.0, a2.1 - a1.1);
    let v = (b2.0 - b1.0, b2.1 - b1.1);
    let l1 = u.0.hypot(u.1);
    let l2 = v.0.hypot(v.1);
    if !(l1 > 0.0 && l2 > 0.0 && l1.is_finite() && l2.is_finite()) {
        return None;
    }
    let ds = (b1.0 - a1.0, b1.1 - a1.1);
    let de = (b2.0 - a1.0, b2.1 - a1.1);
    if !(ds.0.is_finite() && ds.1.is_finite() && de.0.is_finite() && de.1.is_finite()) {
        return None;
    }
    let offset = sideways(u, v, l1);
    // The rounding of the coordinates themselves: two lines drawn
    // parallel far from the origin differ by this much without anyone
    // having moved them. The first line's direction is only as exact as
    // its ends, and that error grows over the second line's length; the
    // second line's ends add their own.
    let noise = scaled(1e-12 * size(a1, a2), l2, l1).max(1e-12 * size(b1, b2));
    let tolerance = tolerance.unwrap_or(noise);
    let report = Report {
        parallel: offset <= tolerance,
        exact: offset == 0.0,
        angle: angle(u, v, offset),
        offset,
        length: l2,
        start: sideways(u, ds, l1),
        end: sideways(u, de, l1),
        tolerance,
    };
    // A length ratio or a distance past a number's range is refused
    // rather than reported as infinite.
    [report.offset, report.start, report.end, report.tolerance, report.angle]
        .iter()
        .all(|value| value.is_finite())
        .then_some(report)
}

/// The **ends** of a line entity.
fn ends_of(session: &Session, id: &str, entity: u64) -> Result<Ends, EngineError> {
    let Some(node) = session.document().node(entity) else {
        return Err(failed(id, format!("there is no entity `{entity}`")));
    };
    if node.kind != "cad.entity.line" {
        return Err(failed(id, format!("the entity `{entity}` is a `{}` and not a line", node.kind)));
    }
    let Some(geometry) = node.data.get("geometry") else {
        return Err(failed(id, format!("the line `{entity}` has no geometry")));
    };
    let Some(from) = crate::geometry::point_in(geometry, "from") else {
        return Err(failed(id, format!("the line `{entity}` has no start")));
    };
    let Some(to) = crate::geometry::point_in(geometry, "to") else {
        return Err(failed(id, format!("the line `{entity}` has no end")));
    };
    Ok((from, to))
}

commands! {
    /// Whether two lines are **parallel**, and how far from it they are.
    cad.measure.parallel {
        area: "cad",
        layer: "cad",
        icon: "ruler",
        params: {
            /// The first line.
            first: NodeRef,
            /// The second line.
            second: NodeRef,
            /// How much offset counts as parallel, in the drawing's
            /// units; the rounding of the coordinates when it is not
            /// said.
            tolerance: Option<Number>,
        },
        run: {
            let id = "cad.measure.parallel".to_string();
            let first = self.first.0;
            let second = self.second.0;
            let a = ends_of(session, &id, first)?;
            let b = ends_of(session, &id, second)?;
            let tolerance = match self.tolerance {
                None => None,
                Some(tolerance) => {
                    if !tolerance.0.is_finite() || tolerance.0 < 0.0 {
                        return Err(failed(&id, "the tolerance is a number of nothing or more".to_string()));
                    }
                    Some(tolerance.0)
                }
            };
            let Some(report) = compare(a, b, tolerance) else {
                return Err(failed(
                    &id,
                    "a line has no length, or the lines are too large to measure".to_string(),
                ));
            };
            let message = if report.exact {
                format!("the lines `{first}` and `{second}` are parallel: exactly")
            } else if report.parallel {
                format!(
                    "the lines `{first}` and `{second}` are parallel: off by {} within the tolerance of {}",
                    report.offset, report.tolerance
                )
            } else {
                format!(
                    "the lines `{first}` and `{second}` are not parallel: off by {} over {}",
                    report.offset, report.length
                )
            };
            Ok(Outcome::new(message).with_data(json!({
                "first": first,
                "second": second,
                "parallel": report.parallel,
                "exact": report.exact,
                "angle": report.angle,
                "offset": report.offset,
                "length": report.length,
                "distanceStart": report.start,
                "distanceEnd": report.end,
                "tolerance": report.tolerance,
            })))

        }
    }
}
