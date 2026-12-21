//! The **widgets**: what each of them looks like.
//!
//! Every widget is made of three kinds of mark: a filled box, a path, and
//! some text. A widget that draws nothing is a widget that is not there,
//! and the tree's own widgets always draw something.

use craftkit_sdk::document::{Point, Rect};

use crate::{Error, Mark, Size, State, Theme, corners, measure};

/// A **button**: a face, a line around it, and its letters.
pub fn button(theme: &Theme, label: &str, state: State) -> Result<crate::Widget, Error> {
    let measurement = measure(label, theme.text_size).ok_or(Error::NotANumber { what: "the text size" })?;
    let width = measurement.width + theme.padding * 2.0;
    let height = theme.row_height;
    let mut marks = button_face(theme, width, height, state);
    marks.push(Mark::Text {
        at: Rect {
            x: theme.padding,
            y: (height - theme.text_size) / 2.0,
            w: measurement.width,
            h: theme.text_size,
        },
        text: label.to_string(),
        colour: theme.ink_of(state),
        size: theme.text_size,
    });
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: width, h: height },
        size: Size { w: width, h: height },
        marks,
        missing: measurement.missing,
    })
}

/// A **button with an icon**: the button's face, the named icon at its
/// left, and the label beside the icon.
///
/// The icon is the crate's own drawing — no file is read and the tree's
/// font is not asked for a glyph — and a name the tree does not draw is
/// refused by name: the caller says what to do about a name it does not
/// know, and the widget does not draw a blank square in its place.
pub fn button_with_icon(
    theme: &Theme,
    icon_name: &str,
    label: &str,
    state: State,
) -> Result<crate::Widget, Error> {
    let measurement = measure(label, theme.text_size).ok_or(Error::NotANumber { what: "the text size" })?;
    let icon = crate::icons::icon(theme, icon_name, state)?;
    let gap = theme.padding / 2.0;
    let width = theme.padding + icon.size.w + gap + measurement.width + theme.padding;
    let height = theme.row_height;
    let mut marks = button_face(theme, width, height, state);
    marks.extend(icon.placed_at(theme.padding, (height - icon.size.h) / 2.0).marks);
    marks.push(Mark::Text {
        at: Rect {
            x: theme.padding + icon.size.w + gap,
            y: (height - theme.text_size) / 2.0,
            w: measurement.width,
            h: theme.text_size,
        },
        text: label.to_string(),
        colour: theme.ink_of(state),
        size: theme.text_size,
    });
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: width, h: height },
        size: Size { w: width, h: height },
        marks,
        missing: measurement.missing,
    })
}

/// The face of a button: its surface, and the line around it when the
/// theme has one.
fn button_face(theme: &Theme, width: f64, height: f64, state: State) -> Vec<Mark> {
    let mut marks = vec![Mark::Box {
        at: Rect { x: 0.0, y: 0.0, w: width, h: height },
        colour: theme.surface_of(state),
        radius: theme.radius,
    }];
    if theme.border_width > 0.0 {
        marks.push(Mark::Path {
            points: corners(width, height),
            colour: theme.border_of(state),
            width: theme.border_width,
            closed: true,
        });
    }
    marks
}

/// A **label**: its letters and nothing else.
pub fn label(theme: &Theme, text: &str) -> Result<crate::Widget, Error> {
    let measurement = measure(text, theme.text_size).ok_or(Error::NotANumber { what: "the text size" })?;
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: measurement.width, h: theme.text_size },
        size: Size { w: measurement.width, h: theme.text_size },
        marks: vec![Mark::Text {
            at: Rect { x: 0.0, y: 0.0, w: measurement.width, h: theme.text_size },
            text: text.to_string(),
            colour: theme.ink,
            size: theme.text_size,
        }],
        missing: measurement.missing,
    })
}

/// A **heading**: the letters of a label, bigger.
pub fn heading(theme: &Theme, text: &str) -> Result<crate::Widget, Error> {
    let measurement =
        measure(text, theme.heading_size).ok_or(Error::NotANumber { what: "the heading size" })?;
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: measurement.width, h: theme.heading_size },
        size: Size { w: measurement.width, h: theme.heading_size },
        marks: vec![Mark::Text {
            at: Rect { x: 0.0, y: 0.0, w: measurement.width, h: theme.heading_size },
            text: text.to_string(),
            colour: theme.ink,
            size: theme.heading_size,
        }],
        missing: measurement.missing,
    })
}

