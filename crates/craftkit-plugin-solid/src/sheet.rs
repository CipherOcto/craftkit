//! The **sheet metal**: a folded sheet, its flat pattern and the fold back.
//!
//! # What this is
//!
//! A **sheet** is a strip of thickness `t` and width `w`, bent along a chain
//! of straight panels joined by bends. Each bend has an angle in degrees, a
//! radius and a direction from the closed table `up` and `down`. The sheet's
//! **flat pattern** is the strip laid out straight: its outline is the
//! developed length and the width, and its bend table names every bend, its
//! allowance and where it lies along the flat.
//!
//! The **bend allowance** is the developed length of the bend's neutral line:
//! the angle in radians times the bend radius plus the K-factor times the
//! thickness. The allowance is **derived** every time it is asked for and is
//! never stored.
//!
//! # The rules
//!
//! - a **thickness**, a **width**, a **panel length**, a **bend radius** and a
//!   bend **angle** are finite numbers above zero, and a bend angle is at most
//!   180 degrees;
//! - the **K-factor** is a finite number between zero and one;
//! - a **sheet** has at least one panel, the first panel has no bend before
//!   it and every panel after the first carries the bend that joins it;
//! - a **bend's direction** is `up` or `down`;
//! - a **pattern** carries its outline — a length and a width — and its bend
//!   stations, which are strictly forward and each followed by a panel;
//! - a **panel** that is not above zero, a bend station that leaves no room
//!   for a panel, a tampered allowance and a node of the wrong kind are
//!   refused by name.

use std::f64::consts::{FRAC_PI_2, PI};

use craftkit_derive::{NodeKind, commands};
use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// The kind of a **sheet**: a folded sheet of panels and bends.
pub const SHEET_KIND: &str = "solid.sheet";

/// The kind of a **flat pattern**: an outline and a bend table.
pub const PATTERN_KIND: &str = "solid.pattern";

/// The **directions** a bend may turn: the tree's own closed table.
pub const DIRECTIONS: [&str; 2] = ["up", "down"];

/// The most **panels** one sheet may hold.
const MAX_PANELS: usize = 100;

/// A **number** field of an object, checked to be finite.
fn number(map: &Map<String, Json>, key: &str, what: &str) -> Result<f64, String> {
    let Some(value) = map.get(key) else {
        return Err(format!("{what} needs `{key}`"));
    };
    let Some(number) = value.as_f64() else {
        return Err(format!("`{key}` of {what} is not a number"));
    };
    if !number.is_finite() {
        return Err(format!("`{key}` of {what} is not a finite number: it is {number}"));
    }
    Ok(number)
}

/// Refuse the **unknown fields** of an object by name.
fn only_keys(map: &Map<String, Json>, allowed: &[&str], what: &str) -> Result<(), String> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!(
                "`{key}` is not one of the values of {what}: they are {}",
                allowed.join(", ")
            ));
        }
    }
    Ok(())
}

/// A **length** above zero: a thickness, a width, a panel length or a bend
/// radius.
fn positive(value: f64, what: &str) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 {
        return Err(format!(
            "{what} is not a length: it is a finite number above zero, and this one is {value}"
        ));
    }
    Ok(value)
}

/// A **bend angle**: above zero and at most 180 degrees.
fn bend_angle(value: f64, what: &str) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 || value > 180.0 {
        return Err(format!(
            "`angle` of {what} is not a bend angle: it is above zero and at most 180 degrees, and this one is {value}"
        ));
    }
    Ok(value)
}

/// The **K-factor**: between zero and one.
fn k_factor(value: f64) -> Result<f64, String> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(format!("`k_factor` is not between zero and one: it is {value}"));
    }
    Ok(value)
}

/// The **direction** of a bend.
fn direction(value: &str) -> Result<String, String> {
    let text = value.trim();
    if DIRECTIONS.contains(&text) {
        Ok(text.to_string())
    } else {
        Err(format!("`{text}` is not a bend direction: it is one of {}", DIRECTIONS.join(", ")))
    }
}

