//! The **widgets**: the tree's own front ends draw, drawn once, in code.

use craftkit_ui::{
    Error, ICONS, Mark, State, Theme, button, button_with_icon, checkbox, divider, heading, icon, label,
    measure, panel, slider,
};

/// The theme the widgets are made of.
fn theme() -> Theme {
    Theme::dark()
}

/// The number of marks of a kind.
fn count(marks: &[Mark], wanted: &str) -> usize {
    marks
        .iter()
        .filter(|mark| {
            matches!(
                (wanted, mark),
                ("box", Mark::Box { .. }) | ("path", Mark::Path { .. }) | ("text", Mark::Text { .. })
            )
        })
        .count()
}

/// A button draws something: a face, a line around it, and its letters.
#[test]
fn a_button_draws_something() {
    let widget = button(&theme(), "draw", State::Idle).expect("the button is made");
    assert!(!widget.marks.is_empty());
    assert_eq!(count(&widget.marks, "box"), 1);
    assert_eq!(count(&widget.marks, "path"), 1);
    assert_eq!(count(&widget.marks, "text"), 1);
    assert_eq!(widget.size.w, widget.at.w);
    assert_eq!(widget.size.h, widget.at.h);
}

/// A longer label is a wider button.
#[test]
fn a_longer_label_is_a_wider_button() {
    let short = button(&theme(), "a", State::Idle).expect("the button is made");
    let long = button(&theme(), "a much longer label", State::Idle).expect("the button is made");
    assert!(long.size.w > short.size.w);
    assert_eq!(long.size.h, short.size.h);
}

/// A label draws its letters, and a heading draws them bigger.
#[test]
fn a_label_draws_its_letters_and_a_heading_draws_them_bigger() {
    let label = label(&theme(), "the document").expect("the label is made");
    let heading = heading(&theme(), "the document").expect("the heading is made");
    assert_eq!(count(&label.marks, "text"), 1);
    assert_eq!(count(&heading.marks, "text"), 1);
    assert!(heading.size.h > label.size.h);
    assert!(heading.size.w > label.size.w);
}

/// A checkbox draws a tick when it is checked, and not when it is not.
#[test]
fn a_checkbox_draws_a_tick_only_when_it_is_checked() {
    let empty = checkbox(&theme(), false, State::Idle).expect("the checkbox is made");
    let checked = checkbox(&theme(), true, State::Idle).expect("the checkbox is made");
    assert_eq!(count(&empty.marks, "path"), 1);
    assert_eq!(count(&checked.marks, "path"), 2);
}

/// The thumb of a slider is where the value says.
#[test]
fn the_thumb_of_a_slider_is_where_the_value_says() {
    let widget = slider(&theme(), 0.25, 100.0, State::Idle).expect("the slider is made");
    let thumb = widget
        .marks
        .iter()
        .find_map(|mark| match mark {
            Mark::Box { at, .. } if at.w == theme().thumb_size => Some(*at),
            _ => None,
        })
        .expect("the slider has a thumb");
    assert!((thumb.x - 21.5).abs() < 0.001, "{thumb:?}");
}

/// A value the slider cannot show is refused, and not pulled to the edge.
#[test]
fn a_value_the_slider_cannot_show_is_refused() {
    let error = slider(&theme(), 1.5, 100.0, State::Idle).expect_err("the value is out of range");
    assert!(matches!(error, Error::OutOfRange { .. }), "{error:?}");
    let error = slider(&theme(), f64::NAN, 100.0, State::Idle).expect_err("the value is not a number");
    assert!(matches!(error, Error::NotANumber { .. }), "{error:?}");
}

/// A divider draws a line, and a panel draws a face and a title.
#[test]
fn a_divider_and_a_panel_draw_their_marks() {
    let divider = divider(&theme(), 80.0).expect("the divider is made");
    assert_eq!(count(&divider.marks, "path"), 1);
    let panel = panel(&theme(), "commands", 200.0).expect("the panel is made");
    assert_eq!(count(&panel.marks, "box"), 1);
    assert_eq!(count(&panel.marks, "text"), 1);
    assert_eq!(panel.size.w, 200.0);
}

/// The state of a widget is its colour.
#[test]
fn the_state_of_a_widget_is_its_colour() {
    let idle = button(&theme(), "draw", State::Idle).expect("the button is made");
    let hover = button(&theme(), "draw", State::Hover).expect("the button is made");
    let disabled = button(&theme(), "draw", State::Disabled).expect("the button is made");
    assert_ne!(idle.marks, hover.marks);
    assert_ne!(idle.marks, disabled.marks);
}

/// A widget that is moved takes its marks with it.
#[test]
fn a_widget_that_is_moved_takes_its_marks_with_it() {
    let widget = button(&theme(), "draw", State::Idle).expect("the button is made");
    let moved = widget.placed_at(10.0, 20.0);
    assert_eq!(moved.at.x, 10.0);
    assert_eq!(moved.at.y, 20.0);
    for (mark, was) in moved.marks.iter().zip(widget.marks.iter()) {
        match (mark, was) {
            (Mark::Box { at, .. }, Mark::Box { at: was, .. }) => {
                assert_eq!(at.x, was.x + 10.0);
                assert_eq!(at.y, was.y + 20.0);
            }
            (Mark::Text { at, .. }, Mark::Text { at: was, .. }) => {
                assert_eq!(at.x, was.x + 10.0);
                assert_eq!(at.y, was.y + 20.0);
            }
            (Mark::Path { points, .. }, Mark::Path { points: was, .. }) => {
                assert_eq!(points.len(), was.len());
                assert_eq!(points[0].x, was[0].x + 10.0);
                assert_eq!(points[0].y, was[0].y + 20.0);
            }
            _ => panic!("the marks are not the same kinds"),
        }
    }
}

