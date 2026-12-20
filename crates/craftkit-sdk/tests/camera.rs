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
use craftkit_sdk::{Camera, Doc, Ecosystem, EngineError, Outcome, Point, Session};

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

/// A number is **close** to another within a tolerance.
fn close(one: f64, other: f64, tolerance: f64) -> bool {
    (one - other).abs() <= tolerance
}

/// **The six-degree camera** orbits its target: the turns and the distance
/// place the eye, the eye is derived and not stored, and the target it looks
/// at is the target it was given.
#[test]
fn the_six_degree_camera_orbits_its_target() {
    let mut session = session();
    assert!(!session.camera().is_sixdof(), "the camera starts as the planar camera");

    let outcome = session
        .execute(
            "camera.sixdof.orbit",
            &json!({
                "reference": { "x": 0.0, "y": 0.0, "z": 1.0 },
                "yaw": 0.5,
                "pitch": 0.25,
                "roll": 0.1,
                "distance": 20.0,
                "target": { "x": 1.0, "y": 2.0, "z": 3.0 },
            }),
        )
        .expect("the camera orbits");
    assert!(session.camera().is_sixdof(), "the camera is the six-degree camera now");
    let pose = session.camera().orbit().expect("the camera has an orbit");
    assert_eq!(pose.yaw(), 0.5, "the yaw is the yaw given");
    assert_eq!(pose.pitch(), 0.25, "the pitch is the pitch given");
    assert_eq!(pose.roll(), 0.1, "the roll is the roll given");
    assert_eq!(pose.distance(), 20.0, "the distance is the distance given");
    assert_eq!(pose.target(), [1.0, 2.0, 3.0], "and it looks at the target given");
    assert_eq!(pose.reference(), [0.0, 0.0, 1.0], "in the reference frame given");
    assert_eq!(outcome.data["distance"], json!(20.0), "the answer says the distance");
    assert_eq!(outcome.data["target"], json!({ "x": 1.0, "y": 2.0, "z": 3.0 }), "and the target");

    // The eye is derived: twenty units from the target, raised by the pitch.
    let eye = pose.eye();
    let dx = eye[0] - 1.0;
    let dy = eye[1] - 2.0;
    let dz = eye[2] - 3.0;
    assert!(close((dx * dx + dy * dy + dz * dz).sqrt(), 20.0, 1e-9), "the eye is the distance away: {eye:?}");
    assert!(close(dz, 20.0 * 0.25f64.sin(), 1e-9), "and raised by the pitch: {eye:?}");
    assert_eq!(outcome.data["eye"], json!(eye), "the answer says where the eye is");

    // With no turn the eye is along the reference frame's first axis, and a
    // quarter turn puts it along the second: the orbit goes round the target.
    session
        .execute(
            "camera.sixdof.orbit",
            &json!({ "reference": { "x": 0.0, "y": 0.0, "z": 1.0 }, "yaw": 0.0, "pitch": 0.0 }),
        )
        .expect("the camera turns back");
    let level = session.camera().orbit().expect("the camera has an orbit");
    assert_eq!(level.distance(), 20.0, "the distance is kept when it is not given");
    assert_eq!(level.target(), [1.0, 2.0, 3.0], "and the target is kept");
    let eye = level.eye();
    assert!(close(eye[0], 21.0, 1e-9) && close(eye[1], 2.0, 1e-9) && close(eye[2], 3.0, 1e-9), "{eye:?}");

    session
        .execute(
            "camera.sixdof.orbit",
            &json!({ "reference": { "x": 0.0, "y": 0.0, "z": 1.0 }, "yaw": std::f64::consts::FRAC_PI_2 }),
        )
        .expect("the camera turns a quarter");
    let quarter = session.camera().orbit().expect("the camera has an orbit").eye();
    assert!(
        close(quarter[0], 1.0, 1e-9) && close(quarter[1], 22.0, 1e-9) && close(quarter[2], 3.0, 1e-9),
        "a quarter turn moves the eye to the other side: {quarter:?}"
    );
}

