//! The **camera**: what is on screen, and how much of it.
//!
//! # The problem this solves
//!
//! Every application with a canvas has a camera: a zoom, a scroll, and
//! the rules that keep them sane. Without one, each canvas invents its
//! own, and two canvases in the same program scroll differently, zoom
//! differently, and fight over the wheel.
//!
//! The tree this replaces has a rule about it — **one set of camera
//! controls**, one module that owns them, with its own caps, and every
//! canvas goes through it — and v2 had no camera at all, so the rule had
//! nothing to hold.
//!
//! # What a camera is
//!
//! A **zoom** (a factor) and an **offset** (the scroll, in the world's
//! own units), and beside them a **six-degree** camera: an eye that
//! orbits a target. Both are **one type** — a camera either has an orbit
//! of its own or it has not — and each has its **own caps**: the planar
//! camera clamps its zoom, and the six-degree camera refuses a distance
//! past its caps rather than clamping it.
//!
//! # The rules
//!
//! - the zoom is **capped**: it is between [`Camera::MIN_ZOOM`] and
//!   [`Camera::MAX_ZOOM`], and a zoom outside that is **clamped** rather
//!   than refused. A wheel event can send anything, and a camera that
//!   refuses to move is a camera that feels broken;
//! - the offset is **not** capped: a document may be scrolled anywhere,
//!   and the cap that matters is the zoom's;
//! - the camera is **not** part of what the undo restores: scrolling is
//!   not an edit, and an undo that scrolls the view is a surprise.
//!
//! The camera is a **value**. A front end owns one, asks it where to
//! draw, and gives it the wheel. Two canvases that share a camera scroll
//! together, and two that do not, do not.

use craftkit_derive::Command;

use crate::document::{Point, Rect};
use crate::serde_json::{Map, Value as Json, json};
use crate::{EngineError, Number, Outcome, Session};

/// A camera: a zoom and an offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// How much is magnified.
    zoom: f64,
    /// Where the middle of the screen is, in the world's units.
    offset: Point,
    /// The six-degree camera's orbit, when this camera is one.
    orbit: Option<SixDof>,
}

/// A **six-degree camera**: an eye that orbits a target.
///
/// The six degrees are the three coordinates of the **target** the camera
/// looks at and the three turns that place the eye around it: a **yaw**
/// about the reference frame's up, a **pitch** above that frame's plane
/// and a **roll** about the view's own direction. The **distance** from
/// the target to the eye is the camera's zoom.
///
/// The **eye** is derived from those numbers every time it is asked for;
/// it is never stored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SixDof {
    /// Where the camera looks.
    target: [f64; 3],
    /// The turn about the reference frame's up, in radians.
    yaw: f64,
    /// The elevation above the reference frame's plane, in radians.
    pitch: f64,
    /// The turn about the view's own direction, in radians.
    roll: f64,
    /// How far the eye is from the target.
    distance: f64,
    /// The up direction the rotation is measured in.
    reference: [f64; 3],
}

impl Default for SixDof {
    fn default() -> Self {
        SixDof::new()
    }
}

impl SixDof {
    /// The reference frame a camera starts in: the world's up.
    const WORLD_UP: [f64; 3] = [0.0, 0.0, 1.0];

    /// The distance a camera starts at.
    const START_DISTANCE: f64 = 10.0;

    /// A six-degree camera at the start: the origin in its target, no
    /// turn, and ten units along the reference frame's first axis.
    pub fn new() -> Self {
        SixDof {
            target: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            distance: Self::START_DISTANCE,
            reference: Self::WORLD_UP,
        }
    }

    /// Where the camera looks.
    pub fn target(&self) -> [f64; 3] {
        self.target
    }

    /// The turn about the reference frame's up, in radians.
    pub fn yaw(&self) -> f64 {
        self.yaw
    }

    /// The elevation above the reference frame's plane, in radians.
    pub fn pitch(&self) -> f64 {
        self.pitch
    }

    /// The turn about the view's own direction, in radians.
    pub fn roll(&self) -> f64 {
        self.roll
    }

    /// How far the eye is from the target.
    pub fn distance(&self) -> f64 {
        self.distance
    }

    /// The up direction the rotation is measured in.
    pub fn reference(&self) -> [f64; 3] {
        self.reference
    }

