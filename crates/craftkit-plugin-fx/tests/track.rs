//! The **track** of a layer: a thing that moves, and the motion that
//! undoes it.
//!
//! A measurement says where the feature was on a frame, and the tree
//! works out the motion and the correction that undoes it.

use craftkit_sdk::serde_json::{self, json};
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

/// A **composition** with a **layer** in it, and their ids.
fn comp_with_layer(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 1920, "height": 1080, "duration": 60 }))
        .expect("the composition is added");
    let comp = outcome.data["id"].as_u64().expect("the composition has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the front" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    (comp, layer)
}

/// A **measurement** of a point on a frame.
fn measure(session: &mut Session, layer: u64, frame: u64, centre: serde_json::Value) {
    session
        .execute("fx.track.analysis", &json!({ "layer": layer, "frame": frame, "centre": centre }))
        .expect("the measurement is made");
}

/// The **position** of a layer's transform, as the tree holds it.
fn position_of(session: &Session, layer: u64) -> serde_json::Value {
    let node = session.document().node(layer).expect("the layer is there");
    node.data
        .get("props")
        .and_then(|props| props.get("transform"))
        .and_then(|transform| transform.get("position"))
        .cloned()
        .unwrap_or(serde_json::Value::Null)
}

/// A track has as many **points** as the motions it follows: one for
/// the position, and two when the rotation or the scale is followed.
#[test]
fn a_track_has_as_many_points_as_the_motions_it_follows() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let outcome = session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    assert_eq!(outcome.data["points"], 1, "a track of the position has one point");
    let outcome = session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise", "rotation": true }))
        .expect("the track is added");
    assert_eq!(outcome.data["points"], 2, "a track of the rotation has two points");
}

/// A kind the tree does not fit is **refused by name**.
#[test]
fn a_kind_the_tree_does_not_fit_is_refused_by_name() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "perspective" }))
        .expect_err("the track is refused");
    let message = error.to_string();
    assert!(message.contains("perspective"), "the refusal names the kind: {message}");
    assert!(message.contains("stabilise"), "and the kinds there are: {message}");
}

/// A **transform** needs a target, and a **stabilisation** is of the
/// layer that is tracked.
#[test]
fn a_transform_needs_a_target_and_a_stabilisation_does_not_take_one() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "transform" }))
        .expect_err("the track is refused");
    assert!(error.to_string().contains("target"), "the refusal says so: {error}");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the other" }))
        .expect("the layer is added");
    let other = outcome.data["id"].as_u64().expect("the layer has an id");
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "transform", "target": other }))
        .expect("the track is added");
    let error = session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise", "target": other }))
        .expect_err("the track is refused");
    assert!(error.to_string().contains("is of the layer that is tracked"), "the refusal says so: {error}");
}

/// A **measurement** is stored, and it is read back.
#[test]
fn a_measurement_is_stored_and_read_back() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    measure(&mut session, layer, 0, json!([0, 0]));
    measure(&mut session, layer, 10, json!([10, 20]));
    let outcome = session.execute("fx.track.get", &json!({ "layer": layer })).expect("the tracks are read");
    let tracks = outcome.data["tracks"].as_array().expect("there are tracks");
    assert_eq!(tracks.len(), 1, "there is one track");
    assert_eq!(tracks[0]["kind"], "stabilise", "of the kind it was given");
    let points = tracks[0]["points"].as_array().expect("the track has points");
    assert_eq!(points.len(), 1, "and one point");
    assert_eq!(points[0]["frames"], json!([0, 10]), "the frames it was measured on");
}

/// A measurement on a frame **outside the layer** is refused.
#[test]
fn a_measurement_outside_the_layer_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    let error = session
        .execute("fx.track.analysis", &json!({ "layer": layer, "frame": 500, "centre": [ 1, 2 ] }))
        .expect_err("the measurement is refused");
    assert!(error.to_string().contains("outside the layer"), "the refusal says so: {error}");
}

/// A **centre** that is not a pair of numbers is refused.
#[test]
fn a_centre_that_is_not_a_pair_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    let error = session
        .execute("fx.track.analysis", &json!({ "layer": layer, "frame": 0, "centre": [ 1, 2, 3 ] }))
        .expect_err("the measurement is refused");
    assert!(error.to_string().contains("pair of numbers"), "the refusal says so: {error}");
}

/// A **confidence** outside the range is refused.
#[test]
fn a_confidence_outside_the_range_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    let error = session
        .execute(
            "fx.track.analysis",
            &json!({ "layer": layer, "frame": 0, "centre": [ 1, 2 ], "confidence": 150 }),
        )
        .expect_err("the measurement is refused");
    assert!(error.to_string().contains("confidence"), "the refusal says so: {error}");
}

/// An **action** that is not one of the four is refused by name.
#[test]
fn an_action_that_is_not_one_of_the_four_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise", "action": "guess" }))
        .expect_err("the track is refused");
    let message = error.to_string();
    assert!(message.contains("guess"), "the refusal names the action: {message}");
    assert!(message.contains("adapt"), "and the actions there are: {message}");
}

