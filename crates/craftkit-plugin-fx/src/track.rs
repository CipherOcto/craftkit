//! The **track** of a layer: a thing that moves, and the motion that
//! undoes it.
//!
//! A layer may be **tracked**: a person says where a feature was on
//! each frame, and the tree works out the **motion** — how the feature
//! moved — and, on request, the **correction** that undoes it.
//!
//! # What is stored and what is derived
//!
//! A **track** is a group in the layer's property tree, under `tracks`.
//! It holds the **kind** of the track, the **target** it moves, whether
//! the **rotation** and the **scale** are followed, and its **points**.
//!
//! A **point** holds two animated properties: its **centre** — where
//! the feature was on each frame — and its **confidence** — how sure
//! the measurement is, as a percentage. Both are the tree's own
//! animated properties, so they are read and written by the tree's own
//! commands.
//!
//! The **motion** is **derived**: it is worked out from the points'
//! centres every time it is asked for, and it changes when a
//! measurement changes.
//!
//! # The motion
//!
//! The motion of a frame is the **transform** that takes the feature
//! from where it was on the first measured frame to where it is on that
//! frame. How much of a transform it is depends on how many **points**
//! the track has:
//!
//! - **one point** — the motion is a **translation**: the feature
//!   moved, and nothing says how it turned;
//! - **two points** — the motion is a **similarity**: a translation, a
//!   rotation and a scale.
//!
//! And how many points a track has is **derived from the track**: a
//! track that follows the rotation or the scale has two points, and a
//! track that follows only the position has one. That is the upstream's
//! own rule, and it is here.
//!
//! # The correction
//!
//! A **stabilisation** is the **inverse** of the motion: it puts the
//! feature back where it was. A **transform** is the motion itself: it
//! moves another layer with the feature.
//!
//! # What the port found
//!
//! - **The upstream follows a point in the picture** and finds it again
//!   on the next frame with a matcher. Here a point is a **centre** and
//!   a **confidence**, and they are **given**: the tree has no picture
//!   to match in, and so the measurement is a fact and the motion is
//!   worked out from it.
//! - **The upstream's confidence has four actions** — continue, stop,
//!   extrapolate, adapt — and the default is adapt. Here the same four
//!   and the same default, and the tree says what each of them does to
//!   a frame it does not trust.
//! - **The upstream's tracker has a kind, and the kind says how many
//!   points it has** — an affine one has three and a perspective one
//!   has four. Here the tree knows the two kinds it can fit — a
//!   translation and a similarity — and the other kinds are **refused**
//!   by name.
//! - **The upstream's stabilisation applies to the tracked layer** and
//!   every other kind needs a **motion target**. Here the same: a
//!   stabilisation is of the layer that is tracked, and a transform
//!   needs a target named.
//! - **The upstream clamps its options** — the blur, the threshold, the
//!   sizes of the feature — where the tree **refuses** them.
//!
//! # What it does not do
//!
//! - **Nothing is matched and nothing is searched**: there is no
//!   picture here, and the tree does not pretend to have found
//!   anything.
//! - **There is no corner pin and no perspective**: the tree fits a
//!   translation and a similarity, and it says so.
//! - **The upstream's status — tracked, adapted, extrapolated,
//!   stopped — is not stored**: only the confidence is, and the status
//!   is worked out from it.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{self, Value, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

use crate::keys::{Ease, Interp, Key, keys_of, with_keys};
use crate::layer_time::{length_of, points_of};
use crate::styles::comp_of;

/// The group the **tracks** are in.
const TRACKS: &str = "tracks";

/// The **kinds** of track the tree knows.
///
/// The tree knows the two whose motion it can work out: a
/// **stabilisation**, which undoes the motion, and a **transform**,
/// which moves another layer with it.
const KINDS: [&str; 2] = ["stabilise", "transform"];

/// The **kinds** there are, for the refusal that names them.
fn kinds() -> String {
    KINDS.join(", ")
}

/// The **actions** the tree takes when a measurement is not trusted.
///
/// The upstream's four, and the upstream's default.
const ACTIONS: [&str; 4] = ["continue", "stop", "adapt", "extrapolate"];

/// The **actions** there are, for the refusal that names them.
fn actions() -> String {
    ACTIONS.join(", ")
}

