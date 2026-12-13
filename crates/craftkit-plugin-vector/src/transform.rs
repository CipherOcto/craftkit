//! The **transform** of a path about a point.
//!
//! A path is put somewhere by a **transform**, and the transform is
//! about a **point**: a rotation, a reflection and a shear each say
//! what happens to the art around one place.
//!
//! # The point is given
//!
//! The point is a **parameter** of every one of these commands, and it
//! is **required**. The upstream defaults it to the bounding box's
//! centre, and it says so in the command's own text; here the point is
//! said out loud, because a transform without a point is not a
//! transform — it is a number with nowhere to happen.
//!
//! # The three
//!
//! - **Rotate** turns the art about the point. The angle is in
//!   **degrees**, and it turns **counter-clockwise** on the page.
//! - **Reflect** puts the art the other side of the point: the **half
//!   turn**, the point reflection.
//! - **Shear** slants the art about the point, along a **horizontal**
//!   or a **vertical** axis.
//!
//! # The rules
//!
//! - The **point** must be a finite place: a number that is not a
//!   number is refused.
//! - A **shear angle** is from **-359 to 359 degrees**, and **±90** and
//!   **±270** are refused: those slant an edge onto the axis, and their
//!   tangent is unbounded. An angle of **0** or **±180** has no slant,
//!   and changes nothing.
//! - The **axis** of a shear is `horizontal` or `vertical`, and
//!   anything else is **refused by name**.
//! - The transform is **put on the path**, not on the shape: the path's
//!   own points stay where they were drawn, and the transform says
//!   where the path is put.
//!
//! # What the port found
//!
//! - **The upstream's origin defaults to the bounding box's centre**,
//!   and it may also be the page's own point. Here the point is always
//!   given.
//! - **The upstream's reflect is about a line** — a vertical or a
//!   horizontal one, or one at any angle on the page. Here the
//!   reflection is about a **point**: the half turn. The tree's
//!   geometry does have a mirror about a line, and the upstream's
//!   mirror is not this command.
//! - **The upstream's shear takes an axis that may be any angle**, and
//!   its shear is applied to a **selection**. Here the axis is
//!   **horizontal** or **vertical**, and the command names the path it
//!   turns.
//! - **The upstream may copy** the art it turns. Here the art is
//!   turned where it is; a copy is a command of its own.
//!
//! # What it does not do
//!
//! - **There is no mirror about a line**: the reflection here is about a
//!   point.
//! - **There is no selection**: the command names one path.
//! - **There is no copy**: the art is turned where it is.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, FormatValue, NodeRef, Number, Outcome, Point, Text};

use crate::geom;

/// The **axes** a shear may slide along.
const AXES: [&str; 2] = ["horizontal", "vertical"];

/// The **angle** a shear is given, as a slant.
///
/// The slant is the tangent of the angle: how far the art slides across
/// for every unit it goes down. An angle of zero — and of ±180 — has no
/// slant, and its tangent is taken as zero rather than as the rounding
/// error of a half turn.
fn slant_of(angle: f64, id: &str) -> Result<f64, EngineError> {
    if !(-359.0..=359.0).contains(&angle) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the shear angle is from -359 to 359 degrees, not {angle}"),
        });
    }
    let flat = angle.rem_euclid(180.0);
    // ±90 and ±270 slant an edge onto the axis: their tangent is
    // unbounded, and there is no shear there.
    if (flat - 90.0).abs() < 1e-9 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{angle} degrees has no shear: ±90 and ±270 slant an edge onto the axis"),
        });
    }
    if flat < 1e-9 || (180.0 - flat).abs() < 1e-9 {
        return Ok(0.0);
    }
    Ok(angle.to_radians().tan())
}

/// The **point** a transform is about.
///
/// A point that is not a finite place is refused: a transform about it
/// would move nothing and say so nowhere.
fn centre_of(cx: Number, cy: Number, id: &str) -> Result<Point, EngineError> {
    let centre = Point::new(cx.0, cy.0);
    if !centre.x.is_finite() || !centre.y.is_finite() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a point says where the transform happens, across and down".to_string(),
        });
    }
    Ok(centre)
}