/// One **bend** of a sheet: how far, how tight and which way.
#[derive(Clone)]
struct Bend {
    angle: f64,
    radius: f64,
    direction: String,
}

/// One **panel** of a sheet: its straight length and the bend before it.
#[derive(Clone)]
struct Panel {
    length: f64,
    bend: Option<Bend>,
}

/// One **bend** of a flat pattern: its place along the flat and the bend.
struct PatternBend {
    angle: f64,
    radius: f64,
    direction: String,
    allowance: f64,
    station: f64,
    end: f64,
}

/// A **flat pattern**: the outline, the thickness and the bends' stations.
struct Pattern {
    thickness: f64,
    k_factor: f64,
    length: f64,
    width: f64,
    bends: Vec<PatternBend>,
}

/// The **bend allowance** of a bend: the developed length of its neutral
/// line, the angle in radians times the radius plus the K-factor times the
/// thickness.
fn allowance_of(angle: f64, radius: f64, k_factor: f64, thickness: f64) -> f64 {
    angle.to_radians() * (radius + k_factor * thickness)
}

/// One **bend** as JSON.
fn bend_json(bend: &Bend) -> Json {
    json!({ "angle": bend.angle, "radius": bend.radius, "direction": bend.direction })
}

/// The **bend** of a panel, checked.
fn parse_bend(value: &Json, what: &str) -> Result<Bend, String> {
    let Some(map) = value.as_object() else {
        return Err(format!("the bend of {what} is not an object"));
    };
    only_keys(map, &["angle", "radius", "direction"], "a bend")?;
    let angle = bend_angle(number(map, "angle", "a bend")?, "a bend")?;
    let radius = positive(number(map, "radius", "a bend")?, "`radius` of a bend")?;
    let Some(raw) = map.get("direction").and_then(|value| value.as_str()) else {
        return Err("a bend needs `direction` as text".to_string());
    };
    let direction = direction(raw)?;
    Ok(Bend { angle, radius, direction })
}

/// The **panels** of a sheet, checked.
fn parse_panels(value: &Json) -> Result<Vec<Panel>, String> {
    let Some(items) = value.as_array() else {
        return Err("the panels of a sheet are not a list".to_string());
    };
    if items.is_empty() {
        return Err("a sheet needs at least one panel".to_string());
    }
    if items.len() > MAX_PANELS {
        return Err(format!("a sheet may have at most {MAX_PANELS} panels"));
    }
    let mut panels: Vec<Panel> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let what = format!("the panel {}", index + 1);
        let Some(map) = item.as_object() else {
            return Err(format!("{what} is not an object"));
        };
        only_keys(map, &["length", "bend"], "a panel")?;
        let length = positive(number(map, "length", &what)?, &format!("`length` of {what}"))?;
        let bend = if index == 0 {
            if map.contains_key("bend") {
                return Err("the first panel has no bend before it".to_string());
            }
            None
        } else {
            let Some(raw) = map.get("bend") else {
                return Err(format!("{what} after the first needs a `bend`"));
            };
            Some(parse_bend(raw, &what)?)
        };
        panels.push(Panel { length, bend });
    }
    Ok(panels)
}

/// The **panels** of a sheet as JSON.
fn panels_json(panels: &[Panel]) -> Json {
    Json::Array(
        panels
            .iter()
            .map(|panel| match &panel.bend {
                Some(bend) => json!({ "length": panel.length, "bend": bend_json(bend) }),
                None => json!({ "length": panel.length }),
            })
            .collect(),
    )
}

