//! The **icons**: named drawings, made of the same marks as every widget.
//!
//! # What an icon is
//!
//! A command and a tool carry an icon's **name** — `rect`, `plus`, `list`
//! — and the drawing is the front end's business. That is the rule of the
//! seams: the tree holds no icon file, and every icon is drawn in code.
//!
//! This is the one table of drawings, so the window, the browser door and
//! any other front end draw the same `rect` the same way. The vocabulary
//! starts with the names the tree's own chrome asks for — the shapes a
//! tool is given (`rect`, `plus`) and the marks a panel needs (`minus`,
//! `check`, `cross`, `list`, `select`, `tool`) — and a name outside it is
//! **refused by name**, not drawn as a blank square.
//!
//! # The rules
//!
//! - **No file and no font.** An icon is paths in a square; the tree's
//!   font is not asked for a glyph.
//! - **A number that cannot be drawn is refused.** The icon is the theme's
//!   `icon_size` square, and a theme whose size is not a number has no
//!   icon.
//! - **Within the square.** Every point is a fraction of the square from
//!   nothing to one, so an icon never draws outside the box it was given.

use craftkit_sdk::document::{Colour, Point, Rect};

use crate::{Error, Mark, Size, State, Theme, Widget};

/// The icon names the tree draws, in order.
///
/// A name outside this list is refused by [`icon`]; a front end that
/// wants to know what it can draw asks here.
pub const NAMES: &[&str] = &["check", "cross", "list", "minus", "plus", "rect", "select", "tool"];

/// An **icon**: a square of the theme's icon size, drawing the named
/// glyph in the ink of the state.
///
/// A name the tree does not draw is refused, and the refusal carries the
/// name.
pub fn icon(theme: &Theme, name: &str, state: State) -> Result<Widget, Error> {
    let side = theme.icon_size;
    if !side.is_finite() || side <= 0.0 {
        return Err(Error::NotANumber { what: "the icon size" });
    }
    let colour = theme.ink_of(state);
    let marks = glyph(name, side, colour, theme.icon_width)
        .ok_or_else(|| Error::UnknownIcon { name: name.to_string() })?;
    Ok(Widget {
        at: Rect { x: 0.0, y: 0.0, w: side, h: side },
        size: Size { w: side, h: side },
        marks,
        missing: Vec::new(),
    })
}

/// The glyph of one name, in marks that fit the square.
///
/// The points are fractions of the square, from nothing to one; a name
/// that is not here has no glyph.
fn glyph(name: &str, side: f64, colour: Colour, pen: f64) -> Option<Vec<Mark>> {
    let stroke = |points: &[(f64, f64)], closed: bool| Mark::Path {
        points: points.iter().map(|(x, y)| Point::new(x * side, y * side)).collect(),
        colour,
        width: pen,
        closed,
    };
    Some(match name {
        "rect" => vec![stroke(&[(0.16, 0.22), (0.84, 0.22), (0.84, 0.78), (0.16, 0.78)], true)],
        "plus" => vec![stroke(&[(0.2, 0.5), (0.8, 0.5)], false), stroke(&[(0.5, 0.2), (0.5, 0.8)], false)],
        "minus" => vec![stroke(&[(0.2, 0.5), (0.8, 0.5)], false)],
        "check" => vec![stroke(&[(0.2, 0.52), (0.42, 0.74), (0.8, 0.28)], false)],
        "cross" => {
            vec![stroke(&[(0.22, 0.22), (0.78, 0.78)], false), stroke(&[(0.78, 0.22), (0.22, 0.78)], false)]
        }
        "list" => vec![
            stroke(&[(0.2, 0.28), (0.8, 0.28)], false),
            stroke(&[(0.2, 0.5), (0.8, 0.5)], false),
            stroke(&[(0.2, 0.72), (0.8, 0.72)], false),
        ],
        "select" => vec![stroke(
            &[
                (0.24, 0.14),
                (0.24, 0.82),
                (0.42, 0.64),
                (0.54, 0.88),
                (0.64, 0.83),
                (0.52, 0.59),
                (0.74, 0.56),
            ],
            true,
        )],
        "tool" => vec![
            stroke(&[(0.2, 0.8), (0.56, 0.44)], false),
            stroke(&[(0.56, 0.44), (0.54, 0.26), (0.7, 0.14), (0.84, 0.28), (0.74, 0.44)], true),
        ],
        _ => return None,
    })
}