    /// Where the **eye** is, derived from the target, the turns and the
    /// distance.
    ///
    /// The reference frame gives the up and a first axis in its plane; the
    /// eye stands at the target plus the distance along the turn of those
    /// axes by the yaw and the pitch. A reference frame that is zero has
    /// no direction to turn about, and the eye is left on the target.
    pub fn eye(&self) -> [f64; 3] {
        let Some(up) = unit(self.reference) else {
            return self.target;
        };
        let seed = if up[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let Some(first) = unit(away(seed, scaled(up, dot(seed, up)))) else {
            return self.target;
        };
        let second = crossed(up, first);
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let mut across = [0.0f64; 3];
        for (slot, value) in across.iter_mut().enumerate() {
            *value = cos_yaw * first[slot] + sin_yaw * second[slot];
        }
        let mut direction = [0.0f64; 3];
        for (slot, value) in direction.iter_mut().enumerate() {
            *value = cos_pitch * across[slot] + sin_pitch * up[slot];
        }
        let mut eye = [0.0f64; 3];
        for (slot, value) in eye.iter_mut().enumerate() {
            *value = self.target[slot] + self.distance * direction[slot];
        }
        eye
    }
}

impl Default for Camera {
    fn default() -> Self {
        Camera::new()
    }
}

impl Camera {
    /// The smallest zoom: a hundredth of the world's unit.
    ///
    /// Below this a document is a smudge, and a program that lets the
    /// zoom go that far has lost the picture.
    pub const MIN_ZOOM: f64 = 0.01;

    /// The largest zoom: a hundred times the world's unit.
    ///
    /// Above this a single pixel of the world fills the screen, and the
    /// program is drawing a texture and not a document.
    pub const MAX_ZOOM: f64 = 100.0;

    /// The nearest a six-degree camera may come to its target.
    ///
    /// Below this the eye is on the thing it looks at, and the projection
    /// has nothing to stand on.
    pub const SIXDOF_MIN_DISTANCE: f64 = 0.001;

    /// The farthest a six-degree camera may stand from its target.
    ///
    /// Above this the eye is past any document a person builds, and the
    /// depth of the view is lost.
    pub const SIXDOF_MAX_DISTANCE: f64 = 10_000_000.0;

    /// The steepest pitch a six-degree camera may take: straight up.
    ///
    /// Past this the camera has turned over its own pole and the
    /// orientation is ambiguous.
    pub const SIXDOF_MAX_PITCH: f64 = std::f64::consts::FRAC_PI_2;

    /// A camera at the start: no zoom, and the world's origin in the
    /// middle.
    pub fn new() -> Self {
        Camera { zoom: 1.0, offset: Point::new(0.0, 0.0), orbit: None }
    }

    /// A **six-degree camera** at the start: the planar camera's zoom and
    /// offset, and an orbit of its own.
    pub fn sixdof() -> Self {
        Camera { zoom: 1.0, offset: Point::new(0.0, 0.0), orbit: Some(SixDof::new()) }
    }

    /// Whether this is the **six-degree** camera: a camera with an orbit
    /// of its own.
    pub fn is_sixdof(&self) -> bool {
        self.orbit.is_some()
    }

    /// The six-degree camera's orbit, when it has one.
    pub fn orbit(&self) -> Option<SixDof> {
        self.orbit
    }

    /// Put the camera on an orbit: the camera is the six-degree camera
    /// from then on.
    pub fn set_orbit(&mut self, pose: SixDof) {
        self.orbit = Some(pose);
    }

    /// How much is magnified.
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// Where the middle of the screen is, in the world's units.
    pub fn offset(&self) -> Point {
        self.offset
    }

    /// Set the zoom, within the caps.
    ///
    /// A zoom outside the caps is **clamped**: the wheel can send
    /// anything, and a camera that refuses to move feels broken.
    ///
    /// The value says whether the zoom was **held**: a caller that asks
    /// for a zoom the camera cannot give is told so. A zoom that is not
    /// a number is not a zoom at all, and the camera does not move for
    /// it.
    pub fn set_zoom(&mut self, zoom: f64) -> bool {
        let held = clamp_zoom(zoom, self.zoom);
        let clamped = zoom.is_finite() && held != zoom;
        self.zoom = held;
        clamped
    }

