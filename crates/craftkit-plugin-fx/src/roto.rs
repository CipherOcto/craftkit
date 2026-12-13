//! The **roto** of a layer: a region a person brushed.
//!
//! A person paints a **stroke** over the thing they want, and the
//! strokes name a **region** — the shape of the thing — and the region
//! may be the **object matte** of the layer: the layer is masked by the
//! region the person brushed.
//!
//! # What is stored and what is derived
//!
//! The **strokes** are stored, on the layer, in its property tree:
//! `roto/strokes`. A stroke is a **kind**, a **frame**, a **radius**, a
//! list of **points** in the layer's own space, and the **object** it
//! belongs to.
//!
//! The **region** is **derived** and never stored: it is worked out
//! from the strokes every time it is asked for, and it changes when a
//! stroke changes. So are the **base frame** — the first frame a stroke
//! was painted at — and the **span** — the frames the object covers.
//!
//! # The shape of the region
//!
//! The tree has no picture to cut: there are no pixels here, so there
//! is nothing to segment. So the region is the **smallest convex
//! shape that holds every disc the strokes sweep**: the convex hull of
//! the points of the strokes, grown by the radius of the strokes.
//!
//! That is a **rule**, and it is the tree's own, and it is the finding:
//! the upstream cuts the region out of the picture with a graph cut and
//! the region's edge follows the colour of the thing. Here the region
//! is the simplest shape that holds what the person painted.
//!
//! # What the port found
//!
//! - **The upstream's roto brush is an effect** on the layer, and the
//!   strokes live in a hidden parameter of it. Here the strokes are a
//!   **group of their own** in the layer's property tree, because the
//!   tree's effects are a catalogue of named parameters and a brush is
//!   not a set of parameters.
//! - **The upstream has four kinds of stroke** — a foreground, a
//!   background, and two that refine the edge — and three of them cut
//!   the region. The tree's region is **convex**, and a convex region
//!   cannot be cut: so the tree knows the **foreground** stroke and
//!   refuses the other three **by name**, rather than storing a stroke
//!   that changes nothing.
//! - **The upstream clamps the radius and the object number** where the
//!   tree **refuses** them: a radius outside the range is an error and
//!   not a number held at the edge.
//! - **The upstream's matte is a picture of pixels** and is derived at
//!   read time and cached. Here the region is derived at read time and
//!   never cached, because it is a handful of points.
//! - **The upstream propagates the region** from frame to frame by
//!   optical flow, and the frames it reaches are the **span**. Here the
//!   span is the frames the strokes were painted at, grown by the
//!   upstream's own default of twenty frames either side.
//!
//! # What it does not do
//!
//! - **There is no background stroke and no refine stroke**: the
//!   region's shape is the hull of the foreground strokes, and the
//!   other three kinds are refused by name.
//! - **There is no propagation**: the region does not follow the object
//!   from frame to frame, because there is no picture to follow.
//! - **There is no box prompt and no point prompt**: the upstream's
//!   object matte asks for a point and makes its own strokes out of
//!   it. Here the strokes are painted, and the object matte names the
//!   region of the strokes.
//! - **Nothing is masked**: the tree draws no layer, and the object
//!   matte is a fact about the layer and not a picture.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{self, Value, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session, Text};

use crate::blend::key;
use crate::layer_time::{length_of, points_of};
use crate::styles::comp_of;

/// The group the **strokes** are in.
const ROTO: &str = "roto";

/// The property the **strokes** are in.
const STROKES: &str = "strokes";

/// The **kinds** of stroke the tree knows, and the names they are
/// found by.
///
/// The tree knows the **foreground** one, and the name is found with
/// everything that is not a letter or a digit taken out — so `fg` and
/// `foreground` are one kind and not two.
const KINDS: [(&str, [&str; 2]); 1] = [("foreground", ["fg", "foreground"])];

/// The **least** a stroke's radius may be, in pixels.
const MIN_RADIUS: f64 = 0.5;

/// The **most** a stroke's radius may be, in pixels.
const MAX_RADIUS: f64 = 2500.0;

