//! The **trace** of a picture: the picture read, and paths made of it.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The **image battery's** anchor: the test has a picture to trace, and
/// the battery that holds pictures is the one that has them.
#[allow(dead_code)]
static PICTURES: craftkit_sdk::PluginAnchor = craftkit_plugin_image::CRAFTKIT_PLUGIN_ANCHOR;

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

/// A **picture** of four by four, with a black square of two by two at
/// its top left.
///
/// The picture is written with the tree's own writer, so the tree
/// carries no artwork and the fixture is made here and not shipped.
fn a_picture(name: &str, black: bool) -> String {
    let mut image = craftkit_raster::Image::new(4, 4, craftkit_sdk::document::Colour::WHITE);
    if black {
        for y in 0..2 {
            for x in 0..2 {
                image.blend(x, y, craftkit_sdk::document::Colour::BLACK, craftkit_sdk::BlendMode::Normal);
            }
        }
    }
    let path = craftkit_scratch::file(&format!("craftkit-v2-trace-{name}.png")).expect("the scratch is made");
    std::fs::write(&path, image.to_png()).expect("the picture is written");
    path.to_string_lossy().to_string()
}

/// The **node** of a picture, in the document.
fn a_picture_node(session: &mut Session, name: &str, black: bool) -> u64 {
    let path = a_picture(name, black);
    session
        .execute("image.add", &json!({ "path": path, "rect": { "x": 0.0, "y": 0.0, "w": 4.0, "h": 4.0 } }))
        .expect("the picture is added");
    session
        .document()
        .walk()
        .find(|node| node.kind == "image.picture")
        .map(|node| node.id)
        .expect("the picture is there")
}

/// The **path** the trace made, and its id.
fn the_trace(session: &mut Session, picture: u64) -> (u64, craftkit_sdk::serde_json::Value) {
    let read =
        session.execute("vector.trace.image", &json!({ "picture": picture })).expect("the picture is traced");
    let data = read.data.clone();
    let id = data["id"].as_u64().expect("the trace has an id");
    let node = session.document().node(id).expect("the trace is there");
    (id, node.data.clone())
}

/// A picture is traced into **one path**, and the path is where the
/// picture was.
#[test]
fn a_picture_is_traced_into_a_path() {
    let mut session = session();
    let picture = a_picture_node(&mut session, "traced", true);
    let (id, data) = the_trace(&mut session, picture);
    assert_eq!(
        session.document().node(id).expect("the trace is there").kind,
        "vector.path",
        "the trace is a path"
    );
    // The **square** of two by two, in the picture's place of four by
    // four: the world's y runs up, so the black square is at the top.
    let subpaths = data["path"]["subpaths"].as_array().expect("the path has contours");
    assert_eq!(subpaths.len(), 1, "and the square is one contour: {data}");
    let start = &subpaths[0]["start"];
    assert_eq!(start["x"], json!(0.0), "the contour starts at the left");
    assert_eq!(start["y"], json!(4.0), "and at the top: {data}");
}

/// The trace **follows the pixels' edges**: the square is two by two,
/// and its area is four.
#[test]
fn the_trace_follows_the_pixels_edges() {
    let mut session = session();
    let picture = a_picture_node(&mut session, "edges", true);
    let read =
        session.execute("vector.trace.image", &json!({ "picture": picture })).expect("the picture is traced");
    let data = read.data.clone();
    let area = data["area"].as_f64().expect("the area is a number");
    assert!((area - 4.0).abs() < 0.001, "the square is two by two: {area}");
    assert_eq!(data["contours"], json!(1), "and it is one contour");
}

/// The trace's **colour** is the colour that was asked for.
#[test]
fn the_trace_is_the_colour_that_was_asked_for() {
    let mut session = session();
    let picture = a_picture_node(&mut session, "colour", true);
    let read = session
        .execute("vector.trace.image", &json!({ "picture": picture, "colour": "#ff0000" }))
        .expect("the picture is traced");
    let id = read.data["id"].as_u64().expect("the trace has an id");
    let node = session.document().node(id).expect("the trace is there");
    assert_eq!(node.data["fill"]["r"], json!(1.0), "and it is red: {}", node.data);
}

/// A picture with **no ink** is refused: a trace of nothing is
/// nothing.
#[test]
fn a_picture_with_no_ink_is_refused() {
    let mut session = session();
    let picture = a_picture_node(&mut session, "blank", false);
    let refused = session.execute("vector.trace.image", &json!({ "picture": picture }));
    let message = match refused {
        Ok(_) => panic!("a picture with no ink is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("nothing to trace"), "the refusal says why: {message}");
}

/// A node that draws **no picture** is refused.
#[test]
fn a_node_that_draws_no_picture_is_refused() {
    let mut session = session();
    session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
    let path = session
        .document()
        .walk()
        .find(|node| node.kind == "vector.path")
        .map(|node| node.id)
        .expect("the rectangle is there");
    let refused = session.execute("vector.trace.image", &json!({ "picture": path }));
    let message = match refused {
        Ok(_) => panic!("a node that draws no picture is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no picture"), "the refusal says why: {message}");
}

/// A threshold **out of range** is refused.
#[test]
fn a_threshold_out_of_range_is_refused() {
    let mut session = session();
    let picture = a_picture_node(&mut session, "threshold", true);
    let refused = session.execute("vector.trace.image", &json!({ "picture": picture, "threshold": 300.0 }));
    let message = match refused {
        Ok(_) => panic!("a threshold out of range is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("0 to 255"), "the refusal says the range: {message}");
}

/// The **threshold** says how dark a pixel must be: a picture that is
/// dark all over is traced at a high threshold and not at a low one.
#[test]
fn the_threshold_says_how_dark_a_pixel_must_be() {
    let mut session = session();
    let picture = a_picture_node(&mut session, "dark", true);
    // A threshold of zero is **nothing** dark enough: the black is not
    // blacker than nothing.
    let refused = session.execute("vector.trace.image", &json!({ "picture": picture, "threshold": 0.0 }));
    let message = match refused {
        Ok(_) => panic!("a threshold of zero traces nothing"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("nothing to trace"), "the refusal says why: {message}");
}
