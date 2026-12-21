//! `craftkit-ui` — the **widgets**: the tree's own front ends draw,
//! drawn once, in code.
//!
//! # What this is
//!
//! A front end draws buttons, labels, panels, checkboxes and the rest.
//! If every front end draws its own, the tree's doors do not look like
//! each other, and a change to the look is a change in every door.
//!
//! This crate holds the **widgets**: the **theme** (the colours and the
//! sizes), the **states** a widget is in, and the **marks** a widget is
//! made of — the boxes, the paths and the text.
//!
//! The crate knows no toolkit. It does not draw on a screen and it holds
//! no window: it says what a widget looks like, and the front end paints
//! it with the toolkit the front end has. That is what lets the window
//! and the browser door share one set of widgets.
//!
//! # The rules this crate holds to
//!
//! - **No image and no font file.** Every mark is a box, a path or a
//!   string. Nothing in this crate is read from a disk, and the letters
//!   are measured with the tree's own typeface, which is drawn in code.
//! - **A widget does not write a document.** This crate does not know the
//!   kit: it holds numbers and colours, and it is given a state.
//! - **What the typeface cannot measure is said.** The tree's own
//!   typeface does not have every letter yet; a character it lacks is
//!   measured as wide as an `n`, so a label is never shorter than its
//!   text, and the widget says which characters those were.
//! - **A number that cannot be shown is refused.** A value outside the
//!   range a widget can draw is an error, and not a value pulled to the
//!   edge.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod icons;
mod text;
mod theme;
mod widgets;

pub use icons::{NAMES as ICONS, icon};
pub use text::{Measurement, measure};
pub use theme::Theme;
pub use widgets::{button, button_with_icon, checkbox, divider, heading, label, panel, slider};

use std::fmt;

use craftkit_sdk::document::{Colour, Point, Rect};

/// The **state** a widget is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// At rest.
    Idle,
    /// Under the pointer.
    Hover,
    /// Held down.
    Pressed,
    /// Not to be used.
    Disabled,
}

/// How big a widget is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// How wide it is.
    pub w: f64,
    /// How tall it is.
    pub h: f64,
}

/// A **mark**: one piece of a widget's drawing.
///
/// A mark is a shape and not a call on a toolkit: the front end paints
/// it with whatever it draws with.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A filled box with round corners.
    Box {
        /// Where it is.
        at: Rect,
        /// What colour it is.
        colour: Colour,
        /// How round its corners are.
        radius: f64,
    },
    /// A line, or a closed outline.
    Path {
        /// The points of it, in order.
        points: Vec<Point>,
        /// What colour it is.
        colour: Colour,
        /// How wide the pen is.
        width: f64,
        /// Whether the last point is joined to the first.
        closed: bool,
    },
    /// Some text, in the front end's own typeface.
    Text {
        /// Where it goes.
        at: Rect,
        /// What it says.
        text: String,
        /// What colour it is.
        colour: Colour,
        /// How big it is: the height of a capital letter.
        size: f64,
    },
}

/// A **widget**: where it is, how big it is, and what it is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    /// Where it is.
    pub at: Rect,
    /// How big it is.
    pub size: Size,
    /// What it is made of.
    pub marks: Vec<Mark>,
    /// The characters the tree's typeface could not measure.
    pub missing: Vec<char>,
}

impl Widget {
    /// The same widget, **moved** to a place.
    ///
    /// The marks move with it: a widget that is moved and not drawn is a
    /// widget in the wrong place.
    pub fn placed_at(&self, x: f64, y: f64) -> Widget {
        let marks = self
            .marks
            .iter()
            .map(|mark| match mark {
                Mark::Box { at, colour, radius } => Mark::Box {
                    at: Rect { x: at.x + x, y: at.y + y, w: at.w, h: at.h },
                    colour: *colour,
                    radius: *radius,
                },
                Mark::Path { points, colour, width, closed } => Mark::Path {
                    points: points.iter().map(|point| Point::new(point.x + x, point.y + y)).collect(),
                    colour: *colour,
                    width: *width,
                    closed: *closed,
                },
                Mark::Text { at, text, colour, size } => Mark::Text {
                    at: Rect { x: at.x + x, y: at.y + y, w: at.w, h: at.h },
                    text: text.clone(),
                    colour: *colour,
                    size: *size,
                },
            })
            .collect();
        Widget {
            at: Rect { x: self.at.x + x, y: self.at.y + y, w: self.at.w, h: self.at.h },
            size: self.size,
            marks,
            missing: self.missing.clone(),
        }
    }
}

/// Why a widget could not be made.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// A number that is not a number.
    NotANumber {
        /// What the number was.
        what: &'static str,
    },
    /// A number outside the range the widget can draw.
    OutOfRange {
        /// What the number was.
        what: &'static str,
        /// What it was.
        value: f64,
    },
    /// A name that is not an icon the tree draws.
    UnknownIcon {
        /// The name that was asked for.
        name: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotANumber { what } => write!(f, "{what} is not a number"),
            Error::OutOfRange { what, value } => write!(f, "{what} is {value}, and it is out of range"),
            Error::UnknownIcon { name } => write!(f, "there is no icon called `{name}`"),
        }
    }
}

impl std::error::Error for Error {}

/// The four corners of a box, in order.
pub(crate) fn corners(width: f64, height: f64) -> Vec<Point> {
    vec![Point::new(0.0, 0.0), Point::new(width, 0.0), Point::new(width, height), Point::new(0.0, height)]
}