/// The **sheet** a node's data describes.
fn parse_sheet_data(data: &Json) -> Result<(f64, f64, f64, Vec<Panel>), String> {
    let Some(map) = data.as_object() else {
        return Err("the sheet holds no description".to_string());
    };
    only_keys(map, &["thickness", "width", "k_factor", "panels"], "a sheet")?;
    let thickness = positive(number(map, "thickness", "a sheet")?, "`thickness` of a sheet")?;
    let width = positive(number(map, "width", "a sheet")?, "`width` of a sheet")?;
    let k = k_factor(number(map, "k_factor", "a sheet")?)?;
    let Some(panels) = map.get("panels") else {
        return Err("a sheet needs `panels`".to_string());
    };
    let panels = parse_panels(panels)?;
    Ok((thickness, width, k, panels))
}

/// The **sheet** data as JSON.
fn sheet_data_json(thickness: f64, width: f64, k: f64, panels: &[Panel]) -> Json {
    json!({
        "thickness": thickness,
        "width": width,
        "k_factor": k,
        "panels": panels_json(panels),
    })
}

/// The **pattern** a node's data describes, with its allowances and ends
/// derived.
fn parse_pattern_data(data: &Json) -> Result<Pattern, String> {
    let Some(map) = data.as_object() else {
        return Err("the pattern holds no description".to_string());
    };
    only_keys(map, &["thickness", "k_factor", "outline", "bends"], "a flat pattern")?;
    let thickness = positive(number(map, "thickness", "a flat pattern")?, "`thickness` of a flat pattern")?;
    let k_factor = k_factor(number(map, "k_factor", "a flat pattern")?)?;
    let Some(outline) = map.get("outline").and_then(|value| value.as_object()) else {
        return Err("a flat pattern needs an `outline`".to_string());
    };
    only_keys(outline, &["length", "width"], "an outline")?;
    let length = positive(number(outline, "length", "an outline")?, "`length` of an outline")?;
    let width = positive(number(outline, "width", "an outline")?, "`width` of an outline")?;
    let Some(items) = map.get("bends").and_then(|value| value.as_array()) else {
        return Err("a flat pattern needs `bends`".to_string());
    };
    if items.len() > MAX_PANELS.saturating_sub(1) {
        return Err(format!("a flat pattern may have at most {} bends", MAX_PANELS - 1));
    }
    let mut bends: Vec<PatternBend> = Vec::with_capacity(items.len());
    let mut previous_end = 0.0f64;
    for (index, item) in items.iter().enumerate() {
        let what = format!("the bend {}", index + 1);
        let Some(bend) = item.as_object() else {
            return Err(format!("{what} of the flat pattern is not an object"));
        };
        only_keys(bend, &["angle", "radius", "direction", "station"], "a bend")?;
        let angle = bend_angle(number(bend, "angle", "a bend")?, "a bend")?;
        let radius = positive(number(bend, "radius", "a bend")?, "`radius` of a bend")?;
        let Some(raw) = bend.get("direction").and_then(|value| value.as_str()) else {
            return Err(format!("{what} needs `direction` as text"));
        };
        let direction = direction(raw)?;
        let station = number(bend, "station", "a bend")?;
        if index == 0 {
            if station <= 0.0 {
                return Err(format!("{what} leaves no room for the first panel: its station is {station}"));
            }
        } else if station <= previous_end {
            return Err(format!(
                "{what} begins at {station} and the panel before it ends at {previous_end} where the next panel begins"
            ));
        }
        let allowance = allowance_of(angle, radius, k_factor, thickness);
        let end = station + allowance;
        previous_end = end;
        bends.push(PatternBend { angle, radius, direction, allowance, station, end });
    }
    if let Some(last) = bends.last()
        && length <= last.end
    {
        return Err(format!(
            "the outline of {length} leaves no room for a panel after the last bend that ends at {}",
            last.end
        ));
    }
    Ok(Pattern { thickness, k_factor, length, width, bends })
}