/// The **radius** a stroke has when the caller names none, in pixels.
const DEFAULT_RADIUS: f64 = 10.0;

/// The **most** an object may be numbered.
const MAX_OBJECT: u32 = 31;

/// The **frames** an object covers either side of its base, when the
/// strokes are painted.
///
/// The upstream's own default of twenty frames.
const SPAN: u64 = 20;

/// The **corners** of a disc the region is grown by, when it is a disc.
const DISC: usize = 16;

/// The **steps** of an arc at a corner of the region.
const ARC: usize = 4;

/// A **stroke**: a polyline swept by a disc of a radius, on a frame.
#[derive(Debug, Clone, PartialEq)]
struct Stroke {
    /// The kind of the stroke: the tree knows the foreground one.
    kind: String,
    /// The frame the stroke is on.
    frame: u64,
    /// The radius of the disc the stroke sweeps, in pixels.
    radius: f64,
    /// The points of the stroke, in the layer's own space.
    points: Vec<(f64, f64)>,
    /// The object the stroke belongs to.
    object: u32,
}

impl Stroke {
    /// The stroke a piece of the payload holds, if it holds one.
    fn from_json(value: &Value) -> Option<Stroke> {
        let kind = value.get("kind")?.as_str()?.to_string();
        let frame = value.get("frame")?.as_u64()?;
        let radius = value.get("radius")?.as_f64()?;
        let points = value.get("points")?.as_array()?;
        let mut held: Vec<(f64, f64)> = Vec::with_capacity(points.len());
        for point in points {
            let pair = point.as_array()?;
            if pair.len() != 2 {
                return None;
            }
            held.push((pair[0].as_f64()?, pair[1].as_f64()?));
        }
        let object = match value.get("object") {
            Some(number) => number.as_u64()? as u32,
            None => 0,
        };
        Some(Stroke { kind, frame, radius, points: held, object })
    }

    /// The stroke, as the payload holds it.
    fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "frame": self.frame,
            "radius": self.radius,
            "points": self
                .points
                .iter()
                .map(|(x, y)| json!([x, y]))
                .collect::<Vec<Value>>(),
            "object": self.object,
        })
    }
}

/// The **strokes** of a layer, as the layer holds them.
fn strokes_of(node: &Node) -> Vec<Stroke> {
    node.data
        .get("props")
        .and_then(|props| props.get(ROTO))
        .and_then(|roto| roto.get(STROKES))
        .and_then(|strokes| strokes.as_array())
        .map(|strokes| strokes.iter().filter_map(Stroke::from_json).collect())
        .unwrap_or_default()
}

/// The **kind** a name says, if it says one the tree knows.
fn kind_of(name: &str) -> Option<&'static str> {
    let wanted = key(name);
    KINDS
        .iter()
        .find(|(_, spellings)| spellings.iter().any(|spelling| key(spelling) == wanted))
        .map(|(kind, _)| *kind)
}

/// The **kinds** there are, for the refusal that names them.
fn kinds() -> String {
    KINDS.iter().map(|(kind, _)| *kind).collect::<Vec<&str>>().join(", ")
}

/// The **layer** a node is, if it is one.
fn the_layer<'a>(session: &'a Session, command: &str, node: u64) -> Result<&'a Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{node}`"),
        });
    };
    if found.kind != "fx.layer" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a layer", found.kind),
        });
    }
    Ok(found)
}

/// The **frames** of a layer: the in point and the out point, inside the
/// composition it is in.
fn frames_of(session: &Session, layer: u64) -> Option<(u64, u64)> {
    let comp = comp_of(session, layer)?;
    let node = session.document().node(comp)?;
    let length = length_of(node);
    let layer_node = session.document().node(layer)?;
    Some(points_of(layer_node, length))
}

