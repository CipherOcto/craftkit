//! The **mass properties** of a region: its area, perimeter, bounds,
//! centroid, moments and principal axes.
//!
//! A region of this battery is a set of **loops** of straight parts: the
//! loops that run one way round are the solid and the ones that run the
//! other way are holes in it. Everything here is worked out **analytically**
//! from the boundary — the polygon formulae for the area, the centroid
//! and the second moments — and nothing is stored.
//!
//! # What the port found
//!
//! - **The moments are taken about a corner of the bounding box, and
//!   moved afterwards.** A region at survey coordinates is a rectangle
//!   a few units across a million units from the origin; the plain
//!   formulae subtract two huge numbers and lose the answer. The port
//!   translates the boundary to the corner first, sums there, and moves
//!   the centroid and the origin moments back; the centroidal moments
//!   are taken from the translated sums and never see the huge numbers.
//! - **A hole subtracts, whichever way its loop runs.** A loop that
//!   runs the other way round has a negative signed area, and the
//!   polygon moments are signed with it, so the sum over the loops is
//!   the solid less its holes.
//! - **Upstream reports the moments about the origin and the principal
//!   moments about the centroid.** Here the same: `momentsOfInertia`,
//!   `productOfInertia` and `radiiOfGyration` are about the origin, and
//!   `principalMoments` and `principalDirections` about the centroid.
//! - **A region of no area has no properties.** Upstream answers a
//!   zero-area region with a centroid at the origin; here a region that
//!   encloses nothing is refused by name.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome};

/// The most points the mass properties are worked out over: the tree's
/// own bound.
const MOST_POINTS: usize = 1_000_000;

/// Why a region has no mass properties.
enum NoProps {
    /// A loop of fewer than three points encloses nothing.
    ShortLoop,
    /// The region encloses no area.
    NoArea,
    /// A number ran past what a coordinate holds.
    Limits,
}

/// A **failure** of the command, naming it.
fn failed(id: &str, message: String) -> EngineError {
    EngineError::Failed { id: id.to_string(), message }
}

/// The **properties** of a region, in the drawing's units.
struct Props {
    area: f64,
    perimeter: f64,
    bounds: ((f64, f64), (f64, f64)),
    centroid: (f64, f64),
    /// ∫y² dA and ∫x² dA about the origin.
    ixx: f64,
    iyy: f64,
    /// ∫xy dA about the origin.
    ixy: f64,
    /// The same three about the centroid.
    ixc: f64,
    iyc: f64,
    ixyc: f64,
}

/// The **properties** of a region's loops.
fn props_of(loops: &[crate::regions::Loop]) -> Result<Props, NoProps> {
    let mut count = 0usize;
    for one in loops {
        if one.len() < 3 {
            return Err(NoProps::ShortLoop);
        }
        count += one.len();
        if count > MOST_POINTS {
            return Err(NoProps::Limits);
        }
    }
    if count == 0 {
        return Err(NoProps::ShortLoop);
    }
    // The bounds, and the corner the sums are taken about.
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for one in loops {
        for point in one {
            min_x = min_x.min(point.0);
            min_y = min_y.min(point.1);
            max_x = max_x.max(point.0);
            max_y = max_y.max(point.1);
        }
    }
    if !(min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite()) {
        return Err(NoProps::Limits);
    }
    let origin = (min_x, min_y);
    let (mut area, mut perimeter) = (0.0, 0.0);
    let (mut first_x, mut first_y) = (0.0, 0.0);
    let (mut second_xx, mut second_yy, mut second_xy) = (0.0, 0.0, 0.0);
    for one in loops {
        let n = one.len();
        for index in 0..n {
            let a = one[index];
            let b = one[(index + 1) % n];
            let (ax, ay) = (a.0 - origin.0, a.1 - origin.1);
            let (bx, by) = (b.0 - origin.0, b.1 - origin.1);
            let cross = ax * by - bx * ay;
            area += cross / 2.0;
            first_x += (ax + bx) * cross;
            first_y += (ay + by) * cross;
            second_xx += (ax * ax + ax * bx + bx * bx) * cross;
            second_yy += (ay * ay + ay * by + by * by) * cross;
            second_xy += (ax * by + bx * ay + 2.0 * ax * ay + 2.0 * bx * by) * cross;
            perimeter += (b.0 - a.0).hypot(b.1 - a.1);
        }
    }
    if !area.is_finite() || !perimeter.is_finite() {
        return Err(NoProps::Limits);
    }
    if area <= 0.0 {
        return Err(NoProps::NoArea);
    }
    // The first moments and the second moments about the corner.
    let mx = first_x / 6.0;
    let my = first_y / 6.0;
    let iyy_about = second_xx / 12.0;
    let ixx_about = second_yy / 12.0;
    let ixy_about = second_xy / 24.0;
    let cx = mx / area;
    let cy = my / area;
    let centroid = (origin.0 + cx, origin.1 + cy);
    let ixc = ixx_about - area * cy * cy;
    let iyc = iyy_about - area * cx * cx;
    let ixyc = ixy_about - area * cx * cy;
    // Moved back to the origin.
    let ixx = ixx_about + 2.0 * origin.1 * my + origin.1 * origin.1 * area;
    let iyy = iyy_about + 2.0 * origin.0 * mx + origin.0 * origin.0 * area;
    let ixy = ixy_about + origin.0 * my + origin.1 * mx + origin.0 * origin.1 * area;
    if ![area, perimeter, centroid.0, centroid.1, ixx, iyy, ixy, ixc, iyc, ixyc]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err(NoProps::Limits);
    }
    Ok(Props {
        area,
        perimeter,
        bounds: ((min_x, min_y), (max_x, max_y)),
        centroid,
        ixx,
        iyy,
        ixy,
        ixc,
        iyc,
        ixyc,
    })
}

