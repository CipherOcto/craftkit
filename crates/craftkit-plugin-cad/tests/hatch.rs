//! The **fill** of a drawing: a hatch, and the **patterns** it is
//! made of.

use craftkit_sdk::serde_json::{Value as Json, json};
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

/// A **drawing** with a block in it.
fn a_drawing(session: &mut Session) -> (u64, u64) {
    let outcome =
        session.execute("cad.drawing.add", &json!({ "name": "the drawing" })).expect("the drawing is added");
    let drawing = outcome.data["id"].as_u64().expect("the drawing has an id");
    let outcome = session
        .execute("cad.block.add", &json!({ "drawing": drawing, "name": "the model" }))
        .expect("the block is added");
    let block = outcome.data["id"].as_u64().expect("the block has an id");
    (drawing, block)
}

/// A **pattern** in the drawing's library.
fn a_pattern(session: &mut Session, drawing: u64, name: &str, angle: f64, spacing: f64) -> u64 {
    let outcome = session
        .execute(
            "cad.pattern.add",
            &json!({ "drawing": drawing, "name": name, "angle": angle, "spacing": spacing }),
        )
        .expect("the pattern is added");
    outcome.data["id"].as_u64().expect("the pattern has an id")
}

/// A **square** of a side, at a corner: the boundary of a hatch.
fn a_square(at: (f64, f64), side: f64) -> Vec<Json> {
    vec![
        json!({ "x": at.0, "y": at.1 }),
        json!({ "x": at.0 + side, "y": at.1 }),
        json!({ "x": at.0 + side, "y": at.1 + side }),
        json!({ "x": at.0, "y": at.1 + side }),
    ]
}

/// The **geometry** of an entity, read from the plan.
fn geometry_of(session: &mut Session, entity: u64) -> Json {
    let plan = session.evaluate();
    let item = plan.items.iter().find(|item| item.node == entity).expect("the entity is in the plan");
    item.value["geometry"].clone()
}

/// A pattern is an **entry** in the drawing's library.
#[test]
fn a_pattern_is_an_entry_in_the_library() {
    let mut session = session();
    let (drawing, _block) = a_drawing(&mut session);
    let pattern = a_pattern(&mut session, drawing, "the hatch", 45.0, 2.0);
    let node = session.document().node(pattern).expect("the pattern is there");
    assert_eq!(node.kind, "cad.pattern", "it is a pattern");
    assert_eq!(node.name, "the hatch", "and it is in the library under its name");
}

/// A hatch is filled with a **named** pattern, and the name is in the
/// library.
#[test]
fn a_hatch_names_the_pattern_it_is_filled_with() {
    let mut session = session();
    let (drawing, block) = a_drawing(&mut session);
    a_pattern(&mut session, drawing, "the hatch", 45.0, 2.0);
    let outcome = session
        .execute(
            "cad.entity.hatch.add",
            &json!({
                "block": block,
                "name": "the fill",
                "boundary": a_square((0.0, 0.0), 10.0),
                "pattern": "the hatch",
            }),
        )
        .expect("the hatch is added");
    let hatch = outcome.data["id"].as_u64().expect("the hatch has an id");
    assert_eq!(outcome.data["pattern"], json!("the hatch"), "and it says which pattern it is");
    let node = session.document().node(hatch).expect("the hatch is there");
    assert_eq!(node.kind, "cad.entity.hatch", "it is a hatch");
    // The pattern is **derived**: the hatch holds the boundary and the
    // relation, and not the angle and the spacing of the pattern.
    let geometry = geometry_of(&mut session, hatch);
    assert!(geometry.get("boundary").is_some(), "the hatch holds its boundary");
    assert!(geometry.get("angle").is_none(), "and not the angle of the pattern");
    let relations = session.document().relations_from(hatch, Some("cad.pattern"));
    assert_eq!(relations.len(), 1, "and it holds the edge to the pattern");
}

/// A pattern that is **not in the library** is refused by name.
#[test]
fn a_pattern_that_is_not_in_the_library_is_refused() {
    let mut session = session();
    let (drawing, block) = a_drawing(&mut session);
    a_pattern(&mut session, drawing, "the hatch", 45.0, 2.0);
    let error = session
        .execute(
            "cad.entity.hatch.add",
            &json!({
                "block": block,
                "name": "the fill",
                "boundary": a_square((0.0, 0.0), 10.0),
                "pattern": "the other hatch",
            }),
        )
        .expect_err("the library has no such pattern");
    assert!(error.to_string().contains("the other hatch"), "and the error says why: {error}");
}

/// A **boundary of two points** encloses nothing, and is refused.
#[test]
fn a_boundary_of_two_points_is_refused() {
    let mut session = session();
    let (drawing, block) = a_drawing(&mut session);
    a_pattern(&mut session, drawing, "the hatch", 45.0, 2.0);
    let error = session
        .execute(
            "cad.entity.hatch.add",
            &json!({
                "block": block,
                "name": "the fill",
                "boundary": [{ "x": 0.0, "y": 0.0 }, { "x": 1.0, "y": 1.0 }],
                "pattern": "the hatch",
            }),
        )
        .expect_err("two points enclose nothing");
    assert!(error.to_string().contains("encloses nothing"), "and the error says why: {error}");
}

/// A **spacing of nothing** is refused: a pattern of lines that are
/// all on one line is not a pattern.
#[test]
fn a_spacing_of_nothing_is_refused() {
    let mut session = session();
    let (drawing, _block) = a_drawing(&mut session);
    let error = session
        .execute(
            "cad.pattern.add",
            &json!({ "drawing": drawing, "name": "the hatch", "angle": 45.0, "spacing": 0.0 }),
        )
        .expect_err("a spacing of nothing is refused");
    assert!(error.to_string().contains("above nothing"), "and the error says why: {error}");
}

/// The hatch is **drawn**: the lines of its pattern, and they are
/// drawn through the kit's own seam.
#[test]
fn a_hatch_is_drawn_as_the_lines_of_its_pattern() {
    let mut session = session();
    let (drawing, block) = a_drawing(&mut session);
    a_pattern(&mut session, drawing, "the hatch", 0.0, 2.0);
    let outcome = session
        .execute(
            "cad.entity.hatch.add",
            &json!({
                "block": block,
                "name": "the fill",
                "boundary": a_square((0.0, 0.0), 10.0),
                "pattern": "the hatch",
            }),
        )
        .expect("the hatch is added");
    let hatch = outcome.data["id"].as_u64().expect("the hatch has an id");
    // The drawing is painted into a **recorder**, and the recorder says
    // what was drawn: a square of ten with a spacing of two is four
    // lines in it.
    let mut canvas = craftkit_sdk::RecordingCanvas::default();
    session.paint(&mut canvas);
    let paths = canvas.drawn.iter().filter(|line| line.starts_with("path(")).count();
    assert_eq!(paths, 4, "the hatch is drawn as its lines: {paths} path(s)");
    assert!(canvas.drawn.iter().any(|line| line.contains("1 segment")), "and each line is a path of its own");
    let _ = hatch;
}
