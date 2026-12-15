//! The **machine-output languages**: a drawing written for a machine.
//!
//! A drawing is a set of paths, and a **machine** does not read a
//! drawing: it reads a **program**, and the program is a list of
//! commands in a language of its own. This module writes the drawing in
//! four of those languages:
//!
//! - **Grbl** — the G-code of a laser or a mill: `G21` for the units,
//!   `G90` for the absolute coordinates, `G0` for a move with the beam
//!   off, `G1` for a cut, `M4` for the beam on and `M5` for it off;
//! - **HP-GL** — the language of a plotter: `IN;` to begin, `SP1;` to
//!   take a pen, `PU` to move with the pen up, `PD` to draw with it
//!   down;
//! - **DMPL** — the language of a cutter: `;:` to begin, `EC1` for the
//!   resolution, `U` to move and `D` to cut;
//! - **GP-GL** — the older language of a plotter, where every command
//!   ends with a byte of its own.
//!
//! # The rules
//!
//! - **The curves are flattened here.** The languages have no curves:
//!   every one of them moves a head from point to point. The paths of
//!   the drawing are flattened to polylines, and the tolerance of the
//!   flattening is a twentieth of a millimetre.
//! - **The unit of the drawing is a point**, and the programs are in
//!   **millimetres**. The caller may say otherwise, and the default is
//!   the seventy-second of an inch that a point is.
//! - **The head is never moved with the beam on.** A rapid move is a
//!   `G0`, and a `G0` happens with the beam off; a cut is a `G1`, and
//!   the beam is on for it and off again straight after.
//! - **A drawing with no path is refused.** A program with nothing in
//!   it is not a program.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Document, EngineError, FormatValue, Number, Outcome, Text};

use craftkit_vector_geom as geom;

/// The name of the command, in the messages.
const COMMAND: &str = "vector.machine.output.export";

/// The most **paths** one program may hold.
pub const MAX_MACHINE_PATHS: usize = 10_000;

/// The most **points** one program may hold.
pub const MAX_MACHINE_POINTS: usize = 1_000_000;

/// The most **passes** one program may ask for.
pub const MAX_MACHINE_PASSES: u32 = 10;

/// The most **power** one program may ask for.
pub const MAX_MACHINE_POWER: u32 = 1000;

/// The furthest a point may be from the origin, in millimetres.
pub const MAX_MACHINE_COORD: f64 = 1.0e6;

/// The millimetres of a **point**, the seventy-second of an inch.
pub const MILLIMETRES_PER_POINT: f64 = 25.4 / 72.0;

/// The **plotter units** to the millimetre, in HP-GL.
const HPGL_UNITS_PER_MM: f64 = 40.0;

/// The **plotter units** to the millimetre, in DMPL.
const DMPL_UNITS_PER_MM: f64 = 1.0 / 0.0254;

/// The **plotter units** to the millimetre, in GP-GL.
const GPGL_UNITS_PER_MM: f64 = 10.0;

/// The **end of a command** in GP-GL.
const GPGL_END: char = '\u{3}';

/// The **language** a program is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// The **Grbl** G-code of a laser or a mill.
    Grbl,
    /// The **HP-GL** of a plotter.
    Hpgl,
    /// The **DMPL** of a cutter.
    Dmpl,
    /// The **GP-GL** of a plotter.
    Gpgl,
}

impl Dialect {
    /// The language a **name** says.
    ///
    /// The name is not case-sensitive, and the common spellings of a
    /// name are the same language.
    pub fn parse(name: &str) -> Option<Dialect> {
        match name.trim().to_ascii_lowercase().as_str() {
            "grbl" | "gcode" | "g-code" => Some(Dialect::Grbl),
            "hpgl" | "hp-gl" => Some(Dialect::Hpgl),
            "dmpl" => Some(Dialect::Dmpl),
            "gpgl" | "gp-gl" => Some(Dialect::Gpgl),
            _ => None,
        }
    }

    /// The **name** of the language.
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Grbl => "grbl",
            Dialect::Hpgl => "hpgl",
            Dialect::Dmpl => "dmpl",
            Dialect::Gpgl => "gpgl",
        }
    }
}

/// One **contour** of the drawing, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    /// The points of the contour, in millimetres.
    pub points: Vec<(f64, f64)>,
    /// Whether the contour joins back to its first point.
    pub closed: bool,
}

