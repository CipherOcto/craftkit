//! The **third dimension**, and the **cameras** and **lights** of a
//! composition.
//!
//! A layer may be three-dimensional: it keeps its transform and gains a
//! depth of its own. A composition may carry cameras and lights, and
//! they are named.

use craftkit_sdk::serde_json::json;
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

/// A **composition** with a **layer** in it, and the two ids.
fn a_layer(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("fx.comp.add", &json!({ "width": 100, "height": 100, "duration": 10 }))
        .expect("the composition is added");
    let comp = outcome.data["id"].as_u64().expect("the composition has an id");
    let outcome = session
        .execute("fx.layer.add", &json!({ "comp": comp, "name": "the layer" }))
        .expect("the layer is added");
    let layer = outcome.data["id"].as_u64().expect("the layer has an id");
    (comp, layer)
}

/// The value at a path on a layer.
fn at(session: &mut Session, layer: u64, path: &str) -> Option<craftkit_sdk::serde_json::Value> {
    let outcome = session
        .execute("fx.prop.get", &json!({ "layer": layer, "path": path }))
        .expect("the property is read");
    let value = outcome.data["value"].clone();
    if value.is_null() { None } else { Some(value) }
}

/// A layer keeps its **own transform** and gains its **own depth**.
#[test]
fn a_three_dimensional_layer_keeps_its_transform_and_its_depth() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.prop.set", &json!({ "layer": layer, "path": "transform/position", "value": [10, 20] }))
        .expect("the position is set");
    session
        .execute("fx.layer.depth", &json!({ "layer": layer, "depth": 5 }))
        .expect("the layer is three-dimensional");
    assert_eq!(at(&mut session, layer, "transform/position"), Some(json!([10, 20])), "the transform is kept");
    assert_eq!(at(&mut session, layer, "three_d/depth"), Some(json!(5.0)), "and the depth is its own");
}

/// The depth of a layer is a **fact of its payload**: it is saved with
/// the layer and read back with it.
#[test]
fn the_depth_is_saved_with_the_layer() {
    let mut session = session();
    let (_comp, layer) = a_layer(&mut session);
    session
        .execute("fx.layer.depth", &json!({ "layer": layer, "depth": -3 }))
        .expect("the layer is three-dimensional");
    let value = session.document().to_json();
    let saved = craftkit_sdk::Document::from_json(&value).expect("the document is read back");
    let node = saved.node(layer).expect("the layer is in the document");
    assert_eq!(node.data["props"]["three_d"]["depth"], -3.0, "the depth is in the document");
}

/// A node that is **not a layer** may not be made three-dimensional.
#[test]
fn a_node_that_is_not_a_layer_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.layer.depth", &json!({ "layer": comp, "depth": 5 }))
        .expect_err("the layer is refused");
    assert!(error.to_string().contains("not a layer"), "the error says so: {error}");
}

/// A **camera** is named, and it is read back as it was made.
#[test]
fn a_camera_is_named_and_read_back() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let outcome = session
        .execute(
            "fx.camera.create",
            &json!({ "comp": comp, "name": "Camera 1", "zoom": 50, "position": [1, 2, 3] }),
        )
        .expect("the camera is made");
    let camera = outcome.data["id"].as_u64().expect("the camera has an id");
    assert!(camera > 0, "and it is a node of the document");
    let outcome = session
        .execute("fx.camera.get", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is read");
    assert_eq!(outcome.data["name"], "Camera 1", "it is the camera of that name");
    assert_eq!(outcome.data["zoom"], 50.0, "its zoom is as it was made");
    assert_eq!(outcome.data["position"], json!([1, 2, 3]), "and it is where it was put");
}

/// A camera that is **not there** is refused, and the refusal names the
/// cameras there are.
#[test]
fn a_camera_that_is_not_there_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is made");
    let error = session
        .execute("fx.camera.get", &json!({ "comp": comp, "name": "Camera 2" }))
        .expect_err("the camera is refused");
    assert!(error.to_string().contains("there is no camera `Camera 2`"), "the error says so: {error}");
    assert!(error.to_string().contains("Camera 1"), "and it says what there is");
}

/// A name that is **already taken** in the composition is refused.
#[test]
fn a_name_that_is_taken_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is made");
    let error = session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect_err("the camera is refused");
    assert!(error.to_string().contains("already has a `Camera 1`"), "the error says so: {error}");
}