    /// Multiply the zoom, within the caps.
    ///
    /// This is what the wheel and the pinch do.
    pub fn zoom_by(&mut self, factor: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        self.zoom = clamp_zoom(self.zoom * factor, self.zoom);
    }

    /// **Zoom about a point of the screen.**
    ///
    /// The wheel does not zoom about the middle of the screen: it zooms
    /// about the **pointer**, and the thing under the pointer stays under
    /// the pointer. A camera that zooms about the middle makes the world
    /// slide out from under the hand, and the hand is what the person
    /// is looking at.
    ///
    /// The point is in **screen units measured from the middle**, the
    /// same way [`Camera::to_screen`] gives them and
    /// [`Camera::to_world`] takes them: the camera works out for itself
    /// which point of the world is under the pointer, and puts it back
    /// under the pointer.
    ///
    /// The zoom is **clamped** as everywhere else, and the anchor still
    /// holds: a wheel that hits the cap changes the zoom as far as it
    /// goes and not one step further.
    pub fn zoom_at(&mut self, factor: f64, at: Point) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor = self.to_world(at);
        let zoom = clamp_zoom(self.zoom * factor, self.zoom);
        self.zoom = zoom;
        self.offset = Point::new(anchor.x - at.x / zoom, anchor.y - at.y / zoom);
    }

    /// Move the camera, in the world's units.
    pub fn pan(&mut self, across: f64, down: f64) {
        if !across.is_finite() || !down.is_finite() {
            return;
        }
        self.offset = Point::new(self.offset.x + across, self.offset.y + down);
    }

    /// Put a point of the world at the middle of the screen.
    pub fn look_at(&mut self, point: Point) {
        self.offset = point;
    }

    /// Where a point of the world is on the screen.
    ///
    /// The screen's point is measured from the **middle**, so a front end
    /// that draws in its own coordinates adds its own half-width and
    /// half-height.
    pub fn to_screen(&self, point: Point) -> Point {
        Point::new((point.x - self.offset.x) * self.zoom, (point.y - self.offset.y) * self.zoom)
    }

    /// Where a point of the screen is in the world.
    ///
    /// It is the other way round, and it is what a click is: the screen
    /// point is turned back into the world. It is the way back from
    /// [`Camera::to_screen`], and the two must agree: a front end that
    /// draws with one and clicks with the other clicks on the wrong
    /// thing.
    pub fn to_world(&self, point: Point) -> Point {
        Point::new(point.x / self.zoom + self.offset.x, point.y / self.zoom + self.offset.y)
    }

    /// What part of the world is on screen.
    ///
    /// The **half** sizes are in screen units: the rectangle is what the
    /// screen shows, and the caller says how big the screen is.
    pub fn visible(&self, half_width: f64, half_height: f64) -> Rect {
        let half_width = half_width.max(0.0) / self.zoom;
        let half_height = half_height.max(0.0) / self.zoom;
        Rect::new(
            self.offset.x - half_width,
            self.offset.y - half_height,
            half_width * 2.0,
            half_height * 2.0,
        )
    }

    /// The camera that **frames** a rectangle.
    ///
    /// A picture of a document wants to show all of it: the zoom is
    /// worked out from the rectangle and the size of the picture, and
    /// the middle of the rectangle is the middle of the picture.
    ///
    /// It is a **new** camera and not a change: the camera a person is
    /// looking through is theirs, and a picture that is made for
    /// somebody else must not move it.
    ///
    /// The zoom is **clamped** as everywhere else, and a rectangle with
    /// no size in it — a document with nothing in it — is looked at
    /// with no zoom at all.
    pub fn framing(rect: Rect, width: f64, height: f64) -> Camera {
        let width = if width.is_finite() && width > 0.0 { width } else { 1.0 };
        let height = if height.is_finite() && height > 0.0 { height } else { 1.0 };
        let across = if rect.w > 0.0 && rect.w.is_finite() { width / rect.w } else { 1.0 };
        let down = if rect.h > 0.0 && rect.h.is_finite() { height / rect.h } else { 1.0 };
        let zoom = clamp_zoom(across.min(down), 1.0);
        let centre = Point::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        Camera { zoom, offset: centre, orbit: None }
    }