/// The **stabilisation** is the inverse of the motion: it puts the
/// feature back where it was.
#[test]
fn the_stabilisation_is_the_inverse_of_the_motion() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    measure(&mut session, layer, 0, json!([0, 0]));
    measure(&mut session, layer, 10, json!([10, 20]));
    session.execute("fx.track.stabilise", &json!({ "layer": layer })).expect("the track is stabilised");
    let position = position_of(&session, layer);
    let keys = position.get("keys").and_then(|keys| keys.as_array()).expect("there are keys");
    assert_eq!(keys.len(), 2, "one key for each frame");
    assert_eq!(keys[0]["value"], json!([0.0, 0.0]), "the first frame does not move");
    assert_eq!(keys[1]["value"], json!([-10.0, -20.0]), "and the second moves back");
}

/// A **transform** moves another layer with the motion, and not
/// against it.
#[test]
fn a_transform_moves_another_layer_with_the_motion() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the other" }))
        .expect("the layer is added");
    let other = outcome.data["id"].as_u64().expect("the layer has an id");
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "transform", "target": other }))
        .expect("the track is added");
    measure(&mut session, layer, 0, json!([0, 0]));
    measure(&mut session, layer, 10, json!([10, 20]));
    session.execute("fx.track.stabilise", &json!({ "layer": layer })).expect("the track is applied");
    let position = position_of(&session, other);
    let keys = position.get("keys").and_then(|keys| keys.as_array()).expect("there are keys");
    assert_eq!(keys[1]["value"], json!([10.0, 20.0]), "the other layer moved with it");
    assert!(position_of(&session, layer).is_null(), "and the tracked layer did not");
}

/// A track with **no measurement** has no correction, and one that has
/// not been measured is refused.
#[test]
fn a_track_with_no_measurement_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    let error = session
        .execute("fx.track.stabilise", &json!({ "layer": layer }))
        .expect_err("the stabilisation is refused");
    assert!(error.to_string().contains("no measurement"), "the refusal says so: {error}");
}

/// A **measurement** that is not trusted is carried on: the track's
/// action says so.
#[test]
fn a_measurement_that_is_not_trusted_is_carried_on() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise" }))
        .expect("the track is added");
    measure(&mut session, layer, 0, json!([0, 0]));
    session
        .execute(
            "fx.track.analysis",
            &json!({ "layer": layer, "frame": 10, "centre": [ 10, 20 ], "confidence": 10 }),
        )
        .expect("the measurement is made");
    session.execute("fx.track.stabilise", &json!({ "layer": layer })).expect("the track is stabilised");
    let position = position_of(&session, layer);
    let keys = position.get("keys").and_then(|keys| keys.as_array()).expect("there are keys");
    assert_eq!(keys.len(), 2, "both frames are there");
    assert_eq!(
        keys[1]["value"],
        json!([0.0, 0.0]),
        "and the frame that is not trusted takes the correction of the one before it"
    );
}

/// A track that **stops** takes no correction from the frame it stops
/// at.
#[test]
fn a_track_that_stops_takes_no_correction_from_there_on() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.track.add", &json!({ "layer": layer, "kind": "stabilise", "action": "stop" }))
        .expect("the track is added");
    measure(&mut session, layer, 0, json!([0, 0]));
    session
        .execute(
            "fx.track.analysis",
            &json!({ "layer": layer, "frame": 10, "centre": [ 10, 20 ], "confidence": 10 }),
        )
        .expect("the measurement is made");
    session.execute("fx.track.stabilise", &json!({ "layer": layer })).expect("the track is stabilised");
    let position = position_of(&session, layer);
    let keys = position.get("keys").and_then(|keys| keys.as_array()).expect("there are keys");
    assert_eq!(keys[1]["value"], json!([0.0, 0.0]), "the track stopped there");
}

/// Two points say more than one: the motion is a **similarity**, and
/// the rotation and the scale are followed.
#[test]
fn two_points_say_more_than_one() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute(
            "fx.track.add",
            &json!({ "layer": layer, "kind": "stabilise", "rotation": true, "scale": true }),
        )
        .expect("the track is added");
    for (frame, centre) in [(0, json!([0, 0])), (10, json!([10, 0]))] {
        session
            .execute(
                "fx.track.analysis",
                &json!({ "layer": layer, "point": 1, "frame": frame, "centre": centre }),
            )
            .expect("the measurement is made");
        session
            .execute(
                "fx.track.analysis",
                &json!({ "layer": layer, "point": 2, "frame": frame, "centre": [ centre[0].as_i64().unwrap() + 10, centre[1] ] }),
            )
            .expect("the measurement is made");
    }
    session.execute("fx.track.stabilise", &json!({ "layer": layer })).expect("the track is stabilised");
    let node = session.document().node(layer).expect("the layer is there");
    let props = node.data.get("props").expect("the layer has properties");
    let transform = props.get("transform").expect("the layer has a transform");
    let scale = transform.get("scale").expect("the scale is there");
    let keys = scale.get("keys").and_then(|keys| keys.as_array()).expect("there are keys");
    assert_eq!(keys[0]["value"], json!(100.0), "the first frame does not move");
    assert_eq!(keys[1]["value"], json!(100.0), "and the second is the same size");
}