/// The **least** a confidence may be, as a percentage.
const MIN_CONFIDENCE: f64 = 0.0;

/// The **most** a confidence may be, as a percentage.
const MAX_CONFIDENCE: f64 = 100.0;

/// The **confidence** a measurement has when the caller names none.
const FULL_CONFIDENCE: f64 = 100.0;

/// The **least** a threshold may be, as a percentage.
const MIN_THRESHOLD: f64 = 0.0;

/// The **most** a threshold may be, as a percentage.
const MAX_THRESHOLD: f64 = 100.0;

/// The **threshold** a track has when it names none.
const DEFAULT_THRESHOLD: f64 = 80.0;

/// A **track** of a layer.
#[derive(Debug, Clone, PartialEq)]
struct Track {
    /// The kind of the track: `stabilise` or `transform`.
    kind: String,
    /// The layer the track moves, when it is not the tracked one.
    target: Option<u64>,
    /// Whether the rotation is followed.
    rotation: bool,
    /// Whether the scale is followed.
    scale: bool,
    /// What happens to a frame whose measurement is not trusted.
    action: String,
    /// The confidence a measurement must reach to be trusted.
    threshold: f64,
    /// The points of the track: their centres and their confidences.
    points: Vec<Point>,
}

/// A **point** of a track: where the feature was, and how sure.
#[derive(Debug, Clone, PartialEq)]
struct Point {
    /// The centre of the point, as an animated property.
    centre: Value,
    /// The confidence of the point, as an animated property.
    confidence: Value,
}

impl Point {
    /// The point as the property tree holds it.
    fn to_json(&self) -> Value {
        json!({ "centre": self.centre.clone(), "confidence": self.confidence.clone() })
    }

    /// The point the property tree holds, if it holds one.
    fn from_json(value: &Value) -> Option<Point> {
        let centre = value.get("centre")?.clone();
        let confidence = value.get("confidence").cloned().unwrap_or(Value::Null);
        Some(Point { centre, confidence })
    }
}

impl Track {
    /// The track as the property tree holds it.
    fn to_json(&self) -> Value {
        let mut track = json!({
            "kind": self.kind,
            "rotation": self.rotation,
            "scale": self.scale,
            "action": self.action,
            "threshold": self.threshold,
            "points": self.points.iter().map(Point::to_json).collect::<Vec<Value>>(),
        });
        if let Some(target) = self.target {
            track["target"] = json!(target);
        }
        track
    }

    /// The track the property tree holds, if it holds one.
    fn from_json(value: &Value) -> Option<Track> {
        let kind = value.get("kind")?.as_str()?.to_string();
        let target = value.get("target").and_then(Value::as_u64);
        let rotation = value.get("rotation").and_then(Value::as_bool).unwrap_or(false);
        let scale = value.get("scale").and_then(Value::as_bool).unwrap_or(false);
        let action = value.get("action").and_then(|action| action.as_str()).unwrap_or("adapt").to_string();
        let threshold =
            value.get("threshold").and_then(|threshold| threshold.as_f64()).unwrap_or(DEFAULT_THRESHOLD);
        let points = value
            .get("points")
            .and_then(|points| points.as_array())
            .map(|points| points.iter().filter_map(Point::from_json).collect())
            .unwrap_or_default();
        Some(Track { kind, target, rotation, scale, action, threshold, points })
    }

    /// Whether the track follows the **rotation** and the **scale**.
    ///
    /// The position is always followed. A track that follows the
    /// rotation or the scale has **two** points, and a track that
    /// follows only the position has **one**.
    fn follows(&self) -> (bool, bool) {
        (self.rotation, self.scale)
    }
}