commands! {
    /// **Rotate** a path about a point.
    ///
    /// The **angle** is in degrees and it turns **counter-clockwise** on
    /// the page. The **point** is where the turn happens, and it is
    /// given: there is no default point.
    ///
    /// The path's own points stay where they were drawn, and the
    /// transform says where the path is put.
    vector.transform.rotate {
        area: "vector",
        layer: "vector",
        icon: "rotate",
        mutates,
        undoable,
        menu: ("Arrange", "Rotate"),
        params: {
            /// The path that is turned.
            path: NodeRef,
            /// The angle, in degrees, counter-clockwise.
            angle: Number,
            /// Where the turn happens, across.
            cx: Number,
            /// Where the turn happens, down.
            cy: Number,
        },
        run: {
            let id = "vector.transform.rotate".to_string();
            let angle = self.angle.0;
            if !angle.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "an angle is a number of degrees".to_string(),
                });
            }
            let centre = centre_of(self.cx, self.cy, &id)?;
            let mut vector = crate::vector_of(session, self.path.0)?;
            let turn = geom::Matrix::rotate_about(centre, angle.to_radians());
            vector.transform = vector.transform.then(&turn);
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!(
                "the path `{}` is turned {angle} degrees about ({}, {})",
                self.path.0, centre.x, centre.y
            ))
            .with_data(json!({
                "path": self.path.0,
                "angle": angle,
                "centre": { "x": centre.x, "y": centre.y },
                "transform": vector.transform.to_json(),
            })))
        }
    }

    /// **Reflect** a path about a point.
    ///
    /// The art is put the **other side** of the point, the same distance
    /// away: the point reflection, the half turn.
    ///
    /// The upstream reflects about a **line**; here the reflection is
    /// about a **point**, and the line is not this command.
    vector.transform.reflect {
        area: "vector",
        layer: "vector",
        icon: "reflect",
        mutates,
        undoable,
        menu: ("Arrange", "Reflect"),
        params: {
            /// The path that is reflected.
            path: NodeRef,
            /// Where the reflection happens, across.
            cx: Number,
            /// Where the reflection happens, down.
            cy: Number,
        },
        run: {
            let id = "vector.transform.reflect".to_string();
            let centre = centre_of(self.cx, self.cy, &id)?;
            let mut vector = crate::vector_of(session, self.path.0)?;
            let turn = geom::Matrix::reflect_about(centre);
            vector.transform = vector.transform.then(&turn);
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!(
                "the path `{}` is reflected about ({}, {})",
                self.path.0, centre.x, centre.y
            ))
            .with_data(json!({
                "path": self.path.0,
                "centre": { "x": centre.x, "y": centre.y },
                "transform": vector.transform.to_json(),
            })))
        }
    }

    /// **Shear** a path about a point.
    ///
    /// The art is **slanted** about the point, along a **horizontal**
    /// axis — where the vertical edges slant — or along a **vertical**
    /// one, where the horizontal edges slant.
    ///
    /// The **angle** is from -359 to 359 degrees, and **±90** and
    /// **±270** are refused: they slant an edge onto the axis. An angle
    /// of **0** or **±180** has no slant and changes nothing.
    vector.transform.shear {
        area: "vector",
        layer: "vector",
        icon: "shear",
        mutates,
        undoable,
        menu: ("Arrange", "Shear"),
        params: {
            /// The path that is slanted.
            path: NodeRef,
            /// The angle, in degrees.
            angle: Number,
            /// The axis the art slides along: `horizontal` or
            /// `vertical`. The horizontal one is the default.
            axis: Option<Text>,
            /// Where the shear happens, across.
            cx: Number,
            /// Where the shear happens, down.
            cy: Number,
        },
        run: {
            let id = "vector.transform.shear".to_string();
            let axis = match &self.axis {
                Some(axis) => {
                    let axis = axis.0.trim().to_ascii_lowercase();
                    if !AXES.contains(&axis.as_str()) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{axis}` is not an axis: the axes are {}",
                                AXES.join(", ")
                            ),
                        });
                    }
                    axis
                }
                None => "horizontal".to_string(),
            };
            let slant = slant_of(self.angle.0, &id)?;
            let centre = centre_of(self.cx, self.cy, &id)?;
            let mut vector = crate::vector_of(session, self.path.0)?;
            let slide = geom::ShearAxis::Horizontal;
            let slide = if axis == "horizontal" { slide } else { geom::ShearAxis::Vertical };
            let shear = geom::Matrix::shear_about(centre, slant, slide);
            vector.transform = vector.transform.then(&shear);
            crate::write_back(session, self.path.0, &vector)?;
            Ok(Outcome::changed(format!(
                "the path `{}` is sheared {} degrees along the {axis} axis about ({}, {})",
                self.path.0, self.angle.0, centre.x, centre.y
            ))
            .with_data(json!({
                "path": self.path.0,
                "angle": self.angle.0,
                "axis": axis,
                "slant": slant,
                "centre": { "x": centre.x, "y": centre.y },
                "transform": vector.transform.to_json(),
            })))
        }
    }
}