/// The **panels** a flat pattern folds back into.
fn pattern_panels(pattern: &Pattern) -> Vec<Panel> {
    let mut panels: Vec<Panel> = Vec::with_capacity(pattern.bends.len() + 1);
    let Some(first) = pattern.bends.first() else {
        panels.push(Panel { length: pattern.length, bend: None });
        return panels;
    };
    panels.push(Panel { length: first.station, bend: None });
    for pair in pattern.bends.windows(2) {
        let (Some(bend), Some(next)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        panels.push(Panel {
            length: next.station - bend.end,
            bend: Some(Bend { angle: bend.angle, radius: bend.radius, direction: bend.direction.clone() }),
        });
    }
    if let Some(last) = pattern.bends.last() {
        panels.push(Panel {
            length: pattern.length - last.end,
            bend: Some(Bend { angle: last.angle, radius: last.radius, direction: last.direction.clone() }),
        });
    }
    panels
}

/// The **flat pattern** a sheet unfolds into.
fn flat_of_sheet(thickness: f64, width: f64, k: f64, panels: &[Panel]) -> Result<Pattern, String> {
    let mut station = panels.first().map_or(0.0, |panel| panel.length);
    let mut bends: Vec<PatternBend> = Vec::with_capacity(panels.len().saturating_sub(1));
    for panel in panels.iter().skip(1) {
        let Some(bend) = &panel.bend else {
            return Err("a panel after the first needs a `bend`".to_string());
        };
        let allowance = allowance_of(bend.angle, bend.radius, k, thickness);
        let end = station + allowance;
        bends.push(PatternBend {
            angle: bend.angle,
            radius: bend.radius,
            direction: bend.direction.clone(),
            allowance,
            station,
            end,
        });
        station = end + panel.length;
    }
    Ok(Pattern { thickness, k_factor: k, length: station, width, bends })
}

/// The **flat pattern** as JSON, with no derived value stored.
fn pattern_data_json(pattern: &Pattern) -> Json {
    let bends: Vec<Json> = pattern
        .bends
        .iter()
        .map(|bend| {
            json!({
                "angle": bend.angle,
                "radius": bend.radius,
                "direction": bend.direction,
                "station": bend.station,
            })
        })
        .collect();
    json!({
        "thickness": pattern.thickness,
        "k_factor": pattern.k_factor,
        "outline": { "length": pattern.length, "width": pattern.width },
        "bends": bends,
    })
}

/// The **folded body** of a sheet: its volume, its area, its cross-section,
/// its perimeter and its bounds.
struct Folded {
    volume: f64,
    area: f64,
    cross_section: f64,
    perimeter: f64,
    min: [f64; 3],
    max: [f64; 3],
}

/// The **extreme points** of the sheet's cross-section in the `x`–`z` plane.
struct Extents {
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
}

impl Extents {
    /// A box that holds no point yet.
    fn new() -> Extents {
        Extents {
            min_x: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            min_z: f64::INFINITY,
            max_z: f64::NEG_INFINITY,
        }
    }

    /// Take one point in.
    fn include(&mut self, x: f64, z: f64) {
        self.min_x = self.min_x.min(x);
        self.max_x = self.max_x.max(x);
        self.min_z = self.min_z.min(z);
        self.max_z = self.max_z.max(z);
    }
}

/// The **folded body** of a sheet: a strip of thickness `t` extruded along `y`
/// by `width`, its neutral line traced along the panels and the bends.
fn folded_of(thickness: f64, width: f64, _k: f64, panels: &[Panel]) -> Result<Folded, String> {
    let mut cross_section = 0.0f64;
    let mut perimeter = 0.0f64;
    for panel in panels {
        cross_section += panel.length * thickness;
        perimeter += 2.0 * panel.length;
    }
    perimeter += 2.0 * thickness;
    let half = thickness / 2.0;
    let mut x = 0.0f64;
    let mut z = 0.0f64;
    let mut heading = 0.0f64;
    let mut extents = Extents::new();
    for (index, panel) in panels.iter().enumerate() {
        if index > 0 {
            let Some(bend) = &panel.bend else {
                return Err("a panel after the first needs a `bend`".to_string());
            };
            let radians = bend.angle.to_radians();
            let sign = if bend.direction == "up" { 1.0 } else { -1.0 };
            let neutral = bend.radius + half;
            let normal_x = -heading.sin() * sign;
            let normal_z = heading.cos() * sign;
            let centre_x = x + neutral * normal_x;
            let centre_z = z + neutral * normal_z;
            let start_angle = (z - centre_z).atan2(x - centre_x);
            let sweep = sign * radians;
            let end_x = centre_x + (x - centre_x) * sweep.cos() - (z - centre_z) * sweep.sin();
            let end_z = centre_z + (x - centre_x) * sweep.sin() + (z - centre_z) * sweep.cos();
            for radius in [bend.radius, bend.radius + thickness] {
                extents.include(centre_x + radius * start_angle.cos(), centre_z + radius * start_angle.sin());
                let end_angle = start_angle + sweep;
                extents.include(centre_x + radius * end_angle.cos(), centre_z + radius * end_angle.sin());
                for turn in 0..4 {
                    let cardinal = turn as f64 * FRAC_PI_2;
                    let delta = ((sign * (cardinal - start_angle)) % (2.0 * PI) + 2.0 * PI) % (2.0 * PI);
                    if delta <= radians {
                        extents
                            .include(centre_x + radius * cardinal.cos(), centre_z + radius * cardinal.sin());
                    }
                }
            }
            cross_section += 0.5 * radians * ((bend.radius + thickness).powi(2) - bend.radius.powi(2));
            perimeter += radians * (2.0 * bend.radius + thickness);
            x = end_x;
            z = end_z;
            heading += sweep;
        }
        let normal_x = -heading.sin();
        let normal_z = heading.cos();
        let end_x = x + panel.length * heading.cos();
        let end_z = z + panel.length * heading.sin();
        for (at_x, at_z) in [(x, z), (end_x, end_z)] {
            extents.include(at_x + half * normal_x, at_z + half * normal_z);
            extents.include(at_x - half * normal_x, at_z - half * normal_z);
        }
        x = end_x;
        z = end_z;
    }
    if !extents.min_x.is_finite() || !extents.max_x.is_finite() {
        return Err("the sheet has no extent".to_string());
    }
    Ok(Folded {
        volume: cross_section * width,
        area: 2.0 * cross_section + perimeter * width,
        cross_section,
        perimeter,
        min: [extents.min_x, 0.0, extents.min_z],
        max: [extents.max_x, width, extents.max_z],
    })
}

/// The **folded body** as JSON.
fn folded_json(folded: &Folded) -> Json {
    json!({
        "volume": folded.volume,
        "area": folded.area,
        "cross_section": folded.cross_section,
        "perimeter": folded.perimeter,
        "bounds": { "min": folded.min, "max": folded.max },
    })
}

/// The **bend table** of a flat pattern: every bend, its allowance and where
/// it lies along the flat.
fn bend_table_json(pattern: &Pattern) -> Json {
    Json::Array(
        pattern
            .bends
            .iter()
            .enumerate()
            .map(|(index, bend)| {
                json!({
                    "index": index + 1,
                    "angle": bend.angle,
                    "radius": bend.radius,
                    "direction": bend.direction,
                    "allowance": bend.allowance,
                    "station": bend.station,
                    "end": bend.end,
                })
            })
            .collect(),
    )
}

/// The **outline** of a flat pattern: its length, its width, its area and its
/// four corners.
fn outline_json(pattern: &Pattern) -> Json {
    let length = pattern.length;
    let width = pattern.width;
    json!({
        "length": length,
        "width": width,
        "area": length * width,
        "corners": [[0.0, 0.0], [length, 0.0], [length, width], [0.0, width]],
    })
}

/// The **facts** of a sheet: its definition and its folded body.
fn sheet_facts(node: &Node) -> Json {
    match parse_sheet_data(&node.data) {
        Err(error) => json!({
            "thickness": Json::Null,
            "width": Json::Null,
            "k_factor": Json::Null,
            "panels": [],
            "bends": Json::Null,
            "folded": Json::Null,
            "error": error,
        }),
        Ok((thickness, width, k, panels)) => {
            let lengths: Vec<f64> = panels.iter().map(|panel| panel.length).collect();
            let bends = panels.len().saturating_sub(1);
            match folded_of(thickness, width, k, &panels) {
                Ok(folded) => json!({
                    "thickness": thickness,
                    "width": width,
                    "k_factor": k,
                    "panels": lengths,
                    "bends": bends,
                    "folded": folded_json(&folded),
                    "error": Json::Null,
                }),
                Err(error) => json!({
                    "thickness": thickness,
                    "width": width,
                    "k_factor": k,
                    "panels": lengths,
                    "bends": bends,
                    "folded": Json::Null,
                    "error": error,
                }),
            }
        }
    }
}

/// The **facts** of a flat pattern: its outline, its bend table and the body
/// the outline and the bend table fold back into.
fn pattern_facts(node: &Node) -> Json {
    match parse_pattern_data(&node.data) {
        Err(error) => json!({
            "thickness": Json::Null,
            "k_factor": Json::Null,
            "outline": Json::Null,
            "bends": [],
            "folded": Json::Null,
            "error": error,
        }),
        Ok(pattern) => {
            let outline = outline_json(&pattern);
            let bends = bend_table_json(&pattern);
            match folded_of(pattern.thickness, pattern.width, pattern.k_factor, &pattern_panels(&pattern)) {
                Ok(folded) => json!({
                    "thickness": pattern.thickness,
                    "k_factor": pattern.k_factor,
                    "outline": outline,
                    "bends": bends,
                    "folded": folded_json(&folded),
                    "error": Json::Null,
                }),
                Err(error) => json!({
                    "thickness": pattern.thickness,
                    "k_factor": pattern.k_factor,
                    "outline": outline,
                    "bends": bends,
                    "folded": Json::Null,
                    "error": error,
                }),
            }
        }
    }
}

/// A **sheet node**: a folded sheet of panels and bends.
#[derive(NodeKind)]
#[node_kind(kind = "solid.sheet", label = "Sheet", layer = "solid", evaluates)]
pub struct SolidSheetKind;

impl SolidSheetKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a sheet **means**: its panels and the body they fold into.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(sheet_facts(node))
    }
}