/// The **tracks** of a layer, as the property tree holds them.
fn tracks_of(node: &Node) -> Vec<Track> {
    node.data
        .get("props")
        .and_then(|props| props.get(TRACKS))
        .and_then(|tracks| tracks.as_array())
        .map(|tracks| tracks.iter().filter_map(Track::from_json).collect())
        .unwrap_or_default()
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

/// The **measurement** of a point at a frame: where the feature was.
fn measurement_of(point: &Point, frame: u64) -> Option<(f64, f64)> {
    let keys = keys_of(&point.centre)?;
    let key = keys.iter().find(|key| key.frame == frame)?;
    let numbers: Vec<f64> = match &key.value {
        Value::Array(list) => list.iter().filter_map(Value::as_f64).collect(),
        Value::Number(number) => number.as_f64().map(|number| vec![number]).unwrap_or_default(),
        _ => Vec::new(),
    };
    if numbers.len() < 2 {
        return None;
    }
    Some((numbers[0], numbers[1]))
}

/// The **confidence** of a point at a frame, as a percentage.
fn confidence_of(point: &Point, frame: u64) -> f64 {
    let Some(keys) = keys_of(&point.confidence) else { return FULL_CONFIDENCE };
    let Some(key) = keys.iter().find(|key| key.frame == frame) else { return FULL_CONFIDENCE };
    key.value.as_f64().unwrap_or(FULL_CONFIDENCE)
}

/// The **motion** of a frame: the transform that takes the feature from
/// the first measured frame to that frame.
///
/// The motion is a **translation** when the track has one point, and a
/// **similarity** — a translation, a rotation and a scale — when it has
/// two.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Motion {
    /// How far the feature moved, in the layer's own space.
    translation: (f64, f64),
    /// How far it turned, in degrees.
    rotation: f64,
    /// How much it grew, as a factor: one is the same.
    scale: f64,
}

impl Motion {
    /// The motion that is nothing: the feature did not move.
    fn none() -> Motion {
        Motion { translation: (0.0, 0.0), rotation: 0.0, scale: 1.0 }
    }

    /// The motion that **undoes** this one.
    ///
    /// The motion takes a point to `scale · rotation · point +
    /// translation`, and the inverse takes it back: it undoes the
    /// rotation, the scale and the translation, in that order.
    fn inverse(self) -> Motion {
        let scale = if self.scale == 0.0 { 1.0 } else { 1.0 / self.scale };
        let angle = self.rotation.to_radians();
        let (sin, cos) = angle.sin_cos();
        let (x, y) = self.translation;
        Motion {
            translation: (-scale * (cos * x + sin * y), -scale * (-sin * x + cos * y)),
            rotation: -self.rotation,
            scale,
        }
    }
}

/// The **motion** between two sets of centres.
fn motion_of(before: &[(f64, f64)], after: &[(f64, f64)]) -> Option<Motion> {
    if before.len() != after.len() || before.is_empty() {
        return None;
    }
    if before.len() == 1 {
        return Some(Motion {
            translation: (after[0].0 - before[0].0, after[0].1 - before[0].1),
            rotation: 0.0,
            scale: 1.0,
        });
    }
    // Two points: the distance between them says the scale, and the
    // angle between them says the rotation.
    let (bx, by) = (before[1].0 - before[0].0, before[1].1 - before[0].1);
    let (ax, ay) = (after[1].0 - after[0].0, after[1].1 - after[0].1);
    let before_length = (bx * bx + by * by).sqrt();
    let after_length = (ax * ax + ay * ay).sqrt();
    if before_length == 0.0 || after_length == 0.0 {
        return None;
    }
    let scale = after_length / before_length;
    let rotation = (ay.atan2(ax) - by.atan2(bx)).to_degrees();
    let angle = rotation.to_radians();
    let (sin, cos) = angle.sin_cos();
    let (x, y) = (before[0].0, before[0].1);
    let translation =
        (after[0].0 - (scale * (cos * x - sin * y)), after[0].1 - (scale * (sin * x + cos * y)));
    Some(Motion { translation, rotation, scale })
}

/// The **correction** of a track, frame by frame.
///
/// The correction is the motion for a **transform** and the inverse of
/// the motion for a **stabilisation**.
fn correction_of(track: &Track, frames: &[u64], trusted: &[bool]) -> Vec<Option<Motion>> {
    let mut out: Vec<Option<Motion>> = Vec::with_capacity(frames.len());
    let mut stopped = false;
    for (index, is_trusted) in trusted.iter().enumerate() {
        // A track that has **stopped** takes no correction from here
        // on.
        if stopped {
            out.push(None);
            continue;
        }
        // A frame that is not trusted takes the correction of the frame
        // before it, unless the track's action says otherwise.
        if !is_trusted {
            match track.action.as_str() {
                "stop" => {
                    stopped = true;
                    out.push(None);
                }
                "continue" => out.push(correction_at(track, frames, index)),
                _ => out.push(out.last().cloned().flatten()),
            }
            continue;
        }
        out.push(correction_at(track, frames, index));
    }
    out
}