commands! {
    /// The **analytical mass properties** of a region.
    ///
    /// The area, the perimeter, the bounding box, the centroid, the
    /// moments of inertia, the radii of gyration and the principal
    /// moments and directions, all worked out from the boundary.
    cad.measure.massprop {
        area: "cad",
        layer: "cad",
        icon: "ruler",
        params: {
            /// The region.
            region: NodeRef,
        },
        run: {
            let id = "cad.measure.massprop".to_string();
            let region = self.region.0;
            let Some(node) = session.document().node(region) else {
                return Err(failed(&id, format!("there is no region `{region}`")));
            };
            if node.kind != "cad.region" {
                return Err(failed(
                    &id,
                    format!("the node `{region}` is a `{}` and not a region", node.kind),
                ));
            }
            let Some(geometry) = node.data.get("geometry") else {
                return Err(failed(&id, format!("the region `{region}` has no geometry")));
            };
            let Some(loops) = crate::regions::loops_of(geometry) else {
                return Err(failed(&id, format!("the region `{region}` has no boundary")));
            };
            if loops.is_empty() {
                return Err(failed(&id, format!("the region `{region}` has no boundary")));
            }
            let props = match props_of(&loops) {
                Ok(props) => props,
                Err(NoProps::ShortLoop) => {
                    return Err(failed(
                        &id,
                        format!("the region `{region}` has a loop of fewer than three points"),
                    ));
                }
                Err(NoProps::NoArea) => {
                    return Err(failed(&id, format!("the region `{region}` encloses no area")));
                }
                Err(NoProps::Limits) => {
                    return Err(failed(&id, format!("the region `{region}` is too large to measure")));
                }
            };
            let mid = (props.ixc + props.iyc) / 2.0;
            let spread = (((props.ixc - props.iyc) / 2.0).powi(2) + props.ixyc * props.ixyc).sqrt();
            let (first, second) = (mid - spread, mid + spread);
            let angle = 0.5 * (-2.0 * props.ixyc).atan2(props.ixc - props.iyc);
            let (sin, cos) = angle.sin_cos();
            let gyr_x = (props.ixx / props.area).abs().sqrt();
            let gyr_y = (props.iyy / props.area).abs().sqrt();
            if ![
                first,
                second,
                angle,
                cos,
                sin,
                gyr_x,
                gyr_y,
            ]
            .iter()
            .all(|value| value.is_finite())
            {
                return Err(failed(&id, format!("the region `{region}` is too large to measure")));
            }
            Ok(Outcome::new(format!(
                "the region `{region}` encloses the area {} with the perimeter {}",
                props.area, props.perimeter
            ))
            .with_data(json!({
                "entity": region,
                "area": props.area,
                "perimeter": props.perimeter,
                "boundingBox": [
                    [props.bounds.0.0, props.bounds.0.1],
                    [props.bounds.1.0, props.bounds.1.1],
                ],
                "centroid": [props.centroid.0, props.centroid.1],
                "momentsOfInertia": [props.ixx, props.iyy],
                "productOfInertia": props.ixy,
                "radiiOfGyration": [gyr_x, gyr_y],
                "principalMoments": [first, second],
                "principalDirections": [[cos, sin], [-sin, cos]],
            })))

        }
    }
}