    /// Whether a rectangle of the world is on screen.
    ///
    /// It is a test and not a list: a front end that draws a thousand
    /// nodes asks once each, and the ones that are off screen are not
    /// drawn.
    pub fn shows(&self, rect: Rect, half_width: f64, half_height: f64) -> bool {
        let visible = self.visible(half_width, half_height);
        visible.intersects(rect)
    }
}

/// The **difference** of two vectors.
fn away(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

/// A vector **scaled** by a number.
fn scaled(vector: [f64; 3], factor: f64) -> [f64; 3] {
    [vector[0] * factor, vector[1] * factor, vector[2] * factor]
}

/// The **dot product** of two vectors.
fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

/// The **cross product** of two vectors.
fn crossed(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

/// A vector as a **unit vector**, or `None` when it is zero or not finite.
fn unit(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(vector, vector).sqrt();
    if !length.is_finite() || length <= 1e-12 {
        return None;
    }
    Some([vector[0] / length, vector[1] / length, vector[2] / length])
}

/// A **triple** of finite numbers from an object `{ "x": …, "y": …, "z": … }`.
fn triple_of(value: &Json, what: &str) -> Result<[f64; 3], String> {
    let Some(map) = value.as_object() else {
        return Err(format!("{what} is not an object with `x`, `y` and `z`"));
    };
    only_keys(map, &["x", "y", "z"], what)?;
    let mut out = [0.0f64; 3];
    for (slot, key) in ["x", "y", "z"].into_iter().enumerate() {
        let Some(number) = map.get(key).and_then(|number| number.as_f64()) else {
            return Err(format!("{what} needs a `{key}` that is a number"));
        };
        if !number.is_finite() {
            return Err(format!("the `{key}` of {what} is not a finite number: it is {number}"));
        }
        out[slot] = number;
    }
    Ok(out)
}

/// An **unknown field** of an object is refused by name.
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

/// **Orbit** the six-degree camera: its reference frame, its turns, its
/// distance and the target it looks at.
///
/// The camera is **one** type, and a camera that is orbited becomes the
/// six-degree camera with the planar camera's zoom and offset kept. A
/// rotation — a yaw, a pitch or a roll — needs a **reference frame** to
/// turn about, and a rotation without one is refused. The distance is
/// held to the six-degree camera's own caps and a distance past them is
/// **refused rather than clamped**; a pitch past straight up and an angle
/// that is not a finite number are refused too, and a refused orbit moves
/// nothing.
#[derive(Command)]
#[command(id = "camera.sixdof.orbit", area = "camera", icon = "camera", menu("View"))]
pub struct OrbitSixDof {
    /// The up direction the rotation turns about: `{ "x": …, "y": …, "z": … }`.
    ///
    /// It is needed whenever the camera is rotated, and it may not be zero.
    pub reference: Option<Json>,
    /// How far the camera turns about the reference frame's up, in radians.
    pub yaw: Option<Number>,
    /// How far the camera rises above the reference frame's plane, in radians.
    pub pitch: Option<Number>,
    /// How far the camera rolls about its view's own direction, in radians.
    pub roll: Option<Number>,
    /// How far the eye is from the target.
    pub distance: Option<Number>,
    /// Where the camera looks: `{ "x": …, "y": …, "z": … }`.
    pub target: Option<Json>,
}

impl OrbitSixDof {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "camera.sixdof.orbit";
        let fail = |message: String| EngineError::Failed { id: id.to_string(), message };
        let current = session.camera().orbit().unwrap_or_default();
        let rotating = self.yaw.is_some() || self.pitch.is_some() || self.roll.is_some();
        let given = match &self.reference {
            Some(value) => Some(triple_of(value, "the reference frame").map_err(fail)?),
            None => None,
        };
        if rotating && given.is_none() {
            return Err(fail(
                "a rotation needs a reference frame: give the up direction it turns about".to_string(),
            ));
        }
        if !rotating && given.is_none() && self.distance.is_none() && self.target.is_none() {
            return Err(fail(
                "the orbit asks for nothing: give a rotation, a distance or a target".to_string(),
            ));
        }
        let reference = match given {
            Some(reference) => {
                if unit(reference).is_none() {
                    return Err(fail(
                        "the reference frame points nowhere: its up direction is zero".to_string(),
                    ));
                }
                reference
            }
            None => current.reference(),
        };
        let yaw = self.yaw.map_or(current.yaw(), |number| number.0);
        let pitch = self.pitch.map_or(current.pitch(), |number| number.0);
        let roll = self.roll.map_or(current.roll(), |number| number.0);
        for (name, value) in [("yaw", yaw), ("pitch", pitch), ("roll", roll)] {
            if !value.is_finite() {
                return Err(fail(format!("`{name}` of an orbit is not a finite angle: it is {value}")));
            }
        }
        if pitch.abs() > Camera::SIXDOF_MAX_PITCH {
            return Err(fail(format!(
                "`pitch` of an orbit is between -{max} and {max} radians: it is {pitch}",
                max = Camera::SIXDOF_MAX_PITCH
            )));
        }
        let distance = self.distance.map_or(current.distance(), |number| number.0);
        if !distance.is_finite()
            || distance < Camera::SIXDOF_MIN_DISTANCE
            || distance > Camera::SIXDOF_MAX_DISTANCE
        {
            return Err(fail(format!(
                "the distance of an orbit is between {} and {}: it is {distance}, and a distance past a cap is refused rather than clamped",
                Camera::SIXDOF_MIN_DISTANCE,
                Camera::SIXDOF_MAX_DISTANCE
            )));
        }
        let target = match &self.target {
            Some(value) => triple_of(value, "the target").map_err(fail)?,
            None => current.target(),
        };
        let pose = SixDof { target, yaw, pitch, roll, distance, reference };
        let eye = pose.eye();
        session.camera_mut().set_orbit(pose);
        Ok(Outcome::new(format!("the camera orbits to yaw {yaw}, pitch {pitch}, roll {roll}")).with_data(
            json!({
                "yaw": yaw,
                "pitch": pitch,
                "roll": roll,
                "distance": distance,
                "target": { "x": target[0], "y": target[1], "z": target[2] },
                "reference": { "x": reference[0], "y": reference[1], "z": reference[2] },
                "eye": eye,
            }),
        ))
    }
}

/// The width of the screen a fit is worked out for when none is given.
const FIT_WIDTH: f64 = 1200.0;

/// The height of the screen a fit is worked out for when none is given.
const FIT_HEIGHT: f64 = 600.0;

/// **Fit** the camera to the whole document: the view shows all of it.
///
/// The camera is worked out by [`Camera::framing`] from the document's
/// bounds — the bounds the kinds give, so a derived place is fitted too —
/// and the size of the screen. The camera is the **session's** state and
/// the undo does not move it. A document with nothing to show is refused,
/// and a screen with no size is refused rather than clamped.
#[derive(Command)]
#[command(id = "sdk.camera.fit", area = "sdk", icon = "camera", menu("View"))]
pub struct FitCamera {
    /// How wide the screen is, in screen units.
    pub width: Option<Number>,
    /// How tall the screen is, in screen units.
    pub height: Option<Number>,
}

impl FitCamera {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "sdk.camera.fit";
        let (width, height) = screen_of(id, self.width, self.height)?;
        let Some(bounds) = session.bounds() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "the document has nothing to fit".to_string(),
            });
        };
        Ok(frame_onto(session, bounds, width, height))
    }
}

