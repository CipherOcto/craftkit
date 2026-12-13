//! The **live paint** of a path: its faces, each with its own fill.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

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

/// A **rectangle** and its id.
fn a_rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    session
        .document()
        .walk()
        .filter(|node| node.kind == "vector.path")
        .last()
        .map(|node| node.id)
        .expect("the rectangle is there")
}

/// The **payload** of a path.
fn payload_of(session: &Session, id: u64) -> craftkit_sdk::serde_json::Value {
    session.document().node(id).expect("the path is there").data.clone()
}

/// A path's face may be **painted**, and the face's own fill is kept.
#[test]
fn a_face_may_be_painted() {
    let mut session = session();
    let path = a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 5.0, "y": 5.0, "colour": "#ff0000" }))
        .expect("the face is painted");
    let payload = payload_of(&session, path);
    let faces = payload["faces"].as_array().expect("the faces are a list");
    assert_eq!(faces.len(), 1, "the path has one face");
    assert_eq!(faces[0]["fill"]["r"], json!(1.0), "and it is painted red");
    assert_eq!(faces[0]["at"]["x"], json!(5.0), "and the point names it");
}

/// The face is **drawn** over the path, with its own fill.
#[test]
fn the_face_is_drawn_over_the_path() {
    let mut session = session();
    let path = a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let mut canvas = craftkit_sdk::document::RecordingCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 1, "only the path is drawn: {:?}", canvas.drawn);
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 5.0, "y": 5.0, "colour": "#ff0000" }))
        .expect("the face is painted");
    let mut canvas = craftkit_sdk::document::RecordingCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 2, "and the face is drawn over it: {:?}", canvas.drawn);
}

/// A point in **no face** is refused: there is no face under it.
#[test]
fn a_point_in_no_face_is_refused() {
    let mut session = session();
    let path = a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let refused = session
        .execute("vector.paint.live", &json!({ "path": path, "x": 50.0, "y": 50.0, "colour": "#ff0000" }));
    let message = match refused {
        Ok(_) => panic!("a point in no face is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no face"), "the refusal says why: {message}");
}

/// A face may be **taken away**, and then the path is painted with its
/// own fill again.
#[test]
fn a_face_may_be_taken_away() {
    let mut session = session();
    let path = a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 5.0, "y": 5.0, "colour": "#ff0000" }))
        .expect("the face is painted");
    session
        .execute("vector.paint.live.clear", &json!({ "path": path, "x": 5.0, "y": 5.0 }))
        .expect("the face is taken away");
    let payload = payload_of(&session, path);
    assert!(payload["faces"].as_array().expect("the faces are a list").is_empty(), "and there are none");
    let mut canvas = craftkit_sdk::document::RecordingCanvas::default();
    session.paint(&mut canvas);
    assert_eq!(canvas.drawn.len(), 1, "and only the path is drawn: {:?}", canvas.drawn);
}

/// Painting a face again **replaces** its fill: a face is one face, and
/// two points in it are one face and not two.
#[test]
fn painting_a_face_again_replaces_its_fill() {
    let mut session = session();
    let path = a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 2.0, "y": 2.0, "colour": "#ff0000" }))
        .expect("the face is painted");
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 8.0, "y": 8.0, "colour": "#0000ff" }))
        .expect("the face is painted again");
    let payload = payload_of(&session, path);
    let faces = payload["faces"].as_array().expect("the faces are a list");
    assert_eq!(faces.len(), 1, "and there is still one face: {payload}");
    assert_eq!(faces[0]["fill"]["b"], json!(1.0), "and it is painted blue");
}

/// A path with **two** contours has **two** faces, and each one is
/// painted on its own.
#[test]
fn a_path_with_two_contours_has_two_faces() {
    let mut session = session();
    let outer = a_rectangle(&mut session, 0.0, 0.0, 20.0, 20.0);
    let inner = a_rectangle(&mut session, 5.0, 5.0, 10.0, 10.0);
    // The two are **one path**: the inner is a hole in the outer.
    session
        .execute("vector.path.subtract", &json!({ "first": outer, "second": inner }))
        .expect("the inner is a hole in the outer");
    let path = session
        .document()
        .walk()
        .filter(|node| node.kind == "vector.path")
        .last()
        .map(|node| node.id)
        .expect("the path is there");
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 2.0, "y": 2.0, "colour": "#ff0000" }))
        .expect("the outer face is painted");
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 10.0, "y": 10.0, "colour": "#0000ff" }))
        .expect("the inner face is painted");
    let payload = payload_of(&session, path);
    let faces = payload["faces"].as_array().expect("the faces are a list");
    assert_eq!(faces.len(), 2, "and the path has two faces: {payload}");
}

/// The reader says what faces a path has, and how big they are.
#[test]
fn the_faces_are_read() {
    let mut session = session();
    let path = a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    session
        .execute("vector.paint.live", &json!({ "path": path, "x": 5.0, "y": 5.0, "colour": "#ff0000" }))
        .expect("the face is painted");
    let read =
        session.execute("vector.paint.live.read", &json!({ "path": path })).expect("the faces are read");
    let data = read.data.clone();
    let faces = data["faces"].as_array().expect("the faces are a list");
    assert_eq!(faces.len(), 1, "the path has one face");
    assert_eq!(faces[0]["missing"], json!(false), "and it is there");
    let area = faces[0]["area"].as_f64().expect("the area is a number");
    assert!((area - 100.0).abs() < 0.01, "and it is as big as the rectangle: {area}");
}
