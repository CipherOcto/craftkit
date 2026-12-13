//! The **writing** of a drawing as a PDF file.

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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdf-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **rectangle** of ten by ten, and its id.
fn a_rectangle(session: &mut Session) -> u64 {
    session
        .execute("vector.rectangle", &json!({ "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 }))
        .expect("the rectangle is added");
    session
        .document()
        .walk()
        .find(|node| node.kind == "vector.path")
        .map(|node| node.id)
        .expect("the rectangle is there")
}

/// The **file** a drawing is written as.
fn the_file(session: &mut Session, name: &str) -> Vec<u8> {
    let directory = directory(name);
    let path = format!("{directory}/drawing.pdf");
    session.execute("vector.export.pdf", &json!({ "path": path })).expect("the drawing is written");
    std::fs::read(&path).expect("the file is there")
}

/// A drawing is written as a **PDF file**: the file says it is one, and
/// the page is as big as the drawing.
#[test]
fn a_drawing_is_written_as_a_pdf_file() {
    let mut session = session();
    a_rectangle(&mut session);
    let file = the_file(&mut session, "rectangle");
    assert!(file.starts_with(b"%PDF"), "it is a PDF: {file:?}");
    assert!(file.ends_with(b"%%EOF\n"), "and it is finished: {file:?}");
    let text = String::from_utf8_lossy(&file);
    assert!(text.contains("/MediaBox [0 0 10 10]"), "the page is the drawing: {text}");
}

/// The **path** is drawn on the page: the file says where the corners
/// are.
#[test]
fn the_path_is_drawn_on_the_page() {
    let mut session = session();
    a_rectangle(&mut session);
    let file = the_file(&mut session, "path");
    let text = String::from_utf8_lossy(&file);
    // The rectangle's corners, in the page's own coordinates.
    assert!(text.contains("0 0 m"), "the corner is on the page: {text}");
    assert!(text.contains("10 0 l"), "and the next one: {text}");
}

/// A drawing with **no path** is refused: a file with nothing in it is
/// not a drawing.
#[test]
fn a_drawing_with_no_path_is_refused() {
    let mut session = session();
    let directory = directory("empty");
    let path = format!("{directory}/drawing.pdf");
    let refused = session.execute("vector.export.pdf", &json!({ "path": path }));
    let message = match refused {
        Ok(_) => panic!("a drawing with no path is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no path"), "the refusal says why: {message}");
}

/// A file with **no path** is refused.
#[test]
fn a_file_with_no_path_is_refused() {
    let mut session = session();
    a_rectangle(&mut session);
    let refused = session.execute("vector.export.pdf", &json!({ "path": "  " }));
    assert!(refused.is_err(), "a file with no path is refused");
}

/// The **line** of a path is drawn on the page too, and the file says
/// how wide it is.
#[test]
fn the_line_of_a_path_is_drawn() {
    let mut session = session();
    session
        .execute("vector.line", &json!({ "x1": 0.0, "y1": 0.0, "x2": 10.0, "y2": 0.0, "stroke": "#ff0000" }))
        .expect("the line is added");
    let file = the_file(&mut session, "line");
    let text = String::from_utf8_lossy(&file);
    assert!(text.contains(" w"), "the line has a width: {text}");
    assert!(text.contains("1 0 0 RG"), "and a colour: {text}");
}