/// **Fit** the camera to the selection: the view shows the selected nodes.
///
/// The bounds are the union of the places of the selected nodes, asked of
/// the kinds the way the document's bounds are. A selection that is empty
/// is refused, and a selection whose nodes have no place is refused too.
#[derive(Command)]
#[command(id = "sdk.camera.fit.selection", area = "sdk", icon = "camera", menu("View"))]
pub struct FitSelection {
    /// How wide the screen is, in screen units.
    pub width: Option<Number>,
    /// How tall the screen is, in screen units.
    pub height: Option<Number>,
}

impl FitSelection {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "sdk.camera.fit.selection";
        let (width, height) = screen_of(id, self.width, self.height)?;
        if session.selected_ids().is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "nothing is selected".to_string(),
            });
        }
        let mut bounds: Option<Rect> = None;
        for node in session.selected_nodes() {
            let Some(rect) = session.place_of(node) else { continue };
            bounds = Some(match bounds {
                None => rect,
                Some(current) => union(current, rect),
            });
        }
        let Some(bounds) = bounds else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "the selection has no place to fit".to_string(),
            });
        };
        Ok(frame_onto(session, bounds, width, height))
    }
}

/// The screen a fit is worked out for: the size asked for, or the default.
///
/// A size the camera cannot work with is refused; it is not clamped.
fn screen_of(id: &str, width: Option<Number>, height: Option<Number>) -> Result<(f64, f64), EngineError> {
    let width = width.map_or(FIT_WIDTH, |width| width.0);
    let height = height.map_or(FIT_HEIGHT, |height| height.0);
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the screen has no size".to_string(),
        });
    }
    Ok((width, height))
}

