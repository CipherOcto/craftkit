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
//! own units). That is all: everything else — what is selected, what is
//! hovered, what the panels show — is the front end's business.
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
use crate::{EngineError, Number, Outcome, Session};

/// A camera: a zoom and an offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// How much is magnified.
    zoom: f64,
    /// Where the middle of the screen is, in the world's units.
    offset: Point,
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

    /// A camera at the start: no zoom, and the world's origin in the
    /// middle.
    pub fn new() -> Self {
        Camera { zoom: 1.0, offset: Point::new(0.0, 0.0) }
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
        Camera { zoom, offset: centre }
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
