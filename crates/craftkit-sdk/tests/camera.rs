//! **The zoom of the view**: the camera fits the whole and fits a selection.
//!
//! The camera is the session's one view type, and its framing works out a
//! new camera from a rectangle and the size of the screen. The two commands
//! put the session's camera where that framing says: the whole document's
//! bounds, or the bounds of the selected nodes.

use craftkit_sdk::command::{CommandRun, CommandSpec};
use craftkit_sdk::document::Rect;
use craftkit_sdk::error::ParamDoc;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Doc, Ecosystem, EngineError, Outcome, Point, Session};

/// The four parameters the test command takes: a rectangle.
const X_PARAM: ParamDoc = ParamDoc::optional("x", Doc::Number, "Where it starts.");
const Y_PARAM: ParamDoc = ParamDoc::optional("y", Doc::Number, "Where it starts.");
const W_PARAM: ParamDoc = ParamDoc::optional("w", Doc::Number, "How wide it is.");
const H_PARAM: ParamDoc = ParamDoc::optional("h", Doc::Number, "How tall it is.");

/// A session over the SDK's own commands, and a command that adds a node.
///
/// The document is handed out only to a command, so a test that wants a
/// node has to **ask** for one — the same way any other caller does.
fn session() -> Session {
    let ecosystem = Ecosystem::from_inventory().expect("the ecosystem is built");
    let mut commands = ecosystem.commands;
    commands
        .register(CommandSpec {
            id: "test.add",
            label: "Add",
            area: "test",
            capability: "command",
            layer: "core",
            icon: "plus",
            doc: "Add a node at a rectangle.",
            shortcut: None,
            menu: &["test"],
            params: &[X_PARAM, Y_PARAM, W_PARAM, H_PARAM],
            mutates: true,
            example: false,
            undoable: true,
            journal: true,
            enabled: craftkit_sdk::always,
            run: CommandRun::Dynamic(std::sync::Arc::new(|session, params| {
                let number = |name: &str, default: f64| {
                    params.get(name).and_then(|value| value.as_f64()).unwrap_or(default)
                };
                let rect =
                    Rect::new(number("x", 0.0), number("y", 0.0), number("w", 10.0), number("h", 10.0));
                let id = session.document_mut()?.add_node("node", "shape.rect", Some(rect));
                Ok(Outcome::changed(format!("added {id}")).with_data(json!({ "id": id })))
            })),
        })
        .expect("the test command is registered");
    Session::new(commands, ecosystem.kinds)
}

/// Add a node at a rectangle and answer its id.
fn add(session: &mut Session, x: f64, y: f64, w: f64, h: f64) -> u64 {
    let outcome =
        session.execute("test.add", &json!({ "x": x, "y": y, "w": w, "h": h })).expect("the node is added");
    outcome.data["id"].as_u64().expect("the answer names the node")
}

/// Two nodes at known places: one small box at the origin and one far away.
fn two_nodes(session: &mut Session) -> (u64, u64) {
    let a = add(session, 0.0, 0.0, 10.0, 10.0);
    let b = add(session, 90.0, 40.0, 10.0, 10.0);
    (a, b)
}

/// The fit shows the **whole** document: every corner of its bounds is on
/// screen.
#[test]
fn the_fit_shows_the_whole() {
    let mut session = session();
    let _ = two_nodes(&mut session);
    let outcome = session
        .execute("sdk.camera.fit", &json!({ "width": 200.0, "height": 50.0 }))
        .expect("the camera fits");
    // The bounds are (0, 0, 100, 50); 200 / 100 and 50 / 50 are 2 and 1,
    // and the smaller is the zoom.
    assert_eq!(session.camera().zoom(), 1.0, "the whole is shown: {outcome:?}");
    assert_eq!(session.camera().offset(), Point::new(50.0, 25.0), "the middle is the middle of the bounds");
    let visible = session.camera().visible(100.0, 25.0);
    for corner in
        [Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(0.0, 50.0), Point::new(100.0, 50.0)]
    {
        assert!(visible.contains(corner), "the corner {corner:?} is on screen: {visible:?}");
    }
    assert_eq!(outcome.data["zoom"], json!(1.0), "the answer says the zoom");
    assert_eq!(outcome.data["bounds"], json!({ "x": 0.0, "y": 0.0, "w": 100.0, "h": 50.0 }));
}

/// The fit to a **selection** shows the selection, and not the rest.
#[test]
fn the_fit_to_a_selection_shows_the_selection() {
    let mut session = session();
    let (a, _b) = two_nodes(&mut session);
    session.select_ids(&[a]);
    let outcome = session
        .execute("sdk.camera.fit.selection", &json!({ "width": 100.0, "height": 100.0 }))
        .expect("the selection is fitted");
    // The selection's bounds are (0, 0, 10, 10): a hundred by a hundred is
    // a zoom of ten about the middle (5, 5).
    assert_eq!(session.camera().zoom(), 10.0, "the selection fills the screen: {outcome:?}");
    assert_eq!(session.camera().offset(), Point::new(5.0, 5.0), "the middle is the middle of the selection");
    let visible = session.camera().visible(50.0, 50.0);
    assert!(visible.contains(Point::new(0.0, 0.0)), "the selection's corner is on screen: {visible:?}");
    assert!(visible.contains(Point::new(10.0, 10.0)), "and the other corner too: {visible:?}");
    assert!(
        !visible.intersects(Rect::new(90.0, 40.0, 10.0, 10.0)),
        "the node that is not selected is off screen: {visible:?}"
    );
}

/// A selection that is **empty** is refused.
#[test]
fn a_selection_that_is_empty_is_refused() {
    let mut session = session();
    let _ = two_nodes(&mut session);
    session.clear_selection();
    let error = session.execute("sdk.camera.fit.selection", &json!({})).expect_err("nothing is selected");
    assert!(error.to_string().contains("nothing is selected"), "the refusal says why: {error}");
}

/// A document with nothing in it is refused by the fit, and a screen with
/// no size is refused rather than clamped.
#[test]
fn a_fit_with_nothing_to_fit_or_no_screen_is_refused() {
    let mut session = session();
    let error = session
        .execute("sdk.camera.fit", &json!({ "width": 100.0, "height": 100.0 }))
        .expect_err("the document is empty");
    assert!(error.to_string().contains("nothing to fit"), "the refusal says why: {error}");
    let _ = two_nodes(&mut session);
    let error: EngineError = session
        .execute("sdk.camera.fit", &json!({ "width": 0.0, "height": 100.0 }))
        .expect_err("the screen has no width");
    assert!(error.to_string().contains("no size"), "the refusal says why: {error}");
}