/// The **contours** of the document, in millimetres.
///
/// The paths of the drawing are placed, flattened and turned into
/// millimetres, and the curves of them are gone: the languages have no
/// curves.
pub fn the_contours(document: &Document, millimetres: f64) -> Result<Vec<Contour>, EngineError> {
    let mut out: Vec<Contour> = Vec::new();
    let mut points = 0usize;
    // The **tolerance** of the flattening, in the unit of the drawing.
    let tolerance = 0.02 / millimetres;
    for node in document.walk() {
        if node.kind != "vector.path" {
            continue;
        }
        let Ok(vector) = crate::VectorNode::from_json(&node.data) else { continue };
        let placed = vector.placed();
        for subpath in &placed.subpaths {
            let flat = geom::flatten(subpath, tolerance);
            if flat.len() < 2 {
                continue;
            }
            points += flat.len();
            if points > MAX_MACHINE_POINTS {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!("the program holds more than {MAX_MACHINE_POINTS} points"),
                });
            }
            out.push(Contour {
                points: flat.iter().map(|point| (point.x * millimetres, point.y * millimetres)).collect(),
                closed: subpath.closed,
            });
            if out.len() > MAX_MACHINE_PATHS {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!("the program holds more than {MAX_MACHINE_PATHS} paths"),
                });
            }
        }
    }
    Ok(out)
}

/// The **program** of the contours, in the language.
pub fn the_program(
    contours: &[Contour],
    dialect: Dialect,
    feed: f64,
    power: u32,
    passes: u32,
) -> Result<String, EngineError> {
    if contours.is_empty() {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the document holds no path to write".to_string(),
        });
    }
    if passes == 0 || passes > MAX_MACHINE_PASSES {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the passes are a number, and they are at most {MAX_MACHINE_PASSES}"),
        });
    }
    match dialect {
        Dialect::Grbl => Ok(grbl(contours, feed, power, passes)),
        Dialect::Hpgl => Ok(hpgl(contours, passes)),
        Dialect::Dmpl => Ok(dmpl(contours, passes)),
        Dialect::Gpgl => Ok(gpgl(contours, passes)),
    }
}

/// The **Grbl** program.
fn grbl(contours: &[Contour], feed: f64, power: u32, passes: u32) -> String {
    let mut out = String::new();
    out.push_str("G21 ; millimetres\n");
    out.push_str("G90 ; absolute coordinates\n");
    out.push_str("G17 ; the XY plane\n");
    out.push_str("M5 ; the beam is off\n");
    for _ in 0..passes {
        for contour in contours {
            let Some((x, y)) = contour.points.first() else { continue };
            out.push_str(&format!("G0 X{} Y{}\n", number(*x), number(*y)));
            out.push_str(&format!("M4 S{power}\n"));
            for point in contour.points.iter().skip(1) {
                out.push_str(&format!("G1 X{} Y{} F{}\n", number(point.0), number(point.1), number(feed)));
            }
            out.push_str("M5 ; the beam is off\n");
        }
    }
    out.push_str("G0 X0 Y0 ; back to the origin\n");
    out
}

/// The **HP-GL** program.
fn hpgl(contours: &[Contour], passes: u32) -> String {
    let mut out = String::new();
    out.push_str("IN;\n");
    out.push_str("SP1;\n");
    let top = top_of(contours);
    for _ in 0..passes {
        for contour in contours {
            let Some((x, y)) = contour.points.first() else { continue };
            out.push_str(&format!(
                "PU{},{};\n",
                units(*x, HPGL_UNITS_PER_MM),
                units(top - *y, HPGL_UNITS_PER_MM)
            ));
            let drawn: Vec<String> = contour
                .points
                .iter()
                .map(|point| {
                    format!(
                        "{},{}",
                        units(point.0, HPGL_UNITS_PER_MM),
                        units(top - point.1, HPGL_UNITS_PER_MM)
                    )
                })
                .collect();
            out.push_str(&format!("PD{};\n", drawn.join(",")));
        }
    }
    out.push_str("PU;\n");
    out.push_str("SP0;\n");
    out
}

/// The **DMPL** program.
fn dmpl(contours: &[Contour], passes: u32) -> String {
    let mut out = String::new();
    out.push_str(";:\n");
    out.push_str("EC1\n");
    let top = top_of(contours);
    for _ in 0..passes {
        for contour in contours {
            let Some((x, y)) = contour.points.first() else { continue };
            out.push_str(&format!(
                "U{},{}\n",
                units(*x, DMPL_UNITS_PER_MM),
                units(top - *y, DMPL_UNITS_PER_MM)
            ));
            let drawn: Vec<String> = contour
                .points
                .iter()
                .map(|point| {
                    format!(
                        "{},{}",
                        units(point.0, DMPL_UNITS_PER_MM),
                        units(top - point.1, DMPL_UNITS_PER_MM)
                    )
                })
                .collect();
            out.push_str(&format!("D{}\n", drawn.join(",")));
        }
    }
    out.push_str("U0,0\n");
    out.push_str("@\n");
    out
}