/// The **caps**: the six-degree camera's distance is held to its own cap and
/// a distance past it is refused rather than clamped, and the planar
/// camera's behaviour is kept where the two agree.
#[test]
fn the_six_degree_camera_holds_its_own_caps_and_keeps_the_planar_behaviour() {
    let mut session = session();
    let _ = two_nodes(&mut session);
    let planar = *session.camera();

    for distance in [0.0, -1.0, 1e-9, 1e12] {
        let error = session
            .execute(
                "camera.sixdof.orbit",
                &json!({ "reference": { "x": 0.0, "y": 0.0, "z": 1.0 }, "distance": distance }),
            )
            .expect_err("a distance past the six-degree camera's caps is refused");
        let text = error.to_string();
        assert!(text.contains("refused rather than clamped"), "the refusal says it is not clamped: {text}");
        assert!(
            text.contains(&Camera::SIXDOF_MIN_DISTANCE.to_string())
                || text.contains(&Camera::SIXDOF_MAX_DISTANCE.to_string()),
            "the refusal names the caps: {text}"
        );
        assert_eq!(*session.camera(), planar, "the refused orbit moved nothing");
    }
    let error = session
        .execute(
            "camera.sixdof.orbit",
            &json!({ "reference": { "x": 0.0, "y": 0.0, "z": 1.0 }, "pitch": 2.0 }),
        )
        .expect_err("a pitch past straight up is refused");
    assert!(error.to_string().contains("pitch"), "the refusal names the pitch: {error}");
    assert_eq!(*session.camera(), planar, "the refused pitch moved nothing");

    // A valid orbit puts the camera on its orbit.
    session
        .execute(
            "camera.sixdof.orbit",
            &json!({
                "reference": { "x": 0.0, "y": 0.0, "z": 1.0 },
                "yaw": 0.3,
                "pitch": 0.2,
                "distance": 50.0,
            }),
        )
        .expect("the camera orbits");
    assert!(session.camera().is_sixdof(), "the camera has an orbit");

    // Where the two cameras agree, the planar behaviour is kept: the zoom is
    // clamped and held, the screen and the world are the way back from each
    // other, and a fit still frames the document.
    assert_eq!(session.camera().zoom(), 1.0, "the orbit did not move the planar zoom");
    assert_eq!(session.camera().offset(), Point::new(0.0, 0.0), "nor the planar offset");
    session.camera_mut().set_zoom(10_000.0);
    assert_eq!(session.camera().zoom(), Camera::MAX_ZOOM, "the planar zoom is clamped at its cap");
    let held = session.camera_mut().set_zoom(0.0001);
    assert!(held, "and a zoom under its cap is held and said to be held");
    assert_eq!(session.camera().zoom(), Camera::MIN_ZOOM, "at the bottom of its cap");
    session.camera_mut().set_zoom(2.0);
    session.camera_mut().look_at(Point::new(10.0, 20.0));
    let screen = session.camera().to_screen(Point::new(12.0, 16.0));
    let world = session.camera().to_world(screen);
    assert!(close(world.x, 12.0, 1e-9) && close(world.y, 16.0, 1e-9), "screen and world agree: {world:?}");

    let outcome = session
        .execute("sdk.camera.fit", &json!({ "width": 200.0, "height": 50.0 }))
        .expect("the planar fit still fits");
    assert_eq!(session.camera().zoom(), 1.0, "the fit sets the planar zoom: {outcome:?}");
    assert_eq!(session.camera().offset(), Point::new(50.0, 25.0), "and the planar offset");
    assert!(session.camera().is_sixdof(), "the fit keeps the camera's orbit");
    assert_eq!(
        session.camera().orbit().expect("the camera has an orbit").distance(),
        50.0,
        "and its distance"
    );
}

/// A **rotation with no reference frame** is refused, a reference frame that
/// points nowhere is refused, and a distance alone needs no reference frame:
/// the world's up stands for it.
#[test]
fn a_rotation_with_no_reference_frame_is_refused() {
    let mut session = session();
    for params in
        [json!({ "yaw": 0.5 }), json!({ "pitch": 0.1 }), json!({ "roll": 0.1 }), json!({ "yaw": 0.0 })]
    {
        let error =
            session.execute("camera.sixdof.orbit", &params).expect_err("a rotation needs a reference frame");
        let text = error.to_string();
        assert!(text.contains("needs a reference frame"), "the refusal says why: {text}");
        assert!(!session.camera().is_sixdof(), "the refused orbit left the camera planar");
    }
    let error = session
        .execute("camera.sixdof.orbit", &json!({ "reference": { "x": 0.0, "y": 0.0, "z": 0.0 }, "yaw": 0.2 }))
        .expect_err("a zero reference frame points nowhere");
    assert!(error.to_string().contains("points nowhere"), "the refusal says why: {error}");
    assert!(!session.camera().is_sixdof(), "the refused orbit left the camera planar");

    let error = session
        .execute("camera.sixdof.orbit", &json!({}))
        .expect_err("an orbit that asks for nothing is refused");
    assert!(error.to_string().contains("asks for nothing"), "the refusal says why: {error}");

    // A distance alone moves the camera, with the world's up as its frame.
    let outcome = session
        .execute("camera.sixdof.orbit", &json!({ "distance": 25.0 }))
        .expect("a distance alone needs no reference frame");
    assert_eq!(outcome.data["distance"], json!(25.0), "the answer says the distance");
    let pose = session.camera().orbit().expect("the camera has an orbit");
    assert_eq!(pose.reference(), [0.0, 0.0, 1.0], "the reference frame is the world's up when none is given");

    // A rotation with a reference frame turns the eye.
    let before = pose.eye();
    session
        .execute("camera.sixdof.orbit", &json!({ "reference": { "x": 0.0, "y": 0.0, "z": 1.0 }, "yaw": 1.0 }))
        .expect("a rotation with a reference frame is accepted");
    let after = session.camera().orbit().expect("the camera has an orbit").eye();
    assert!(before != after, "the rotation turned the eye: {before:?} -> {after:?}");
}