/// The correction of one frame, worked out from the centres.
fn correction_at(track: &Track, frames: &[u64], index: usize) -> Option<Motion> {
    let first = frames.first().copied()?;
    let centres_of = |frame: u64| -> Option<Vec<(f64, f64)>> {
        let mut centres: Vec<(f64, f64)> = Vec::with_capacity(track.points.len());
        for point in &track.points {
            centres.push(measurement_of(point, frame)?);
        }
        Some(centres)
    };
    let before = centres_of(first)?;
    let after = centres_of(frames[index])?;
    let motion = motion_of(&before, &after)?;
    Some(if track.kind == "transform" { motion } else { motion.inverse() })
}

commands! {
    /// Put a **track** on a layer.
    ///
    /// A track is a **kind** — `stabilise` or `transform` — and the
    /// number of **points** it has follows from it: a track that
    /// follows the rotation or the scale has two points, and a track
    /// that follows only the position has one.
    ///
    /// A **stabilisation** is of the layer that is tracked, and a
    /// **transform** needs a **target**: the layer it moves.
    ///
    /// The kinds the tree does not fit — a corner pin, a perspective —
    /// are **refused by name**.
    fx.track.add {
        area: "fx",
        layer: "fx",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The layer the track is on.
            layer: NodeRef,
            /// The kind of the track: `stabilise` or `transform`.
            kind: Text,
            /// The layer the track moves.
            ///
            /// Needed by a `transform`, and refused by a `stabilise`.
            target: Option<NodeRef>,
            /// Whether the rotation is followed.
            rotation: Option<Bool>,
            /// Whether the scale is followed.
            scale: Option<Bool>,
            /// What happens to a frame whose measurement is not trusted:
            /// `continue`, `stop`, `adapt` or `extrapolate`.
            ///
            /// Without it, `adapt`.
            action: Option<Text>,
            /// The confidence a measurement must reach to be trusted, as
            /// a percentage.
            ///
            /// Without it, eighty.
            threshold: Option<Number>,
        },
        run: {
            let id = "fx.track.add".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let wanted = self.kind.0.trim().to_lowercase();
            let Some(kind) = KINDS.iter().find(|kind| **kind == wanted).copied() else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no kind of track `{}`: the kinds are {}", self.kind.0.trim(), kinds()),
                });
            };
            let rotation = self.rotation.map(|rotation| rotation.0).unwrap_or(false);
            let scale = self.scale.map(|scale| scale.0).unwrap_or(false);
            // The **action**: one of the four, and the default is the
            // one the upstream has.
            let action = match &self.action {
                Some(action) => {
                    let wanted = action.0.trim().to_lowercase();
                    if !ACTIONS.contains(&wanted.as_str()) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "there is no action `{}`: the actions are {}",
                                action.0.trim(),
                                actions()
                            ),
                        });
                    }
                    wanted
                }
                None => "adapt".to_string(),
            };
            // The **threshold**: a percentage, and not one outside the
            // range.
            let threshold = match &self.threshold {
                Some(threshold) => {
                    let threshold = threshold.0;
                    if !threshold.is_finite()
                        || threshold < MIN_THRESHOLD
                        || threshold > MAX_THRESHOLD
                    {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the threshold of a track is between {MIN_THRESHOLD} and {MAX_THRESHOLD} per cent"
                            ),
                        });
                    }
                    threshold
                }
                None => DEFAULT_THRESHOLD,
            };
            // The **target**: a stabilisation is of the tracked layer,
            // and a transform needs one named.
            let target = match (&self.target, kind) {
                (Some(_target), "stabilise") => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a stabilisation is of the layer that is tracked".to_string(),
                    });
                }
                (Some(target), _) => {
                    let target = target.0;
                    the_layer(session, &id, target)?;
                    Some(target)
                }
                (None, "transform") => {
                    return Err(EngineError::Failed {
                        id,
                        message: "a transform moves another layer, and its target has to be named".to_string(),
                    });
                }
                (None, _) => None,
            };
            // The **points**: two when the rotation or the scale is
            // followed, and one when it is not.
            let count = if rotation || scale { 2 } else { 1 };
            let points: Vec<Point> = (0..count)
                .map(|_| Point { centre: json!({}), confidence: json!({}) })
                .collect();
            let track = Track {
                kind: kind.to_string(),
                target,
                rotation,
                scale,
                action,
                threshold,
                points,
            };
            let mut tracks = tracks_of(node);
            tracks.push(track);
            write_tracks(session, layer, &tracks)?;
            Ok(Outcome::changed(format!("the layer `{layer}` has a {kind} track"))
                .with_data(json!({ "layer": layer, "kind": kind, "points": count })))

        }
    }

    /// **Measure** a point of a track on a frame.
    ///
    /// The measurement is the **centre** of the feature on that frame
    /// and, without it, the **confidence** is a hundred per cent.
    ///
    /// The frame is inside the layer, the centre is a pair of numbers,
    /// and the confidence is a percentage.
    fx.track.analysis {
        area: "fx",
        layer: "fx",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The layer the track is on.
            layer: NodeRef,
            /// Which track is measured.
            ///
            /// Without it, the first.
            track: Option<Number>,
            /// Which point of the track is measured.
            ///
            /// Without it, the first.
            point: Option<Number>,
            /// The frame the measurement is on.
            frame: Number,
            /// Where the feature was.
            centre: serde_json::Value,
            /// How sure the measurement is, as a percentage.
            confidence: Option<Number>,
        },
        run: {
            let id = "fx.track.analysis".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let mut tracks = tracks_of(node);
            let index = index_of(&self.track, tracks.len(), "track", &id)?;
            // The **frame**: a whole number, inside the layer.
            let frame = self.frame.0;
            if !frame.is_finite() || frame.fract() != 0.0 || frame < 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the frame of a measurement is a whole number of frames".to_string(),
                });
            }
            let frame = frame as u64;
            let (first, last) = frames_of(session, layer).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the layer `{layer}` is in no composition"),
            })?;
            if frame < first || frame > last {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the frame {frame} is outside the layer ({first}–{last})"),
                });
            }
            // The **centre**: a pair of numbers.
            let Some(pair) = self.centre.as_array() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the centre of a measurement is a pair of numbers".to_string(),
                });
            };
            if pair.len() != 2 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the centre of a measurement is a pair of numbers".to_string(),
                });
            }
            let (Some(x), Some(y)) = (pair[0].as_f64(), pair[1].as_f64()) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the centre of a measurement is a pair of numbers".to_string(),
                });
            };
            if !x.is_finite() || !y.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the centre of a measurement is a pair of numbers".to_string(),
                });
            }
            // The **confidence**: a percentage, and not one outside the
            // range.
            let confidence = match &self.confidence {
                Some(confidence) => {
                    let confidence = confidence.0;
                    if !confidence.is_finite()
                        || confidence < MIN_CONFIDENCE
                        || confidence > MAX_CONFIDENCE
                    {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the confidence of a measurement is between {MIN_CONFIDENCE} and {MAX_CONFIDENCE} per cent"
                            ),
                        });
                    }
                    confidence
                }
                None => FULL_CONFIDENCE,
            };
            let point = index_of(&self.point, tracks[index].points.len(), "point", &id)?;
            // The measurement is an ordinary **keyframe** of the
            // point's centre, and of its confidence.
            let track = &mut tracks[index];
            let centre = set_key(&track.points[point].centre, frame, json!([x, y]));
            let confidence_value = set_key(&track.points[point].confidence, frame, json!(confidence));
            track.points[point].centre = centre;
            track.points[point].confidence = confidence_value;
            write_tracks(session, layer, &tracks)?;
            Ok(Outcome::changed(format!("the point {point} of the track {index} is measured on the frame {frame}"))
                .with_data(json!({
                    "layer": layer,
                    "track": index,
                    "point": point,
                    "frame": frame,
                    "centre": [x, y],
                    "confidence": confidence,
                })))

        }
    }

    /// **Stabilise** a layer: the correction that undoes the motion.
    ///
    /// The correction is written onto the **target** — the layer that
    /// is tracked, for a stabilisation, and the layer that was named,
    /// for a transform — as **keyframes** of its position, and of its
    /// rotation and its scale when the track follows them.
    ///
    /// A track with **no measurement** has no correction, and one that
    /// has not been measured is **refused**.
    ///
    /// A measurement whose **confidence** is under the track's
    /// threshold is not trusted, and the track's **action** says what
    /// happens to it: `continue` uses it as it is, `stop` ends the
    /// track there, `adapt` carries the correction of the frame before
    /// it on, and `extrapolate` does that and carries the motion on
    /// past the last measurement as well.
    fx.track.stabilise {
        area: "fx",
        layer: "fx",
        icon: "path",
        mutates,
        undoable,
        params: {
            /// The layer the track is on.
            layer: NodeRef,
            /// Which track is stabilised.
            ///
            /// Without it, the first.
            track: Option<Number>,
        },
        run: {
            let id = "fx.track.stabilise".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let tracks = tracks_of(node);
            let index = index_of(&self.track, tracks.len(), "track", &id)?;
            let track = &tracks[index];
            let target = match track.kind.as_str() {
                "transform" => track.target.ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: "a transform moves another layer, and its target has to be named".to_string(),
                })?,
                _ => layer,
            };
            let (rotation, scale) = track.follows();
            // The **measurements**: the frames the track has, and how
            // far it is trusted on each of them.
            let mut frames: Vec<u64> = Vec::new();
            let mut trusted: Vec<bool> = Vec::new();
            let threshold = track.threshold;
            for point in &track.points {
                let Some(keys) = keys_of(&point.centre) else { continue };
                for key in keys {
                    if !frames.contains(&key.frame) {
                        frames.push(key.frame);
                        trusted.push(false);
                    }
                }
            }
            frames.sort_unstable();
            if frames.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the track {index} of the layer `{layer}` has no measurement yet"),
                });
            }
            trusted.clear();
            for frame in &frames {
                let confidence = track
                    .points
                    .iter()
                    .map(|point| confidence_of(point, *frame))
                    .fold(FULL_CONFIDENCE, f64::min);
                trusted.push(confidence >= threshold);
            }
            // An **extrapolating** track carries its motion on past the
            // last measurement, to the end of the layer.
            if track.action == "extrapolate" {
                let Some(last_measured) = frames.last().copied() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the track {index} of the layer `{layer}` has no measurement yet"),
                    });
                };
                let (_, last_frame) = frames_of(session, layer).unwrap_or((0, last_measured));
                let mut extra: Vec<u64> = Vec::new();
                for frame in (last_measured + 1)..=last_frame.max(last_measured) {
                    extra.push(frame);
                }
                frames.extend(extra);
                trusted.resize(frames.len(), false);
            }
            let corrections = correction_of(track, &frames, &trusted);
            // The **keyframes** of the correction.
            let mut positions: Vec<Value> = Vec::new();
            let mut rotations: Vec<Value> = Vec::new();
            let mut scales: Vec<Value> = Vec::new();
            for correction in &corrections {
                let motion = correction.unwrap_or_else(Motion::none);
                positions.push(json!([motion.translation.0, motion.translation.1]));
                rotations.push(json!(motion.rotation));
                scales.push(json!(motion.scale * 100.0));
            }
            let correction = Correction {
                frames: frames.clone(),
                positions,
                rotations,
                scales,
                rotation,
                scale,
            };
            write_motion(session, target, &correction)?;
            Ok(Outcome::changed(format!("the track {index} of the layer `{layer}` is stabilised on the layer `{target}`"))
                .with_data(json!({
                    "layer": layer,
                    "track": index,
                    "target": target,
                    "frames": frames,
                    "trusted": trusted,
                })))

        }
    }

    /// Read the **tracks** of a layer.
    ///
    /// The tracks and their points are **derived** from the property
    /// tree, and so are the measurements: what is read here is what
    /// the tree holds.
    fx.track.get {
        area: "fx",
        layer: "fx",
        icon: "list",
        params: {
            /// The layer the tracks are read from.
            layer: NodeRef,
        },
        run: {
            let id = "fx.track.get".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let tracks = tracks_of(node);
            let read: Vec<Value> = tracks
                .iter()
                .enumerate()
                .map(|(index, track)| {
                    let points: Vec<Value> = track
                        .points
                        .iter()
                        .map(|point| {
                            let frames: Vec<u64> = keys_of(&point.centre)
                                .map(|keys| keys.iter().map(|key| key.frame).collect())
                                .unwrap_or_default();
                            json!({
                                "frames": frames,
                                "confidence": keys_of(&point.confidence)
                                    .map(|keys| keys.iter().map(|key| key.value.clone()).collect::<Vec<Value>>())
                                    .unwrap_or_default(),
                            })
                        })
                        .collect();
                    json!({
                        "track": index,
                        "kind": track.kind,
                        "target": track.target,
                        "rotation": track.rotation,
                        "scale": track.scale,
                        "points": points,
                    })
                })
                .collect();
            Ok(Outcome::new(format!("the tracks of the layer `{layer}`")).with_data(json!({
                "layer": layer,
                "tracks": read,
            })))

        }
    }
}