/// The typeface says what it could not measure.
#[test]
fn the_typeface_says_what_it_could_not_measure() {
    let measurement = measure("the document", 14.0).expect("the string is measured");
    assert!(measurement.width > 0.0);
    // The tree's own typeface does not have every letter yet, and the
    // measurement says which.
    let widget = label(&theme(), "the document").expect("the label is made");
    assert_eq!(widget.missing, measurement.missing);
}

/// A size that is not a number has no measurement.
#[test]
fn a_size_that_is_not_a_number_has_no_measurement() {
    assert!(measure("draw", f64::NAN).is_none());
    assert!(measure("draw", 0.0).is_none());
}

/// The widgets need no image and no font file: nothing in this crate is
/// read from a disk.
#[test]
fn the_widgets_need_no_image_and_no_font_file() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&root).expect("the source is there") {
        let path = entry.expect("the entry is there").path();
        if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    assert!(!files.is_empty());
    for file in files {
        let code = std::fs::read_to_string(&file).expect("the file is read");
        for forbidden in ["include_bytes!", "include_str!", "fs::read", "File::open", "std::fs::read"] {
            assert!(!code.contains(forbidden), "{} has {forbidden}", file.display());
        }
    }
}

/// The widgets do not write a document: they never open the kit's doors.
#[test]
fn the_widgets_do_not_write_a_document() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(&root).expect("the source is there") {
        let path = entry.expect("the entry is there").path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }
        let code = std::fs::read_to_string(&path).expect("the file is read");
        for forbidden in ["document_mut", "evaluators", "undo", "redo", "Session"] {
            assert!(!code.contains(forbidden), "{} has {forbidden}", path.display());
        }
    }
}

/// Every icon the tree draws is a square of paths inside its box, and no
/// icon is typed: the tree's font is not asked for a glyph.
#[test]
fn every_icon_the_tree_draws_is_a_square_of_paths() {
    let theme = theme();
    assert!(!ICONS.is_empty(), "there are icons");
    for name in ICONS {
        let widget = icon(&theme, name, State::Idle).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(widget.size.w, theme.icon_size, "{name} is a square");
        assert_eq!(widget.size.h, theme.icon_size, "{name} is a square");
        assert!(!widget.marks.is_empty(), "{name} draws nothing");
        assert_eq!(count(&widget.marks, "text"), 0, "{name} is drawn and not typed");
        assert_eq!(count(&widget.marks, "box"), 0, "{name} is paths and nothing else");
        for mark in &widget.marks {
            if let Mark::Path { points, .. } = mark {
                assert!(points.len() >= 2, "{name} has a path of fewer than two points");
                for point in points {
                    assert!(
                        (0.0..=theme.icon_size).contains(&point.x),
                        "{name} draws across of its square: {point:?}"
                    );
                    assert!(
                        (0.0..=theme.icon_size).contains(&point.y),
                        "{name} draws above its square: {point:?}"
                    );
                }
            }
        }
    }
}

/// An icon name the tree does not draw is **refused**, and the refusal
/// carries the name.
#[test]
fn an_icon_the_tree_does_not_draw_is_refused() {
    let error = icon(&theme(), "star", State::Idle).expect_err("the name is not drawn");
    assert!(matches!(&error, Error::UnknownIcon { name } if name == "star"), "{error:?}");
    assert!(error.to_string().contains("star"), "{error}");
}

/// A button with an icon draws the icon beside the label, and is wider
/// than the same label without one.
#[test]
fn a_button_with_an_icon_draws_the_icon_beside_the_label() {
    let theme = theme();
    let plain = button(&theme, "draw", State::Idle).expect("the button is made");
    let with = button_with_icon(&theme, "rect", "draw", State::Idle).expect("the button is made");
    assert_eq!(with.size.h, plain.size.h, "the same height");
    assert_eq!(
        with.size.w,
        plain.size.w + theme.icon_size + theme.padding / 2.0,
        "wider by the icon and its gap"
    );
    assert_eq!(count(&with.marks, "text"), 1, "the label is once");
    assert_eq!(count(&with.marks, "box"), 1, "one face");
    assert_eq!(count(&with.marks, "path"), 2, "the border and the rectangle icon");
    let error = button_with_icon(&theme, "star", "draw", State::Idle).expect_err("no such icon");
    assert!(matches!(error, Error::UnknownIcon { .. }), "{error:?}");
}

/// An icon takes the ink of its state.
#[test]
fn an_icon_takes_the_ink_of_its_state() {
    let idle = icon(&theme(), "rect", State::Idle).expect("the icon is made");
    let disabled = icon(&theme(), "rect", State::Disabled).expect("the icon is made");
    assert_ne!(idle.marks, disabled.marks);
}