/// A **flat pattern node**: the outline and the bend table of a sheet.
#[derive(NodeKind)]
#[node_kind(kind = "solid.pattern", label = "Flat pattern", layer = "solid", evaluates)]
pub struct SolidPatternKind;

impl SolidPatternKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a flat pattern **means**: its outline, its bend table and the
    /// body it folds back into.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(pattern_facts(node))
    }
}

/// The **parent** of a node: the document it hangs under, or the top level.
fn parent_of(session: &Session, id: &str, node: u64) -> Result<Option<u64>, EngineError> {
    match session.document().parent_of(node) {
        Some(parent) => Ok(parent),
        None => {
            Err(EngineError::Failed { id: id.to_string(), message: format!("there is no node `{node}`") })
        }
    }
}

/// The **node** a command names, of the kind it must be.
fn node_of(session: &Session, id: &str, node: u64, kind: &str, what: &str) -> Result<Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no {what} `{node}`"),
        });
    };
    if found.kind != kind {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{node}` is a `{}` and not a {what}", found.kind),
        });
    }
    Ok(found.clone())
}

commands! {
    /// **Add** a folded **sheet** to a solid document.
    ///
    /// The sheet is a thickness, a width, a K-factor and a chain of panels
    /// joined by bends; its folded body is derived from them every time the
    /// sheet is asked for.
    solid.sheet.add {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The solid document the sheet goes in.
            document: NodeRef,
            /// What to call the sheet.
            name: Text,
            /// The thickness, in millimetres.
            thickness: Number,
            /// The width, in millimetres.
            width: Number,
            /// The K-factor, between zero and one.
            k_factor: Number,
            /// The panels, as a list of `{ length, bend? }` objects.
            panels: Json,
        },
        run: {
            let id = "solid.sheet.add".to_string();
            let document = crate::body::document_of(session, &id, self.document.0)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a sheet has a name".to_string() });
            }
            if document.children.iter().any(|child| child.kind == SHEET_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a sheet named `{name}`"),
                });
            }
            let thickness = positive(self.thickness.0, "`thickness` of a sheet")
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let width = positive(self.width.0, "`width` of a sheet")
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let k = k_factor(self.k_factor.0)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let panels = parse_panels(&self.panels)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let bends = panels.len().saturating_sub(1);
            let data = sheet_data_json(thickness, width, k, &panels);
            let node = session.document_mut()?.add_node_with_under(
                Some(self.document.0),
                name.clone(),
                SHEET_KIND,
                None,
                data,
            );
            Ok(Outcome::changed(format!("added the sheet {name}")).with_data(json!({
                "id": node,
                "name": name,
                "thickness": thickness,
                "width": width,
                "k_factor": k,
                "panels": panels.len(),
                "bends": bends,
            })))
        }
    }

    /// **Unfold** a sheet into its flat pattern.
    ///
    /// The pattern carries the outline — the developed length and the width —
    /// and the bend table: every bend's angle, radius, direction, allowance
    /// and station along the flat, all derived from the sheet.
    solid.sheet.unfold {
        area: "solid",
        layer: "solid",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The sheet to unfold.
            sheet: NodeRef,
            /// What to call the flat pattern.
            ///
            /// Without it, the name of the sheet and `flat`.
            name: Option<Text>,
        },
        run: {
            let id = "solid.sheet.unfold".to_string();
            let sheet = node_of(session, &id, self.sheet.0, SHEET_KIND, "sheet")?;
            let (thickness, width, k, panels) = parse_sheet_data(&sheet.data)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let pattern = flat_of_sheet(thickness, width, k, &panels)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => format!("{} flat", sheet.name),
            };
            let parent = parent_of(session, &id, self.sheet.0)?;
            let data = pattern_data_json(&pattern);
            let node = session.document_mut()?.add_node_with_under(parent, name.clone(), PATTERN_KIND, None, data);
            Ok(Outcome::changed(format!("unfolded {name}")).with_data(json!({
                "id": node,
                "name": name,
                "sheet": self.sheet.0,
                "length": pattern.length,
                "width": pattern.width,
                "bends": pattern.bends.len(),
            })))
        }
    }

    /// **Fold** a flat pattern back into the sheet it came from.
    ///
    /// The outline and the bend table rebuild the panels and the bends, and
    /// the sheet's folded body is the body the pattern was cut for.
    solid.sheet.fold {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The flat pattern to fold.
            pattern: NodeRef,
            /// What to call the sheet.
            ///
            /// Without it, the name of the pattern and `folded`.
            name: Option<Text>,
        },
        run: {
            let id = "solid.sheet.fold".to_string();
            let pattern_node = node_of(session, &id, self.pattern.0, PATTERN_KIND, "flat pattern")?;
            let pattern = parse_pattern_data(&pattern_node.data)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let panels = pattern_panels(&pattern);
            let folded = folded_of(pattern.thickness, pattern.width, pattern.k_factor, &panels)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => format!("{} folded", pattern_node.name),
            };
            let parent = parent_of(session, &id, self.pattern.0)?;
            let data = sheet_data_json(pattern.thickness, pattern.width, pattern.k_factor, &panels);
            let node = session.document_mut()?.add_node_with_under(parent, name.clone(), SHEET_KIND, None, data);
            Ok(Outcome::changed(format!("folded {name}")).with_data(json!({
                "id": node,
                "name": name,
                "pattern": self.pattern.0,
                "thickness": pattern.thickness,
                "width": pattern.width,
                "panels": panels.len(),
                "bends": panels.len().saturating_sub(1),
                "volume": folded.volume,
                "area": folded.area,
                "bounds": { "min": folded.min, "max": folded.max },
            })))
        }
    }
}
