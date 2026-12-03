//! The **time of a layer**: its in point and its out point.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_fx::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the fx battery.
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

/// A **composition** of a hundred frames, and its id.
fn a_comp(session: &mut Session) -> u64 {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 1920, "height": 1080, "duration": 100 }))
        .expect("the comp is added");
    outcome.data["id"].as_u64().expect("the comp has an id")
}

/// A **layer** of a composition, and its id.
fn a_layer(session: &mut Session, comp: u64) -> u64 {
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    outcome.data["id"].as_u64().expect("the layer has an id")
}

/// The **points** of a layer, as the command reads them.
fn points_of(session: &mut Session, comp: u64, layer: u64) -> (Json, Json) {
    let outcome = session
        .execute("fx.layer.inout.get", &json!({ "comp": comp, "layer": layer }))
        .expect("the points are read");
    (outcome.data["in_point"].clone(), outcome.data["out_point"].clone())
}

/// A layer's in point and out point **round-trip** through the
/// commands.
#[test]
fn the_points_round_trip_through_the_commands() {
    let mut session = session();
    let comp = a_comp(&mut session);
    let layer = a_layer(&mut session, comp);

    session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "in_point": 10, "out_point": 40 }))
        .expect("the points are set");

    let (in_point, out_point) = points_of(&mut session, comp, layer);
    assert_eq!(in_point, Json::from(10), "the in point is where it was put");
    assert_eq!(out_point, Json::from(40), "and the out point");
}

/// A layer with **no points** of its own is shown for the whole of its
/// composition.
#[test]
fn a_layer_with_no_points_is_shown_for_the_whole_composition() {
    let mut session = session();
    let comp = a_comp(&mut session);
    let layer = a_layer(&mut session, comp);

    let (in_point, out_point) = points_of(&mut session, comp, layer);
    assert_eq!(in_point, Json::from(0), "the in point is the start");
    assert_eq!(out_point, Json::from(100), "and the out point is the end");
}

/// An **out point before the in point** is refused.
#[test]
fn an_out_point_before_the_in_point_is_refused() {
    let mut session = session();
    let comp = a_comp(&mut session);
    let layer = a_layer(&mut session, comp);

    let error = session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "in_point": 40, "out_point": 10 }))
        .expect_err("the out point is before the in point");
    assert!(error.to_string().contains("in point"), "the refusal says why, and it says {error}");

    let (in_point, out_point) = points_of(&mut session, comp, layer);
    assert_eq!(in_point, Json::from(0), "and nothing was set");
    assert_eq!(out_point, Json::from(100), "and nothing was set");
}

/// A point **outside the composition's time** is refused.
#[test]
fn a_point_outside_the_composition_is_refused() {
    let mut session = session();
    let comp = a_comp(&mut session);
    let layer = a_layer(&mut session, comp);

    let error = session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "out_point": 500 }))
        .expect_err("the point is after the end of the composition");
    assert!(
        error.to_string().contains("inside the composition"),
        "the refusal says why, and it says {error}"
    );

    let error = session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "in_point": -5 }))
        .expect_err("the point is before the start of the composition");
    assert!(error.to_string().contains("frames"), "the refusal says why, and it says {error}");
}

/// A point that is **not a whole number of frames** is refused, and a
/// command that names no point at all is refused.
#[test]
fn a_point_that_is_not_a_whole_number_is_refused() {
    let mut session = session();
    let comp = a_comp(&mut session);
    let layer = a_layer(&mut session, comp);

    let error = session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "in_point": 1.5 }))
        .expect_err("the point is not a whole number");
    assert!(error.to_string().contains("whole number"), "the refusal says why, and it says {error}");

    let error = session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer }))
        .expect_err("no point is named");
    assert!(error.to_string().contains("point"), "the refusal says why, and it says {error}");
}

/// A point that is **not named** keeps the one the layer had.
#[test]
fn a_point_that_is_not_named_keeps_what_it_had() {
    let mut session = session();
    let comp = a_comp(&mut session);
    let layer = a_layer(&mut session, comp);

    session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "in_point": 10, "out_point": 40 }))
        .expect("the points are set");
    session
        .execute("fx.layer.inout", &json!({ "comp": comp, "layer": layer, "out_point": 60 }))
        .expect("the out point is set again");

    let (in_point, out_point) = points_of(&mut session, comp, layer);
    assert_eq!(in_point, Json::from(10), "the in point kept");
    assert_eq!(out_point, Json::from(60), "and the out point is the new one");
}
