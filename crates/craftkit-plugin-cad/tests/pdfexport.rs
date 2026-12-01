//! The **PDF** a drawing is written as.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the cad battery.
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

/// A **drawing** with a line and a circle in it.
fn a_drawing(session: &mut Session) -> u64 {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "*Model_Space" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
    session
        .execute(
            "cad.entity.line.add",
            &json!({
                "block": block,
                "name": "the line",
                "from": { "x": 0.0, "y": 0.0 },
                "to": { "x": 100.0, "y": 50.0 },
            }),
        )
        .expect("the line is added");
    session
        .execute(
            "cad.entity.circle.add",
            &json!({
                "block": block,
                "name": "the circle",
                "center": { "x": 50.0, "y": 25.0 },
                "radius": 20.0,
            }),
        )
        .expect("the circle is added");
    drawing
}

/// A **path** of this test's own.
fn a_path(name: &str) -> String {
    craftkit_scratch::file(&format!("craftkit-v2-cadpdf-{name}-{}", std::process::id()))
        .expect("the scratch is made")
        .to_string_lossy()
        .to_string()
}

/// A drawing is written as a **PDF file**.
#[test]
fn a_drawing_is_written_as_a_pdf_file() {
    let mut session = session();
    let drawing = a_drawing(&mut session);
    let path = a_path("drawn");
    let outcome = session
        .execute("cad.export.pdf", &json!({ "path": path, "drawing": drawing }))
        .expect("the drawing is written");
    assert_eq!(outcome.data["entities"], json!(2), "the file holds the two entities");
    assert!(outcome.data["bytes"].as_u64().expect("the file has bytes") > 0, "and it is not empty");
    let bytes = std::fs::read(&path).expect("the file is read");
    assert!(bytes.starts_with(b"%PDF"), "and it is a PDF: {:?}", &bytes[..8]);
    assert!(bytes.ends_with(b"%%EOF\n"), "and it is finished");
}

/// The drawing is **fitted** to the page, and the scale is derived
/// from its extents.
#[test]
fn a_drawing_is_fitted_to_the_page() {
    let mut session = session();
    let drawing = a_drawing(&mut session);
    let path = a_path("fitted");
    let outcome = session
        .execute("cad.export.pdf", &json!({ "path": path, "drawing": drawing }))
        .expect("the drawing is written");
    let scale = outcome.data["scale"].as_f64().expect("the answer says the scale");
    assert!(scale > 0.0, "the scale is a number above nothing");
    // The drawing is a hundred wide, and the page is A4: the scale is
    // the page's width less its margins, over the drawing's width.
    let across = (595.28 - 2.0 * 36.0) / 100.0;
    assert!((scale - across).abs() < 0.001, "and it is the page's width over the drawing's");
}

/// A node that is **not a drawing** is refused.
#[test]
fn a_node_that_is_not_a_drawing_is_refused() {
    let mut session = session();
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let error = session
        .execute("cad.export.pdf", &json!({ "path": a_path("wrong"), "drawing": drawing + 1 }))
        .expect_err("there is no drawing there");
    assert!(error.to_string().contains("there is no drawing"), "and the error says why: {error}");
}

/// A **path that is not a path** is refused.
#[test]
fn a_path_that_is_not_a_path_is_refused() {
    let mut session = session();
    let drawing = a_drawing(&mut session);
    let error = session
        .execute("cad.export.pdf", &json!({ "path": "  ", "drawing": drawing }))
        .expect_err("a file has a path");
    assert!(error.to_string().contains("has a path"), "and the error says why: {error}");
}
