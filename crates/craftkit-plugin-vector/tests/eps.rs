//! The **reading** of an EPS file.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, FormatValue, Session};

use craftkit_plugin_vector::{MAX_EPS_PATHS, MAX_EPS_POINTS, MAX_EPS_TOKENS};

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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-eps-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **rectangle** of ten by ten.
fn a_rectangle(session: &mut Session) {
    session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
}

/// The **file** of a drawing, written as an EPS file.
fn the_eps_file(session: &mut Session, name: &str) -> String {
    let directory = directory(name);
    let path = format!("{directory}/drawing.eps");
    session.execute("vector.export.eps", &json!({ "path": path })).expect("the file is written");
    path
}

/// A drawing written as an EPS file is **read back**: the paths of the
/// file are the paths of the drawing.
#[test]
fn a_drawing_written_as_an_eps_file_is_read_back() {
    let mut session = session();
    a_rectangle(&mut session);
    let path = the_eps_file(&mut session, "round-trip");
    session.execute("vector.eps.import", &json!({ "path": path })).expect("the file is read");
    let paths: Vec<_> = session.document().walk().filter(|node| node.kind == "vector.path").collect();
    assert_eq!(paths.len(), 2, "the drawing has its rectangle and the one that was read");
    let read = paths[1];
    let vector = craftkit_plugin_vector::VectorNode::from_json(&read.data).expect("the path is read");
    let placed = vector.placed();
    assert_eq!(placed.subpaths.len(), 1, "the path has one contour");
    let box_ = craftkit_vector_geom::bounds(&placed);
    assert!((box_.x - 0.0).abs() < 0.01, "and it is where it was: {box_:?}");
    assert!((box_.w - 10.0).abs() < 0.01, "and as wide as it was: {box_:?}");
    assert!((box_.h - 10.0).abs() < 0.01, "and as tall: {box_:?}");
}

/// A file of **PostScript** is read: the points of its path are the
/// points of the file.
#[test]
fn a_file_of_postscript_is_read() {
    let directory = directory("postscript");
    let path = format!("{directory}/drawing.eps");
    let text = "%!PS-Adobe-3.0 EPSF-3.0\n\
%%BoundingBox: 0 0 30 20\n\
newpath 0 0 moveto 30 0 lineto 30 20 lineto closepath 0 0 0 setrgbcolor fill\n\
showpage\n";
    std::fs::write(&path, text).expect("the file is written");
    let mut session = session();
    session.execute("vector.eps.import", &json!({ "path": path })).expect("the file is read");
    let paths: Vec<_> = session.document().walk().filter(|node| node.kind == "vector.path").collect();
    assert_eq!(paths.len(), 1, "the file holds one path");
    let vector = craftkit_plugin_vector::VectorNode::from_json(&paths[0].data).expect("the path is read");
    let placed = vector.placed();
    assert_eq!(placed.subpaths.len(), 1, "the path has one contour");
    let box_ = craftkit_vector_geom::bounds(&placed);
    assert!((box_.w - 30.0).abs() < 0.01, "the path is as wide as the file says: {box_:?}");
    assert!((box_.h - 20.0).abs() < 0.01, "and as tall: {box_:?}");
}

/// The **curve** of a file is read as a curve.
#[test]
fn a_curve_is_read_as_a_curve() {
    let directory = directory("curve");
    let path = format!("{directory}/drawing.eps");
    let text = "%!PS-Adobe-3.0 EPSF-3.0\n\
newpath 0 0 moveto 10 0 20 10 30 0 curveto stroke\n\
showpage\n";
    std::fs::write(&path, text).expect("the file is written");
    let mut session = session();
    session.execute("vector.eps.import", &json!({ "path": path })).expect("the file is read");
    let paths: Vec<_> = session.document().walk().filter(|node| node.kind == "vector.path").collect();
    assert_eq!(paths.len(), 1, "the file holds one path");
    let vector = craftkit_plugin_vector::VectorNode::from_json(&paths[0].data).expect("the path is read");
    let placed = vector.placed();
    let segments = &placed.subpaths[0].segments;
    assert_eq!(segments.len(), 1, "the path holds one segment");
    assert!(matches!(segments[0], craftkit_sdk::Segment::Cubic { .. }), "and it is a curve");
}

/// A file that **draws text** says so: the text is not read.
#[test]
fn a_file_that_draws_text_says_so() {
    let directory = directory("text");
    let path = format!("{directory}/drawing.eps");
    let text = "%!PS-Adobe-3.0 EPSF-3.0\n\
/Helvetica findfont 12 scalefont setfont 0 0 moveto (hello) show\n\
showpage\n";
    std::fs::write(&path, text).expect("the file is written");
    let mut session = session();
    let outcome = session.execute("vector.eps.import", &json!({ "path": path }));
    assert!(outcome.is_err(), "the file is refused: it holds no path");
    let message = format!("{outcome:?}");
    assert!(message.contains("text"), "and the refusal says what it could not read: {message}");
}

/// A file with **no path** in it is refused.
#[test]
fn a_file_with_no_path_is_refused() {
    let directory = directory("empty");
    let path = format!("{directory}/drawing.eps");
    std::fs::write(&path, "%!PS-Adobe-3.0 EPSF-3.0\nshowpage\n").expect("the file is written");
    let mut session = session();
    let outcome = session.execute("vector.eps.import", &json!({ "path": path }));
    assert!(outcome.is_err(), "the file is refused");
}

/// A file that is **not there** is refused.
#[test]
fn a_file_that_is_not_there_is_refused() {
    let directory = directory("missing");
    let path = format!("{directory}/drawing.eps");
    let mut session = session();
    let outcome = session.execute("vector.eps.import", &json!({ "path": path }));
    assert!(outcome.is_err(), "the file is refused");
}

/// The **bounds** of the reader are the bounds it says they are.
#[test]
fn the_bounds_of_the_reader_are_named() {
    let tokens = MAX_EPS_TOKENS;
    let paths = MAX_EPS_PATHS;
    let points = MAX_EPS_POINTS;
    assert!(tokens > 0, "a file may hold something");
    assert!(paths > 0 && points > 0, "and it may draw something");
}
