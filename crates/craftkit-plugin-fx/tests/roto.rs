//! The **roto** of a layer: a region a person brushed.
//!
//! A stroke is painted, the strokes name a **region**, and the region
//! may be the **object matte** of the layer.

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

/// A **stroke** is brushed on a layer.
fn brush(session: &mut Session, layer: u64, points: serde_json::Value) {
    session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": points }))
        .expect("the stroke is brushed");
}

/// The **region** of a layer, as the reader says it.
fn region(session: &mut Session, layer: u64) -> serde_json::Value {
    let outcome = session.execute("fx.roto.segment", &json!({ "layer": layer })).expect("the region is read");
    outcome.data.clone()
}

/// A stroke is **stored**, and it is read back.
#[test]
fn a_stroke_is_stored_and_read_back() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[10, 10], [20, 20]]));
    let read = region(&mut session, layer);
    assert_eq!(read["strokes"], 1, "the layer has one stroke");
    assert_eq!(read["objects"], json!([0]), "and one object");
}

/// A stroke with **no points** is refused: a stroke is made of points.
#[test]
fn a_stroke_with_no_points_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [] }))
        .expect_err("the stroke is refused");
    assert!(error.to_string().contains("made of none"), "the refusal says so: {error}");
}

/// A point that is **not a pair of numbers** is refused.
#[test]
fn a_point_that_is_not_a_pair_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2, 3 ] ] }))
        .expect_err("the stroke is refused");
    assert!(error.to_string().contains("pair of numbers"), "the refusal says so: {error}");
}

/// A kind that is **not one the tree knows** is refused by name.
#[test]
fn a_kind_that_is_not_one_the_tree_knows_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2 ] ], "kind": "background" }))
        .expect_err("the stroke is refused");
    let message = error.to_string();
    assert!(message.contains("background"), "the refusal names the kind: {message}");
    assert!(message.contains("foreground"), "and the kinds there are: {message}");
}

/// The **foreground** stroke is found by either of its names.
#[test]
fn the_foreground_stroke_is_found_by_either_of_its_names() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2 ] ], "kind": "fg" }))
        .expect("the stroke is brushed");
    let read = region(&mut session, layer);
    assert_eq!(read["strokes"], 1, "the stroke is there");
}

/// A **radius** outside the range is **refused**, and not held at the
/// edge of it.
#[test]
fn a_radius_outside_the_range_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    for radius in [0.0, 3000.0] {
        let error = session
            .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2 ] ], "radius": radius }))
            .expect_err("the stroke is refused");
        assert!(error.to_string().contains("radius"), "the refusal says so: {error}");
    }
}

/// An **object** above the most there is is refused.
#[test]
fn an_object_above_the_most_there_is_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2 ] ], "object": 32 }))
        .expect_err("the stroke is refused");
    assert!(error.to_string().contains("object"), "the refusal says so: {error}");
}

/// A **frame** outside the layer is refused.
#[test]
fn a_frame_outside_the_layer_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error = session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2 ] ], "frame": 500 }))
        .expect_err("the stroke is refused");
    assert!(error.to_string().contains("outside the layer"), "the refusal says so: {error}");
}

/// The **region** is the shape that holds every disc the strokes sweep:
/// the convex hull of the points, grown by the radius.
#[test]
fn the_region_holds_every_disc_the_strokes_sweep() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[0, 0], [100, 0], [100, 100], [0, 100]]));
    let read = region(&mut session, layer);
    let region = read["region"].as_object().expect("there is a region");
    let vertices = region["vertices"].as_array().expect("the region has vertices");
    let numbers: Vec<f64> = vertices
        .iter()
        .flat_map(|point| point.as_array().cloned().unwrap_or_default())
        .filter_map(|number| number.as_f64())
        .collect();
    let lowest = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // The strokes were brushed with the **default radius** of ten, so
    // the region reaches ten pixels beyond the points on every side.
    assert!(lowest < -9.9 && lowest > -10.1, "the region reaches out below: {lowest}");
    assert!(highest > 109.9 && highest < 110.1, "and above: {highest}");
}