/// A camera may be **taken away**.
#[test]
fn a_camera_may_be_taken_away() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is made");
    session
        .execute("fx.camera.remove", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is taken away");
    let error = session
        .execute("fx.camera.get", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect_err("the camera is refused");
    assert!(error.to_string().contains("there is no camera `Camera 1`"), "the error says so: {error}");
}

/// A camera is **not a layer**: the stack of the composition holds the
/// layers and not the cameras.
#[test]
fn a_camera_is_not_a_layer() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is made");
    let outcome = session.execute("fx.layer.list", &json!({ "comp": comp })).expect("the stack is read");
    let layers = outcome.data["layers"].as_array().expect("the layers are a list");
    assert_eq!(layers.len(), 1, "the stack holds the one layer and not the camera");
}

/// A **light** is named, and it is read back as it was made.
#[test]
fn a_light_is_named_and_read_back() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let outcome = session
        .execute(
            "fx.light.create",
            &json!({ "comp": comp, "name": "Light 1", "kind": "Spot", "intensity": 40 }),
        )
        .expect("the light is made");
    let light = outcome.data["id"].as_u64().expect("the light has an id");
    assert!(light > 0, "and it is a node of the document");
    let outcome = session
        .execute("fx.light.get", &json!({ "comp": comp, "name": "Light 1" }))
        .expect("the light is read");
    assert_eq!(outcome.data["name"], "Light 1", "it is the light of that name");
    assert_eq!(outcome.data["kind"], "Spot", "of the kind it was made");
    assert_eq!(outcome.data["intensity"], 40.0, "and as bright as it was made");
}

/// A kind of light that is **not one of them** is refused by name.
#[test]
fn a_kind_of_light_that_is_not_there_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.light.create", &json!({ "comp": comp, "name": "Light 1", "kind": "Candle" }))
        .expect_err("the light is refused");
    assert!(error.to_string().contains("there is no kind of light `Candle`"), "the error says so: {error}");
    assert!(error.to_string().contains("Spot"), "and it says what there is");
}

/// A light that is **not there** is refused.
#[test]
fn a_light_that_is_not_there_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.light.get", &json!({ "comp": comp, "name": "Light 1" }))
        .expect_err("the light is refused");
    assert!(error.to_string().contains("there is no light `Light 1`"), "the error says so: {error}");
}

/// A light may be **taken away**.
#[test]
fn a_light_may_be_taken_away() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    session
        .execute("fx.light.create", &json!({ "comp": comp, "name": "Light 1", "kind": "Point" }))
        .expect("the light is made");
    session
        .execute("fx.light.remove", &json!({ "comp": comp, "name": "Light 1" }))
        .expect("the light is taken away");
    let error = session
        .execute("fx.light.get", &json!({ "comp": comp, "name": "Light 1" }))
        .expect_err("the light is refused");
    assert!(error.to_string().contains("there is no light `Light 1`"), "the error says so: {error}");
}

/// The **intensity** of a light is a percentage, and one outside the
/// range is refused.
#[test]
fn an_intensity_outside_the_range_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute(
            "fx.light.create",
            &json!({ "comp": comp, "name": "Light 1", "kind": "Point", "intensity": 150 }),
        )
        .expect_err("the light is refused");
    assert!(error.to_string().contains("a percentage"), "the error says so: {error}");
}

/// A camera is a **node of its own kind**, and not a layer.
#[test]
fn a_camera_is_a_node_of_its_own_kind() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let outcome = session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1" }))
        .expect("the camera is made");
    let camera = outcome.data["id"].as_u64().expect("the camera has an id");
    let node = session.document().node(camera).expect("the camera is in the document");
    assert_eq!(node.kind, "fx.camera", "the camera is a camera");
}

/// A light is a **node of its own kind**, and not a layer.
#[test]
fn a_light_is_a_node_of_its_own_kind() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let outcome = session
        .execute("fx.light.create", &json!({ "comp": comp, "name": "Light 1", "kind": "Point" }))
        .expect("the light is made");
    let light = outcome.data["id"].as_u64().expect("the light has an id");
    let node = session.document().node(light).expect("the light is in the document");
    assert_eq!(node.kind, "fx.light", "the light is a light");
}

/// A **position** is a point of three numbers, and anything else is
/// refused.
#[test]
fn a_position_that_is_not_a_point_is_refused() {
    let mut session = session();
    let (comp, _layer) = a_layer(&mut session);
    let error = session
        .execute("fx.camera.create", &json!({ "comp": comp, "name": "Camera 1", "position": [1, 2] }))
        .expect_err("the camera is refused");
    assert!(error.to_string().contains("a point of three numbers"), "the error says so: {error}");
}
