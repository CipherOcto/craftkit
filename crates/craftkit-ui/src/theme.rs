//! The **theme**: the colours and the sizes a widget is made of.
//!
//! A theme is numbers. It is not a picture and it is not a file: the
//! tree has no picture of its own, and the colours of a widget are
//! written down like every other number.

use craftkit_sdk::document::Colour;

use crate::State;

/// The colours and the sizes of the tree's own widgets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// The face of a widget at rest.
    pub surface: Colour,
    /// The face of a widget under the pointer.
    pub surface_hover: Colour,
    /// The face of a widget held down.
    pub surface_pressed: Colour,
    /// The face of a widget that is not to be used.
    pub surface_disabled: Colour,
    /// The line around a widget.
    pub border: Colour,
    /// The line around a widget under the pointer.
    pub border_hover: Colour,
    /// The letters of a widget.
    pub ink: Colour,
    /// The letters of a widget that is not to be used.
    pub ink_disabled: Colour,
    /// The letters of a widget that is quiet.
    pub ink_muted: Colour,
    /// The colour of the part of a widget that is filled.
    pub accent: Colour,
    /// The track of a slider.
    pub track: Colour,
    /// The thumb of a slider.
    pub thumb: Colour,
    /// The well of a checkbox.
    pub well: Colour,
    /// How round the corners of a widget are.
    pub radius: f64,
    /// How wide the line around a widget is.
    pub border_width: f64,
    /// How much room is inside a widget.
    pub padding: f64,
    /// How big the letters of a widget are.
    pub text_size: f64,
    /// How big the letters of a heading are.
    pub heading_size: f64,
    /// How tall a row of the tree's own widgets is.
    pub row_height: f64,
    /// How big the box of a checkbox is.
    pub check_size: f64,
    /// How big a square an icon is drawn in.
    pub icon_size: f64,
    /// How wide the pen of an icon is.
    pub icon_width: f64,
    /// How wide the pen of a tick is.
    pub tick_width: f64,
    /// How thick the track of a slider is.
    pub track_height: f64,
    /// How big the thumb of a slider is.
    pub thumb_size: f64,
}

impl Theme {
    /// The **dark** theme: the tree's own, on a dark ground.
    pub fn dark() -> Theme {
        Theme {
            surface: Colour([0.16, 0.17, 0.19, 1.0]),
            surface_hover: Colour([0.22, 0.23, 0.26, 1.0]),
            surface_pressed: Colour([0.28, 0.29, 0.33, 1.0]),
            surface_disabled: Colour([0.13, 0.13, 0.15, 1.0]),
            border: Colour([0.32, 0.33, 0.37, 1.0]),
            border_hover: Colour([0.45, 0.47, 0.52, 1.0]),
            ink: Colour([0.92, 0.93, 0.95, 1.0]),
            ink_disabled: Colour([0.52, 0.53, 0.56, 1.0]),
            ink_muted: Colour([0.68, 0.69, 0.72, 1.0]),
            accent: Colour([0.36, 0.62, 0.94, 1.0]),
            track: Colour([0.28, 0.29, 0.33, 1.0]),
            thumb: Colour([0.86, 0.87, 0.90, 1.0]),
            well: Colour([0.11, 0.12, 0.13, 1.0]),
            radius: 4.0,
            border_width: 1.0,
            padding: 8.0,
            text_size: 14.0,
            heading_size: 20.0,
            row_height: 28.0,
            check_size: 16.0,
            icon_size: 18.0,
            icon_width: 2.0,
            tick_width: 2.0,
            track_height: 4.0,
            thumb_size: 14.0,
        }
    }

    /// The **light** theme: the same widgets, on a light ground.
    pub fn light() -> Theme {
        Theme {
            surface: Colour([0.97, 0.97, 0.98, 1.0]),
            surface_hover: Colour([0.91, 0.92, 0.94, 1.0]),
            surface_pressed: Colour([0.85, 0.86, 0.89, 1.0]),
            surface_disabled: Colour([0.94, 0.94, 0.95, 1.0]),
            border: Colour([0.78, 0.79, 0.82, 1.0]),
            border_hover: Colour([0.62, 0.63, 0.67, 1.0]),
            ink: Colour([0.12, 0.12, 0.14, 1.0]),
            ink_disabled: Colour([0.55, 0.55, 0.58, 1.0]),
            ink_muted: Colour([0.36, 0.36, 0.40, 1.0]),
            accent: Colour([0.16, 0.42, 0.86, 1.0]),
            track: Colour([0.86, 0.86, 0.88, 1.0]),
            thumb: Colour([0.25, 0.25, 0.28, 1.0]),
            well: Colour([1.0, 1.0, 1.0, 1.0]),
            radius: 4.0,
            border_width: 1.0,
            padding: 8.0,
            text_size: 14.0,
            heading_size: 20.0,
            row_height: 28.0,
            check_size: 16.0,
            icon_size: 18.0,
            icon_width: 2.0,
            tick_width: 2.0,
            track_height: 4.0,
            thumb_size: 14.0,
        }
    }

    /// The face of a widget in that state.
    pub fn surface_of(&self, state: State) -> Colour {
        match state {
            State::Idle => self.surface,
            State::Hover => self.surface_hover,
            State::Pressed => self.surface_pressed,
            State::Disabled => self.surface_disabled,
        }
    }

    /// The line around a widget in that state.
    pub fn border_of(&self, state: State) -> Colour {
        match state {
            State::Idle => self.border,
            State::Hover => self.border_hover,
            State::Pressed => self.border_hover,
            State::Disabled => self.border,
        }
    }

    /// The letters of a widget in that state.
    pub fn ink_of(&self, state: State) -> Colour {
        match state {
            State::Disabled => self.ink_disabled,
            _ => self.ink,
        }
    }
}

impl Default for Theme {
    fn default() -> Theme {
        Theme::dark()
    }
}