/// Two rectangles, and the smallest one that holds both.
fn union(a: Rect, b: Rect) -> Rect {
    Rect::new(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x + a.w).max(b.x + b.w) - a.x.min(b.x),
        (a.y + a.h).max(b.y + b.h) - a.y.min(b.y),
    )
}

/// Put the session's camera on a rectangle, framed for a screen.
///
/// The camera is the session's own: the undo does not move it, and the
/// answer says where it was put.
fn frame_onto(session: &mut Session, bounds: Rect, width: f64, height: f64) -> Outcome {
    let camera = Camera::framing(bounds, width, height);
    session.camera_mut().set_zoom(camera.zoom());
    session.camera_mut().look_at(camera.offset());
    let camera = *session.camera();
    Outcome::new(format!("the camera fits {} at {}", bounds.w, camera.zoom())).with_data(
        crate::serde_json::json!({
            "zoom": camera.zoom(),
            "offset": { "x": camera.offset().x, "y": camera.offset().y },
            "bounds": { "x": bounds.x, "y": bounds.y, "w": bounds.w, "h": bounds.h },
        }),
    )
}

/// The zoom, within the caps.
///
/// A zoom that is not a number is not a zoom: the camera keeps the zoom
/// it has.
fn clamp_zoom(zoom: f64, current: f64) -> f64 {
    if zoom.is_nan() {
        return current;
    }
    zoom.clamp(Camera::MIN_ZOOM, Camera::MAX_ZOOM)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A point of the world.
    fn point(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A camera at the start.
    fn camera() -> Camera {
        Camera::new()
    }

    /// The zoom is capped at both ends.
    #[test]
    fn the_zoom_is_capped_at_both_ends() {
        let mut camera = camera();
        camera.set_zoom(0.0001);
        assert_eq!(camera.zoom(), Camera::MIN_ZOOM, "the zoom is as small as it goes");
        camera.set_zoom(10_000.0);
        assert_eq!(camera.zoom(), Camera::MAX_ZOOM, "the zoom is as big as it goes");
    }

    /// A zoom that is **held** at a cap is said to be held.
    #[test]
    fn a_zoom_that_is_held_says_so() {
        let mut camera = camera();
        assert!(!camera.set_zoom(2.0), "a zoom the camera can give is not held");
        assert!(camera.set_zoom(10_000.0), "a zoom over the cap is held");
        assert!(camera.set_zoom(0.0001), "and a zoom under it is held too");
    }

    /// A zoom that is not a number does not move the camera.
    #[test]
    fn a_zoom_that_is_not_a_number_does_not_move_the_camera() {
        let mut camera = camera();
        camera.set_zoom(2.0);
        assert!(!camera.set_zoom(f64::NAN), "a zoom that is not a number is not held");
        assert_eq!(camera.zoom(), 2.0, "the camera is where it was");
        camera.set_zoom(f64::INFINITY);
        assert_eq!(camera.zoom(), Camera::MAX_ZOOM, "infinity is as big as it goes");
    }

    /// The wheel zooms, and the caps hold.
    #[test]
    fn the_wheel_zooms_and_the_caps_hold() {
        let mut camera = camera();
        camera.zoom_by(2.0);
        assert_eq!(camera.zoom(), 2.0);
        camera.zoom_by(0.5);
        assert_eq!(camera.zoom(), 1.0);
        for _ in 0..100 {
            camera.zoom_by(10.0);
        }
        assert_eq!(camera.zoom(), Camera::MAX_ZOOM, "the cap holds");
    }

    /// A zoom factor that is not a number is ignored.
    #[test]
    fn a_zoom_factor_that_is_not_a_number_is_ignored() {
        let mut camera = camera();
        camera.zoom_by(0.0);
        assert_eq!(camera.zoom(), 1.0, "a zoom of nothing is not a zoom");
        camera.zoom_by(f64::NAN);
        assert_eq!(camera.zoom(), 1.0, "not a number is not a zoom");
    }

    /// A point of the world and a point of the screen are two ways of
    /// saying where something is.
    #[test]
    fn a_point_of_the_world_and_a_point_of_the_screen_are_the_same_place() {
        let mut camera = camera();
        camera.look_at(point(10.0, 20.0));
        camera.set_zoom(4.0);
        let screen = camera.to_screen(point(12.0, 16.0));
        assert_eq!(screen.x, 8.0);
        assert_eq!(screen.y, -16.0);
        let world = camera.to_world(screen);
        assert_eq!(world.x, 12.0, "the point came back");
        assert_eq!(world.y, 16.0);
    }

    /// What is on screen.
    #[test]
    fn what_is_on_screen_is_the_rectangle_around_the_middle() {
        let mut camera = camera();
        camera.look_at(point(5.0, 5.0));
        camera.set_zoom(2.0);
        // The screen is two hundred units across and the zoom is two, so
        // the world is a hundred units across, and the middle of the
        // screen is at five.
        let visible = camera.visible(100.0, 50.0);
        assert_eq!(visible.x, -45.0, "the left edge");
        assert_eq!(visible.y, -20.0, "the top edge");
        assert_eq!(visible.w, 100.0, "the width is the screen's width in the world");
        assert_eq!(visible.h, 50.0, "the height is the screen's height in the world");
    }

    /// A rectangle that is off screen is not shown.
    #[test]
    fn a_rectangle_that_is_off_screen_is_not_shown() {
        let mut camera = camera();
        camera.look_at(point(0.0, 0.0));
        assert!(camera.shows(Rect::new(-1.0, -1.0, 2.0, 2.0), 100.0, 100.0), "it is on screen");
        assert!(!camera.shows(Rect::new(1000.0, 1000.0, 2.0, 2.0), 100.0, 100.0), "it is not");
    }

    /// Panning moves the camera.
    #[test]
    fn panning_moves_the_camera() {
        let mut camera = camera();
        camera.pan(10.0, -5.0);
        assert_eq!(camera.offset().x, 10.0);
        assert_eq!(camera.offset().y, -5.0);
        camera.pan(f64::NAN, 0.0);
        assert_eq!(camera.offset().x, 10.0, "a pan that is not a number does not move it");
    }

    /// The wheel zooms about the pointer, and the thing under the
    /// pointer stays under the pointer.
    #[test]
    fn the_wheel_zooms_about_the_pointer() {
        let mut camera = camera();
        camera.look_at(point(10.0, 10.0));
        // The pointer is to the right of the middle and above it.
        let pointer = point(40.0, 20.0);
        let before = camera.to_world(pointer);
        camera.zoom_at(2.0, pointer);
        assert_eq!(camera.zoom(), 2.0, "the zoom happened");
        let after = camera.to_world(pointer);
        assert!((after.x - before.x).abs() < 1e-9, "the world under the pointer did not move");
        assert!((after.y - before.y).abs() < 1e-9);
    }

    /// A zoom about the pointer that hits the cap still holds the
    /// pointer.
    #[test]
    fn a_zoom_about_the_pointer_that_hits_the_cap_holds_the_pointer() {
        let mut camera = camera();
        camera.look_at(point(3.0, 4.0));
        let pointer = point(10.0, 0.0);
        let before = camera.to_world(pointer);
        for _ in 0..20 {
            camera.zoom_at(10.0, pointer);
        }
        assert_eq!(camera.zoom(), Camera::MAX_ZOOM, "the cap holds");
        let after = camera.to_world(pointer);
        assert!((after.x - before.x).abs() < 1e-9, "the world under the pointer did not move");
        assert!((after.y - before.y).abs() < 1e-9);
    }

    /// A zoom factor that is not a number moves nothing.
    #[test]
    fn a_zoom_about_the_pointer_that_is_not_a_number_moves_nothing() {
        let mut camera = camera();
        camera.look_at(point(3.0, 4.0));
        camera.zoom_at(f64::NAN, point(10.0, 10.0));
        assert_eq!(camera.zoom(), 1.0, "the zoom did not happen");
        assert_eq!(camera.offset().x, 3.0, "and the camera did not move");
    }
}
