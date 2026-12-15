//! The **widgets**: the tree's own front ends draw, drawn once, in code.

use craftkit_ui::{
    Error, Mark, State, Theme, button, checkbox, divider, heading, label, measure, panel, slider,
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