/// The **index** a number names, if it names one there are.
fn index_of(number: &Option<Number>, count: usize, what: &str, id: &str) -> Result<usize, EngineError> {
    match number {
        Some(number) => {
            let number = number.0;
            if !number.is_finite() || number.fract() != 0.0 || number < 1.0 || number as usize > count {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("there is no {what} {number} here"),
                });
            }
            Ok(number as usize - 1)
        }
        None => Ok(0),
    }
}

/// The **keyframe** of a property at a frame, set.
fn set_key(value: &Value, frame: u64, new: Value) -> Value {
    let mut keys = keys_of(value).unwrap_or_default();
    let key = Key {
        frame,
        value: new.clone(),
        interp: Interp::Linear,
        ease: Ease::default(),
        in_interp: Interp::Linear,
        in_ease: Ease::default(),
        auto: false,
        continuous: false,
        spatial_in: None,
        spatial_out: None,
    };
    match keys.iter_mut().find(|key| key.frame == frame) {
        Some(held) => held.value = new,
        None => keys.push(key),
    }
    keys.sort_by_key(|key| key.frame);
    with_keys(value, &keys)
}

/// The **tracks** of a layer, written back.
fn write_tracks(session: &mut Session, layer: u64, tracks: &[Track]) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(layer) else {
        return Err(EngineError::Failed {
            id: "fx.track.add".to_string(),
            message: format!("there is no layer `{layer}`"),
        });
    };
    let mut props = node.data.get("props").cloned().unwrap_or(json!({}));
    props[TRACKS] = Value::Array(tracks.iter().map(Track::to_json).collect());
    node.data["props"] = props;
    Ok(())
}