/// The **GP-GL** program.
fn gpgl(contours: &[Contour], passes: u32) -> String {
    let mut out = String::new();
    for _ in 0..passes {
        for contour in contours {
            let Some((x, y)) = contour.points.first() else { continue };
            // The feed axis comes first: the head is moved across and then
            // down.
            out.push_str(&format!(
                "M{},{}{}",
                units(*y, GPGL_UNITS_PER_MM),
                units(*x, GPGL_UNITS_PER_MM),
                GPGL_END
            ));
            for point in contour.points.iter().skip(1) {
                out.push_str(&format!(
                    "D{},{}{}",
                    units(point.1, GPGL_UNITS_PER_MM),
                    units(point.0, GPGL_UNITS_PER_MM),
                    GPGL_END
                ));
            }
        }
    }
    out.push_str(&format!("M{},0{}", units(top_of(contours), GPGL_UNITS_PER_MM), GPGL_END));
    out
}

/// The **top** of the drawing: the millimetres the languages that count
/// from the bottom measure from.
fn top_of(contours: &[Contour]) -> f64 {
    let mut top = f64::NEG_INFINITY;
    for contour in contours {
        for point in &contour.points {
            top = top.max(point.1);
        }
    }
    if top.is_finite() { top } else { 0.0 }
}

/// A **number**, as a machine reads it: four decimals, and no more.
fn number(value: f64) -> String {
    if !value.is_finite() {
        return "0.0000".to_string();
    }
    let held = value.clamp(-MAX_MACHINE_COORD, MAX_MACHINE_COORD);
    format!("{held:.4}")
}

/// A **number** in the units of a plotter: whole units, and never a
/// number that cannot be held.
fn units(millimetres: f64, per_millimetre: f64) -> i64 {
    if !millimetres.is_finite() {
        return 0;
    }
    let value = (millimetres * per_millimetre).round();
    if value > i64::MAX as f64 {
        return i64::MAX;
    }
    if value < i64::MIN as f64 {
        return i64::MIN;
    }
    value as i64
}

commands! {
    /// **Write** a drawing as a **program** for a machine.
    ///
    /// The program is written where the caller says, and the answer says
    /// how many paths it holds and what language it is in.
    vector.machine.output.export {
        area: "vector",
        layer: "vector",
        icon: "file",
        params: {
            /// Where to write the file.
            path: Text,
            /// Which language: `grbl`, `hpgl`, `dmpl` or `gpgl`.
            dialect: Text,
            /// How many millimetres one unit of the drawing is.
            millimetres: Option<Number>,
            /// How fast the machine cuts, in millimetres a minute.
            feed: Option<Number>,
            /// How hard the machine cuts, from nothing to a thousand.
            power: Option<Number>,
            /// How many times the machine goes over the drawing.
            passes: Option<Number>,
        },
        run: {
            let path = self.path.0.clone();
            if path.trim().is_empty() {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: "a file has a path".to_string(),
                });
            }
            let Some(dialect) = Dialect::parse(&self.dialect.0) else {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!(
                        "`{}` is not a language this battery writes: the languages are grbl, hpgl, dmpl and gpgl",
                        self.dialect.0
                    ),
                });
            };
            let millimetres = self.millimetres.map(|value| value.0).unwrap_or(MILLIMETRES_PER_POINT);
            if !millimetres.is_finite() || millimetres <= 0.0 {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: "a millimetre is a number, and it is more than nothing".to_string(),
                });
            }
            let feed = self.feed.map(|value| value.0).unwrap_or(1000.0);
            if !feed.is_finite() || feed < 0.001 {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: "the feed is a number, and it is at least a thousandth of a millimetre a minute".to_string(),
                });
            }
            let power = self.power.map(|value| value.0).unwrap_or(800.0);
            if !power.is_finite() || power < 0.0 || power > MAX_MACHINE_POWER as f64 {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!("the power is a number, and it is at most {MAX_MACHINE_POWER}"),
                });
            }
            let passes = self.passes.map(|value| value.0).unwrap_or(1.0);
            if !passes.is_finite() || passes < 1.0 || passes > MAX_MACHINE_PASSES as f64 {
                return Err(EngineError::Failed {
                    id: COMMAND.to_string(),
                    message: format!("the passes are a number, and they are at most {MAX_MACHINE_PASSES}"),
                });
            }
            let contours = the_contours(session.document(), millimetres)?;
            let program = the_program(&contours, dialect, feed, power as u32, passes as u32)?;
            std::fs::write(&path, program.as_bytes()).map_err(|error| EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            Ok(Outcome::new(format!(
                "wrote {} path(s) as {}", contours.len(), dialect.name()
            ))
            .with_data(json!({
                "path": path,
                "dialect": dialect.name(),
                "paths": contours.len(),
                "passes": passes as u32,
                "bytes": program.len(),
            })))
        }
    }
}