/// A layer with no foreground stroke has **no** region: that is the
/// absence of a region and not a region of nothing.
#[test]
fn a_layer_with_no_stroke_has_no_region() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let read = region(&mut session, layer);
    assert!(read["region"].is_null(), "there is no region: {}", read["region"]);
    assert!(read["base"].is_null(), "and no base frame");
    assert!(read["span"].is_null(), "and no span");
}

/// The **base frame** and the **span** are derived from the strokes.
#[test]
fn the_base_frame_and_the_span_are_derived_from_the_strokes() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 1, 2 ] ], "frame": 10 }))
        .expect("the stroke is brushed");
    session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 3, 4 ] ], "frame": 30 }))
        .expect("the stroke is brushed");
    let read = region(&mut session, layer);
    assert_eq!(read["base"], 10, "the base frame is the first one painted at");
    assert_eq!(read["last"], 30, "and the last is the last one");
    assert_eq!(read["span"], json!([0, 50]), "the span is twenty frames either side");
}

/// A **second object** is a region of its own.
#[test]
fn a_second_object_is_a_region_of_its_own() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[0, 0]]));
    session
        .execute("fx.roto.brush", &json!({ "layer": layer, "points": [ [ 500, 500 ] ], "object": 1 }))
        .expect("the stroke is brushed");
    let read = region(&mut session, layer);
    assert_eq!(read["objects"], json!([0, 1]), "there are two objects");
    let read = session
        .execute("fx.roto.segment", &json!({ "layer": layer, "object": 1 }))
        .expect("the region is read");
    assert!(!read.data["region"].is_null(), "the second object has a region");
}

/// The region may be the **object matte** of the layer.
#[test]
fn the_region_may_be_the_object_matte_of_the_layer() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[0, 0], [10, 10]]));
    let outcome = session.execute("fx.matte.object", &json!({ "layer": layer })).expect("the matte is made");
    assert_eq!(outcome.data["mode"], "Alpha", "the mode is the one it was given");
    let read = region(&mut session, layer);
    assert_eq!(read["is_matte"], true, "the region is the matte");
    assert_eq!(read["matte"]["mode"], "Alpha", "and the mode is read back");
}

/// A layer with **no region** has no object matte: a matte of nothing
/// is refused.
#[test]
fn a_layer_with_no_region_has_no_object_matte() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    let error =
        session.execute("fx.matte.object", &json!({ "layer": layer })).expect_err("the matte is refused");
    assert!(error.to_string().contains("no region"), "the refusal says so: {error}");
}

/// A **luma** mode is refused: a region has an alpha and no luma.
#[test]
fn a_luma_mode_is_refused() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[0, 0]]));
    let error = session
        .execute("fx.matte.object", &json!({ "layer": layer, "mode": "Luma" }))
        .expect_err("the matte is refused");
    let message = error.to_string();
    assert!(message.contains("Luma"), "the refusal names the mode: {message}");
    assert!(message.contains("alpha"), "and says why: {message}");
}

/// The object matte is taken **away**.
#[test]
fn the_object_matte_is_taken_away() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[0, 0]]));
    session.execute("fx.matte.object", &json!({ "layer": layer })).expect("the matte is made");
    session.execute("fx.matte.object.delete", &json!({ "layer": layer })).expect("the matte is taken away");
    let read = region(&mut session, layer);
    assert_eq!(read["is_matte"], false, "the region is not the matte any more");
    assert!(read["matte"].is_null(), "and there is no matte");
}

/// The strokes of a layer are the layer's **own**: they are in its
/// property tree, under `roto/strokes`.
#[test]
fn the_strokes_of_a_layer_are_in_its_property_tree() {
    let mut session = session();
    let (_comp, layer) = comp_with_layer(&mut session);
    brush(&mut session, layer, json!([[1, 2]]));
    let node = session.document().node(layer).expect("the layer is there");
    let strokes = node
        .data
        .get("props")
        .and_then(|props| props.get("roto"))
        .and_then(|roto| roto.get("strokes"))
        .and_then(|strokes| strokes.as_array())
        .expect("the strokes are there");
    assert_eq!(strokes.len(), 1, "there is one stroke");
    assert_eq!(strokes[0]["points"], json!([[1.0, 2.0]]), "and its points");
}
