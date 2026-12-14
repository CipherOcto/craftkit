//! The **ink**: a drawing made by hand.
//!
//! The ink is a **stroke** — a run of points and the width of the line
//! that joins them. The points are held relative to the drawing's own
//! place, so that moving the drawing moves the stroke with it, and the
//! **length** of the stroke is derived: it is worked out from the points
//! every time it is asked for.

use craftkit_plugin_image::{INK_DRAW, INK_KIND, MAX_INK_POINTS, MAX_INK_WIDTH};
use craftkit_sdk::Registry;
use craftkit_sdk::Session;
use craftkit_sdk::command::CommandSpec;
use craftkit_sdk::document::{NodeKindSpec, RecordingCanvas};
use craftkit_sdk::serde_json::json;

/// A session with this battery's commands in it.
fn session() -> Session {
    let mut commands: Registry<CommandSpec> = Registry::new();
    commands.register(INK_DRAW.clone()).expect("the command is registered");
    let mut kinds: Registry<NodeKindSpec> = Registry::new();
    kinds.register(INK_KIND).expect("the kind is registered");
    Session::with_formats(
        commands,
        kinds,
        Registry::<craftkit_sdk::format::FormatSpec>::new(),
        Registry::<craftkit_sdk::format::MigrationSpec>::new(),
        Registry::<craftkit_sdk::evaluator::EvaluatorSpec>::new(),
    )
}

/// The ink is **drawn**: the stroke reaches the canvas.
#[test]
fn the_ink_is_drawn() {
    let mut session = session();
    session
        .execute(
            "image.ink.draw",
            &json!({ "points": [[0.0, 0.0], [10.0, 5.0], [20.0, 0.0]], "colour": "#112233" }),
        )
        .expect("the ink is drawn");
    let node = session.document().node(1).expect("the ink is there").clone();
    let mut canvas = RecordingCanvas::default();
    (INK_KIND.paint)(&node, session.document(), &mut canvas);
    assert_eq!(canvas.drawn.len(), 1, "the stroke is drawn once: {:?}", canvas.drawn);
    assert!(canvas.drawn[0].starts_with("path("), "it is drawn as a path: {:?}", canvas.drawn);
}

/// The points are held **relative** to the drawing's own place.
#[test]
fn the_points_are_relative_to_the_place() {
    let mut session = session();
    session
        .execute("image.ink.draw", &json!({ "points": [[5.0, 5.0], [15.0, 10.0]] }))
        .expect("the ink is drawn");
    let node = session.document().node(1).expect("the ink is there").clone();
    let rect = node.rect.expect("the ink has a place");
    assert!((rect.x - 5.0).abs() < 1e-9, "the place is where the points start: {rect:?}");
    let points = node.data.get("points").and_then(|points| points.as_array()).expect("the points are there");
    assert_eq!(points.len(), 2, "there are two points: {points:?}");
    let first = points[0].as_array().expect("a point is a pair");
    assert!(
        (first[0].as_f64().unwrap_or(-1.0) - 0.0).abs() < 1e-9,
        "the first point is at the place: {points:?}"
    );
}

/// The **length** of the stroke is derived, and it is not stored.
#[test]
fn the_length_of_the_stroke_is_derived() {
    let mut session = session();
    session
        .execute("image.ink.draw", &json!({ "points": [[0.0, 0.0], [3.0, 4.0]] }))
        .expect("the ink is drawn");
    let node = session.document().node(1).expect("the ink is there").clone();
    let plan = session.evaluate();
    let length = plan
        .items
        .iter()
        .find(|item| item.kind == "image.ink")
        .and_then(|item| item.value.get("length").and_then(|length| length.as_f64()))
        .expect("the ink says what it means");
    assert!((length - 5.0).abs() < 1e-6, "the stroke is five long: {length}");
    assert!(node.data.get("length").is_none(), "and the length is not in the document: {}", node.data);
}

/// A stroke of **one** point is not a stroke, and it is refused.
#[test]
fn a_stroke_of_one_point_is_refused() {
    let mut session = session();
    let error = session
        .execute("image.ink.draw", &json!({ "points": [[0.0, 0.0]] }))
        .expect_err("the stroke is refused");
    assert!(error.to_string().contains("at least two points"), "the error says why: {error}");
}

/// A stroke **outside** the width bound is refused, and the bound is named.
#[test]
fn a_stroke_outside_the_width_bound_is_refused() {
    let mut session = session();
    let error = session
        .execute(
            "image.ink.draw",
            &json!({ "points": [[0.0, 0.0], [1.0, 1.0]], "width": MAX_INK_WIDTH + 1.0 }),
        )
        .expect_err("the stroke is refused");
    assert!(error.to_string().contains(&MAX_INK_WIDTH.to_string()), "the error names the bound: {error}");
}

/// A stroke with **too many** points is refused by name: the upstream
/// keeps the first of them and throws the rest away, and this tree does
/// not.
#[test]
fn a_stroke_outside_the_bound_is_refused() {
    let mut session = session();
    let points: Vec<[f64; 2]> = (0..=MAX_INK_POINTS).map(|index| [index as f64, 0.0]).collect();
    let error =
        session.execute("image.ink.draw", &json!({ "points": points })).expect_err("the stroke is refused");
    assert!(error.to_string().contains(&MAX_INK_POINTS.to_string()), "the error names the bound: {error}");
}