/// The **convex hull** of a set of points: the smallest convex shape
/// that holds them all.
fn hull(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|one, other| {
        one.0
            .partial_cmp(&other.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(one.1.partial_cmp(&other.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut lower: Vec<(f64, f64)> = Vec::with_capacity(sorted.len());
    for point in &sorted {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0 {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper: Vec<(f64, f64)> = Vec::with_capacity(sorted.len());
    for point in sorted.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0 {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Which way three points **turn**.
fn turn(one: (f64, f64), two: (f64, f64), three: (f64, f64)) -> f64 {
    (two.0 - one.0) * (three.1 - one.1) - (two.1 - one.1) * (three.0 - one.0)
}

/// The **outward normal** of an edge that runs from one point to
/// another, for a hull that runs the other way round the clock.
fn normal(from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length == 0.0 {
        return (0.0, 0.0);
    }
    (dy / length, -dx / length)
}

/// A **disc**: the shape a single stroke sweeps.
fn disc(centre: (f64, f64), radius: f64) -> Vec<(f64, f64)> {
    (0..DISC)
        .map(|step| {
            let angle = std::f64::consts::TAU * step as f64 / DISC as f64;
            (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin())
        })
        .collect()
}

/// A **stadium**: the shape a straight stroke sweeps.
fn stadium(from: (f64, f64), to: (f64, f64), radius: f64) -> Vec<(f64, f64)> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length == 0.0 {
        return disc(from, radius);
    }
    let (ux, uy) = (dx / length, dy / length);
    let (px, py) = (-uy, ux);
    let heading = uy.atan2(ux);
    let mut out = Vec::with_capacity(2 * DISC + 2);
    // The **far** cap of the end, round to the far cap of the start.
    for step in 0..=DISC {
        let angle = heading - std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * step as f64 / DISC as f64;
        out.push((to.0 + radius * angle.cos(), to.1 + radius * angle.sin()));
    }
    for step in 0..=DISC {
        let angle = heading + std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * step as f64 / DISC as f64;
        out.push((from.0 + radius * angle.cos(), from.1 + radius * angle.sin()));
    }
    // The two sides, from the end's cap to the start's cap.
    out.push((to.0 - px * radius, to.1 - py * radius));
    out.push((from.0 - px * radius, from.1 - py * radius));
    out
}

/// The hull **grown** by a distance: the shape that holds every disc
/// the strokes sweep.
///
/// The hull's edges move out by the distance and its corners become
/// **arcs** of it: the grown shape is the hull and a disc of that
/// radius, which is the shape that holds every disc.
fn grown(hull: &[(f64, f64)], distance: f64) -> Vec<(f64, f64)> {
    match hull.len() {
        0 => Vec::new(),
        1 => disc(hull[0], distance),
        2 => stadium(hull[0], hull[1], distance),
        _ => {
            let count = hull.len();
            let mut out = Vec::with_capacity(count * (ARC + 1));
            for index in 0..count {
                let previous = hull[(index + count - 1) % count];
                let here = hull[index];
                let next = hull[(index + 1) % count];
                let into = normal(previous, here);
                let out_of = normal(here, next);
                let from = into.1.atan2(into.0);
                let to = out_of.1.atan2(out_of.0);
                let mut sweep = to - from;
                while sweep < 0.0 {
                    sweep += std::f64::consts::TAU;
                }
                if sweep > std::f64::consts::PI {
                    sweep -= std::f64::consts::TAU;
                }
                // The **arc** at the corner, and then the edge that
                // goes out of it.
                for step in 0..ARC {
                    let angle = from + sweep * step as f64 / ARC as f64;
                    out.push((here.0 + distance * angle.cos(), here.1 + distance * angle.sin()));
                }
                out.push((next.0 + out_of.0 * distance, next.1 + out_of.1 * distance));
            }
            out
        }
    }
}

/// The **region** a set of strokes names: the smallest convex shape
/// that holds every disc they sweep.
///
/// There is no region when there is no **foreground** stroke: that is
/// the absence of a region and not a region of nothing.
fn region_of(strokes: &[Stroke], object: u32) -> Option<Vec<(f64, f64)>> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut radius: f64 = 0.0;
    for stroke in strokes.iter().filter(|stroke| stroke.object == object) {
        if stroke.kind != KINDS[0].0 {
            continue;
        }
        points.extend(stroke.points.iter().copied());
        radius = radius.max(stroke.radius);
    }
    if points.is_empty() {
        return None;
    }
    Some(grown(&hull(&points), radius))
}

/// The **objects** of a layer's strokes: the ones that have a
/// foreground stroke.
fn objects_of(strokes: &[Stroke]) -> Vec<u32> {
    let mut objects: Vec<u32> = Vec::new();
    for stroke in strokes.iter().filter(|stroke| stroke.kind == KINDS[0].0) {
        if !objects.contains(&stroke.object) {
            objects.push(stroke.object);
        }
    }
    objects.sort_unstable();
    objects
}

/// The **object matte** of a layer, as the layer holds it: the object
/// whose region is the matte, and the mode it is used in.
fn object_matte_of(node: &Node) -> Option<(u32, String)> {
    let matte = node.data.get("object_matte")?;
    let object = matte.get("object")?.as_u64()? as u32;
    let mode = matte.get("mode").and_then(|mode| mode.as_str()).unwrap_or("Alpha").to_string();
    Some((object, mode))
}

/// The **modes** an object matte may be used in.
///
/// A region has an **alpha** and no luma, so there are two modes and
/// not four.
const OBJECT_MODES: [&str; 2] = ["Alpha", "Alpha Inverted"];

/// The **modes** an object matte has, for the refusal that names them.
fn object_modes() -> String {
    OBJECT_MODES.join(", ")
}

commands! {
    /// **Brush** a **stroke** on a layer.
    ///
    /// A stroke is a **polyline swept by a disc** of a radius, in the
    /// layer's own space, on a frame. The strokes of a layer are in its
    /// property tree, under `roto/strokes`.
    ///
    /// The kind is the **foreground** one — `fg` or `foreground` — and
    /// any other kind is **refused by name**: the tree's region is the
    /// shape that holds what was painted, and there is nothing for the
    /// other kinds to do.
    ///
    /// A stroke with **no points** is refused, and so is a point that
    /// is not a pair of numbers.
    ///
    /// The **radius** is between half a pixel and twenty-five hundred,
    /// and one outside that is **refused**: the tree does not hold a
    /// number at the edge of its range.
    ///
    /// The **frame** is inside the layer, and so is every stroke.
    fx.roto.brush {
        area: "fx",
        layer: "fx",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The layer the stroke is on.
            layer: NodeRef,
            /// The points of the stroke, in the layer's own space:
            /// `[[x, y], …]`.
            points: serde_json::Value,
            /// The kind of the stroke: `fg` or `foreground`.
            kind: Option<Text>,
            /// The frame the stroke is on.
            ///
            /// Without it, the frame the composition is looked at.
            frame: Option<Number>,
            /// The radius of the disc the stroke sweeps, in pixels.
            ///
            /// Without it, ten.
            radius: Option<Number>,
            /// The object the stroke belongs to.
            ///
            /// Without it, the first.
            object: Option<Number>,
        },
        run: {
            let id = "fx.roto.brush".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            // The **kind**: the tree knows the foreground one.
            let kind = match &self.kind {
                Some(kind) => {
                    let wanted = kind.0.trim().to_string();
                    match kind_of(&wanted) {
                        Some(kind) => kind.to_string(),
                        None => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!("there is no kind of stroke `{wanted}`: the kinds are {}", kinds()),
                            });
                        }
                    }
                }
                None => KINDS[0].0.to_string(),
            };
            // The **points**: a list of pairs of numbers, and at least
            // one of them.
            let Some(list) = self.points.as_array() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the points of a stroke are a list of pairs of numbers".to_string(),
                });
            };
            if list.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a stroke is made of points, and this one is made of none".to_string(),
                });
            }
            let mut points: Vec<(f64, f64)> = Vec::with_capacity(list.len());
            for point in list {
                let Some(pair) = point.as_array() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "each point of a stroke is a pair of numbers".to_string(),
                    });
                };
                if pair.len() != 2 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "each point of a stroke is a pair of numbers".to_string(),
                    });
                }
                let (Some(x), Some(y)) = (pair[0].as_f64(), pair[1].as_f64()) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "each point of a stroke is a pair of numbers".to_string(),
                    });
                };
                if !x.is_finite() || !y.is_finite() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "each point of a stroke is a pair of numbers".to_string(),
                    });
                }
                points.push((x, y));
            }
            // The **radius**: refused outside its range and not held
            // at the edge of it.
            let radius = match &self.radius {
                Some(radius) => {
                    let radius = radius.0;
                    if !radius.is_finite() || radius < MIN_RADIUS || radius > MAX_RADIUS {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the radius of a stroke is between {MIN_RADIUS} and {MAX_RADIUS} pixels"
                            ),
                        });
                    }
                    radius
                }
                None => DEFAULT_RADIUS,
            };
            // The **object**: a whole number, and not one above the
            // most there is.
            let object = match &self.object {
                Some(object) => {
                    let object = object.0;
                    if !object.is_finite() || object.fract() != 0.0 || object < 0.0
                        || object > MAX_OBJECT as f64
                    {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the object of a stroke is a whole number, and not more than {MAX_OBJECT}"),
                        });
                    }
                    object as u32
                }
                None => 0,
            };
            // The **frame**: inside the layer.
            let (first, last) = frames_of(session, layer).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the layer `{layer}` is in no composition"),
            })?;
            let frame = match &self.frame {
                Some(frame) => {
                    let frame = frame.0;
                    if !frame.is_finite() || frame.fract() != 0.0 || frame < 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the frame of a stroke is a whole number of frames".to_string(),
                        });
                    }
                    frame as u64
                }
                None => {
                    // Without one, the frame the composition is looked
                    // at.
                    let comp = comp_of(session, layer).unwrap_or(0);
                    session
                        .document()
                        .node(comp)
                        .and_then(|node| node.data.get("time").and_then(Value::as_u64))
                        .unwrap_or(first)
                }
            };
            if frame < first || frame > last {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the frame {frame} is outside the layer ({first}–{last})"),
                });
            }
            let stroke = Stroke { kind, frame, radius, points, object };
            let mut strokes = strokes_of(node);
            strokes.push(stroke.clone());
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            let mut props = node.data.get("props").cloned().unwrap_or(json!({}));
            props[ROTO] = json!({
                STROKES: strokes.iter().map(Stroke::to_json).collect::<Vec<Value>>(),
            });
            node.data["props"] = props;
            Ok(Outcome::changed(format!("the layer `{layer}` has a stroke of {} point/points", stroke.points.len()))
                .with_data(json!({
                    "layer": layer,
                    "kind": stroke.kind,
                    "frame": stroke.frame,
                    "radius": stroke.radius,
                    "object": stroke.object,
                    "points": stroke.points.len(),
                    "strokes": strokes.len(),
                })))

        }
    }

    /// The **segmentation** of a layer: the **region** its strokes
    /// name.
    ///
    /// The region is **derived** — it is worked out from the strokes
    /// every time it is asked for — and it is the smallest convex
    /// shape that holds every disc the strokes sweep.
    ///
    /// A layer with no foreground stroke has **no** region: that is the
    /// absence of a region and not a region of nothing.
    ///
    /// The answer says the **base frame** — the first frame a stroke
    /// was painted at — the **span** — the frames the object covers —
    /// the **objects** the strokes name, and whether the region is the
    /// layer's **object matte**.
    fx.roto.segment {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The layer the region is read from.
            layer: NodeRef,
            /// The object the region is read for.
            ///
            /// Without it, the first object.
            object: Option<Number>,
        },
        run: {
            let id = "fx.roto.segment".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let strokes = strokes_of(node);
            let objects = objects_of(&strokes);
            let object = match &self.object {
                Some(object) => {
                    let object = object.0;
                    if !object.is_finite() || object.fract() != 0.0 || object < 0.0
                        || object > MAX_OBJECT as f64
                    {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("the object of a region is a whole number, and not more than {MAX_OBJECT}"),
                        });
                    }
                    object as u32
                }
                None => objects.first().copied().unwrap_or(0),
            };
            let region = region_of(&strokes, object);
            // The **base frame** and the **span**: the frames the
            // object covers, grown either side of the frames it was
            // painted at.
            let frames: Vec<u64> = strokes
                .iter()
                .filter(|stroke| stroke.object == object && stroke.kind == KINDS[0].0)
                .map(|stroke| stroke.frame)
                .collect();
            let base = frames.iter().copied().min();
            let last = frames.iter().copied().max();
            let (first, end) = frames_of(session, layer).unwrap_or((0, 0));
            let span = match (base, last) {
                (Some(base), Some(last)) => {
                    Some((base.saturating_sub(SPAN).max(first), last.saturating_add(SPAN).min(end)))
                }
                _ => None,
            };
            let matte = object_matte_of(node);
            Ok(Outcome::new(format!("the region of the layer `{layer}`")).with_data(json!({
                "layer": layer,
                "object": object,
                "region": region.map(|region| json!({
                    "vertices": region.iter().map(|(x, y)| json!([x, y])).collect::<Vec<Value>>(),
                })),
                "objects": objects,
                "strokes": strokes.len(),
                "base": base,
                "last": last,
                "span": span.map(|(start, end)| json!([start, end])),
                "matte": matte.as_ref().map(|(object, mode)| json!({ "object": object, "mode": mode })),
                "is_matte": matte.map(|(object, _)| object) == Some(object),
            })))

        }
    }

    /// Make the **object matte** of a layer: the region the strokes
    /// name is the matte of the layer.
    ///
    /// The layer must have a **region**: a matte of a region that is
    /// not there is a matte of nothing.
    ///
    /// The mode is `Alpha` or `Alpha Inverted` — a region has an alpha
    /// and no luma, so the other two modes of a layer's matte are
    /// **refused by name**.
    fx.matte.object {
        area: "fx",
        layer: "fx",
        icon: "mask",
        mutates,
        undoable,
        params: {
            /// The layer the matte goes on.
            layer: NodeRef,
            /// The object whose region is the matte.
            ///
            /// Without it, the first.
            object: Option<Number>,
            /// The mode the matte is used in. Without it, `Alpha`.
            mode: Option<Text>,
        },
        run: {
            let id = "fx.matte.object".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let strokes = strokes_of(node);
            let objects = objects_of(&strokes);
            let object = match &self.object {
                Some(object) => {
                    let object = object.0;
                    if !object.is_finite() || object.fract() != 0.0 || object < 0.0
                        || object > MAX_OBJECT as f64
                    {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the object of a matte is a whole number, and not more than {MAX_OBJECT}"),
                        });
                    }
                    object as u32
                }
                None => objects.first().copied().unwrap_or(0),
            };
            if region_of(&strokes, object).is_none() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the layer `{layer}` has no region for the object {object} to be its matte"),
                });
            }
            let mode = match &self.mode {
                Some(mode) => {
                    let wanted = mode.0.trim().to_string();
                    match OBJECT_MODES.iter().find(|known| known.eq_ignore_ascii_case(&wanted)).copied() {
                        Some(mode) => mode.to_string(),
                        None => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!(
                                    "there is no mode `{wanted}`: a region has an alpha and no luma, and the modes are {}",
                                    object_modes()
                                ),
                            });
                        }
                    }
                }
                None => OBJECT_MODES[0].to_string(),
            };
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["object_matte"] = json!({ "object": object, "mode": mode });
            Ok(Outcome::changed(format!("the region of the object {object} is the matte of the layer `{layer}`"))
                .with_data(json!({ "layer": layer, "object": object, "mode": mode })))

        }
    }

    /// Take the **object matte** away from a layer.
    ///
    /// A layer with no object matte is a layer with no object matte,
    /// and that is the tree's own: the absence is the absence.
    fx.matte.object.delete {
        area: "fx",
        layer: "fx",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The layer the matte is taken away from.
            layer: NodeRef,
        },
        run: {
            let id = "fx.matte.object.delete".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let had = object_matte_of(node)
                .map(|(object, mode)| json!({ "object": object, "mode": mode }));
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["object_matte"] = Value::Null;
            Ok(Outcome::changed(format!("the layer `{layer}` has no object matte"))
                .with_data(json!({ "layer": layer, "matte": had })))

        }
    }
}