/// A **checkbox**: a well, and a tick in it when it is checked.
///
/// The tick is three points: a mark drawn in code, and not a picture.
pub fn checkbox(theme: &Theme, checked: bool, state: State) -> Result<crate::Widget, Error> {
    let side = theme.check_size;
    let mut marks = vec![Mark::Box {
        at: Rect { x: 0.0, y: 0.0, w: side, h: side },
        colour: theme.well,
        radius: theme.radius / 2.0,
    }];
    if theme.border_width > 0.0 {
        marks.push(Mark::Path {
            points: corners(side, side),
            colour: theme.border_of(state),
            width: theme.border_width,
            closed: true,
        });
    }
    if checked {
        marks.push(Mark::Path {
            points: vec![
                Point::new(side * 0.24, side * 0.52),
                Point::new(side * 0.42, side * 0.72),
                Point::new(side * 0.78, side * 0.28),
            ],
            colour: theme.accent,
            width: theme.tick_width,
            closed: false,
        });
    }
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: side, h: side },
        size: Size { w: side, h: side },
        marks,
        missing: Vec::new(),
    })
}

/// A **slider**: a track, the part of it that is filled, and a thumb.
///
/// The value is a fraction from nothing to all of the track, and a value
/// outside that is **refused**: a thumb pulled to the edge of a track
/// would be a thumb that says something the value does not.
pub fn slider(theme: &Theme, value: f64, width: f64, state: State) -> Result<crate::Widget, Error> {
    if !value.is_finite() {
        return Err(Error::NotANumber { what: "the value" });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(Error::OutOfRange { what: "the value", value });
    }
    if !width.is_finite() || width <= 0.0 {
        return Err(Error::NotANumber { what: "the width" });
    }
    let height = theme.row_height;
    let middle = height / 2.0;
    let track = theme.track_height;
    let thumb = theme.thumb_size;
    let marks = vec![
        Mark::Box {
            at: Rect { x: 0.0, y: middle - track / 2.0, w: width, h: track },
            colour: theme.track,
            radius: track / 2.0,
        },
        Mark::Box {
            at: Rect { x: 0.0, y: middle - track / 2.0, w: width * value, h: track },
            colour: theme.accent,
            radius: track / 2.0,
        },
        Mark::Box {
            at: Rect { x: (width - thumb) * value, y: middle - thumb / 2.0, w: thumb, h: thumb },
            colour: theme.thumb,
            radius: thumb / 2.0,
        },
    ];
    let _ = state;
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: width, h: height },
        size: Size { w: width, h: height },
        marks,
        missing: Vec::new(),
    })
}

/// A **divider**: a line across.
pub fn divider(theme: &Theme, width: f64) -> Result<crate::Widget, Error> {
    if !width.is_finite() || width < 0.0 {
        return Err(Error::NotANumber { what: "the width" });
    }
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: width, h: theme.border_width },
        size: Size { w: width, h: theme.border_width },
        marks: vec![Mark::Path {
            points: vec![Point::new(0.0, 0.0), Point::new(width, 0.0)],
            colour: theme.border,
            width: theme.border_width,
            closed: false,
        }],
        missing: Vec::new(),
    })
}

/// A **panel**: a face, a line around it, and its title.
///
/// The panel is the frame the caller puts the rows in: it says how wide
/// the panel is and what its title is, and the rows are the caller's.
pub fn panel(theme: &Theme, title: &str, width: f64) -> Result<crate::Widget, Error> {
    if !width.is_finite() || width <= 0.0 {
        return Err(Error::NotANumber { what: "the width" });
    }
    let measurement = measure(title, theme.text_size).ok_or(Error::NotANumber { what: "the text size" })?;
    let height = theme.text_size + theme.padding * 2.0;
    let mut marks = vec![Mark::Box {
        at: Rect { x: 0.0, y: 0.0, w: width, h: height },
        colour: theme.surface,
        radius: theme.radius,
    }];
    if theme.border_width > 0.0 {
        marks.push(Mark::Path {
            points: corners(width, height),
            colour: theme.border,
            width: theme.border_width,
            closed: true,
        });
    }
    marks.push(Mark::Text {
        at: Rect { x: theme.padding, y: theme.padding, w: measurement.width, h: theme.text_size },
        text: title.to_string(),
        colour: theme.ink_muted,
        size: theme.text_size,
    });
    Ok(crate::Widget {
        at: Rect { x: 0.0, y: 0.0, w: width, h: height },
        size: Size { w: width, h: height },
        marks,
        missing: measurement.missing,
    })
}