/// The **correction** of a track: what is written onto the target.
struct Correction {
    /// The frames the correction is on.
    frames: Vec<u64>,
    /// The position of the correction on each frame.
    positions: Vec<Value>,
    /// The rotation of the correction on each frame.
    rotations: Vec<Value>,
    /// The scale of the correction on each frame.
    scales: Vec<Value>,
    /// Whether the rotation is followed.
    rotation: bool,
    /// Whether the scale is followed.
    scale: bool,
}

/// The **correction**, written onto the target's transform.
fn write_motion(session: &mut Session, target: u64, correction: &Correction) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(target) else {
        return Err(EngineError::Failed {
            id: "fx.track.stabilise".to_string(),
            message: format!("there is no layer `{target}`"),
        });
    };
    let mut props = node.data.get("props").cloned().unwrap_or(json!({}));
    let mut write = |name: &str, values: &[Value]| {
        let mut keys: Vec<Key> = Vec::with_capacity(values.len());
        for (index, frame) in correction.frames.iter().enumerate() {
            keys.push(Key {
                frame: *frame,
                value: values[index].clone(),
                interp: Interp::Linear,
                ease: Ease::default(),
                in_interp: Interp::Linear,
                in_ease: Ease::default(),
                auto: false,
                continuous: false,
                spatial_in: None,
                spatial_out: None,
            });
        }
        let path = crate::parse_path(&format!("transform/{name}"));
        let current = crate::get_at(&props, &path).cloned().unwrap_or(json!({}));
        let value = with_keys(&current, &keys);
        let _ = crate::set_at(&mut props, &path, value);
    };
    write("position", &correction.positions);
    if correction.rotation {
        write("rotation", &correction.rotations);
    }
    if correction.scale {
        write("scale", &correction.scales);
    }
    node.data["props"] = props;
    Ok(())
}
