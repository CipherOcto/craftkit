//! The **clipping mask**: a node that clips what is inside it.
//!
//! A mask is a node of the document, the paths under it are drawn only
//! where the mask's own path is, and the mask's paint is taken away
//! when it is made.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, RecordingCanvas, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A **rectangle**, and its id.
fn rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    outcome.data["id"].as_u64().expect("the rectangle has an id")
}

/// The **error** a command gives.
fn error(session: &mut Session, command: &str, params: craftkit_sdk::serde_json::Value) -> String {
    let failure = session.execute(command, &params).expect_err("the command is refused");
    failure.to_string()
}

/// The **facts** of a mask, as the reader says them.
fn mask(session: &mut Session, id: u64) -> craftkit_sdk::serde_json::Value {
    let outcome = session.execute("vector.mask.get", &json!({ "mask": id })).expect("the mask is read");
    outcome.data.clone()
}

/// A path becomes a **mask**, and the path it clips goes under it.
#[test]
fn a_path_becomes_a_mask() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let node = session.document().node(clip).expect("the mask is in the document");
    assert_eq!(node.kind, "vector.mask", "the clip path is the mask");
    let children: Vec<u64> = node.children.iter().map(|child| child.id).collect();
    assert_eq!(children, vec![art], "the art is under the mask");
}

/// The mask **clips** what is inside it: the area inside is the part
/// that is inside the clip, and the rest is outside.
#[test]
fn the_mask_clips_what_is_inside_it() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let read = mask(&mut session, clip);
    let clipped = read["clipped"].as_array().cloned().unwrap_or_default();
    assert_eq!(clipped.len(), 1, "the mask clips one path");
    let inside = clipped[0]["inside"].as_f64().expect("the inside is a number");
    let outside = clipped[0]["outside"].as_f64().expect("the outside is a number");
    assert!((inside - 25.0).abs() < 0.001, "a quarter of the square is inside: {inside}");
    assert!((outside - 75.0).abs() < 0.001, "and three quarters are outside: {outside}");
}

/// The mask's **paint is taken away** when it is made.
#[test]
fn the_masks_paint_is_taken_away() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.path.fill", &json!({ "path": clip, "colour": "#ff0000" }))
        .expect("the path is filled");
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let node = session.document().node(clip).expect("the mask is in the document");
    let fill = node.data.get("fill").expect("the mask has a fill");
    let alpha = fill.get("a").and_then(|alpha| alpha.as_f64()).unwrap_or(1.0);
    assert_eq!(alpha, 0.0, "the mask is not painted: {fill}");
    assert!(node.data.get("stroke").is_none() || node.data["stroke"].is_null(), "and it has no line");
}

/// A mask with **no target** is refused.
#[test]
fn a_mask_with_no_target_is_refused() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let message = error(&mut session, "vector.mask.clip", json!({ "mask": clip }));
    assert!(message.contains("no target"), "the error says why: {message}");
}

/// A path that is already inside a mask is refused.
#[test]
fn a_path_already_inside_a_mask_is_refused() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    let other = rectangle(&mut session, 1.0, 1.0, 2.0, 2.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let message = error(&mut session, "vector.mask.clip", json!({ "mask": other, "target": art }));
    assert!(message.contains("already inside a mask"), "the error says why: {message}");
}

/// A mask may not be inside a mask.
#[test]
fn a_mask_may_not_be_inside_a_mask() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    let other = rectangle(&mut session, 1.0, 1.0, 2.0, 2.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let message = error(&mut session, "vector.mask.clip", json!({ "mask": art, "target": other }));
    assert!(message.contains("may not be inside a mask"), "the error says why: {message}");
}

/// A path may be put **into** a mask.
#[test]
fn a_path_may_be_put_into_a_mask() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    let more = rectangle(&mut session, 1.0, 1.0, 2.0, 2.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    session
        .execute("vector.mask.add", &json!({ "mask": clip, "target": more }))
        .expect("the path is put into the mask");
    let node = session.document().node(clip).expect("the mask is in the document");
    let children: Vec<u64> = node.children.iter().map(|child| child.id).collect();
    assert_eq!(children, vec![art, more], "both paths are under the mask");
}

/// A mask may be **released**: it stops clipping, and the paths under
/// it come out.
#[test]
fn a_mask_may_be_released() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    session.execute("vector.mask.release", &json!({ "mask": clip })).expect("the mask is released");
    let node = session.document().node(clip).expect("the path is in the document");
    assert_eq!(node.kind, "vector.path", "the mask is a path again");
    assert!(node.children.is_empty(), "and nothing is under it");
    let art_node = session.document().node(art).expect("the art is in the document");
    assert!(art_node.children.is_empty(), "and the art is out of it");
}

/// The paths under a mask are drawn **by the mask**, and not by
/// themselves.
#[test]
fn the_paths_under_a_mask_are_drawn_by_the_mask() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    session
        .execute("vector.path.fill", &json!({ "path": art, "colour": "#0000ff" }))
        .expect("the path is filled");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    let drawn = canvas.drawn.clone();
    assert_eq!(drawn.len(), 2, "the clip and the art are drawn: {drawn:?}");
    assert!(drawn[0].starts_with("path("), "and they are paths: {drawn:?}");

    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let mut canvas = RecordingCanvas::default();
    session.paint(&mut canvas);
    let drawn = canvas.drawn.clone();
    assert_eq!(drawn.len(), 1, "and one thing is drawn under the mask: {drawn:?}");
    assert!(drawn[0].starts_with("path("), "and it is the clipped path: {drawn:?}");
}

/// A path under a mask is only **there** where the clip is.
#[test]
fn a_path_under_a_mask_is_only_there_where_the_clip_is() {
    let mut session = session();
    let clip = rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let art = rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    session.execute("vector.mask.clip", &json!({ "mask": clip, "target": art })).expect("the mask is made");
    let ecosystem = ecosystem();
    let kind = ecosystem.kinds.get("vector.path").expect("the path kind is there");
    let node = session.document().node(art).expect("the art is in the document");
    let document = session.document();
    let inside = (kind.hit)(node, document, craftkit_sdk::Point { x: 7.0, y: 7.0 });
    let outside = (kind.hit)(node, document, craftkit_sdk::Point { x: 12.0, y: 12.0 });
    assert!(inside, "the point inside the clip is in the art");
    assert!(!outside, "and the point outside it is not");
}
