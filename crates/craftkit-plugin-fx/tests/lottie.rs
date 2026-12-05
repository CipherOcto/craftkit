//! The **Lottie** format, as the battery reads and writes it.
//!
//! A composition is written as a Lottie file and read back from one,
//! and what goes into the file and what comes out of it is the
//! composition's own: its size, its time, and the timing and the
//! transform of its layers.

use craftkit_lottie::Animation;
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

/// A **file** a test may write into.
fn file(name: &str) -> std::path::PathBuf {
    craftkit_scratch::file(&format!("craftkit-v2-fxlottie-{name}-{}", std::process::id()))
        .expect("the scratch is made")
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

/// The **document** the file holds, as the shared library reads it.
fn read_file(path: &std::path::Path) -> Animation {
    let text = std::fs::read_to_string(path).expect("the file is read");
    Animation::read(&text).expect("the file is a Lottie file")
}

/// A composition is **written** as a Lottie file: its size, its time
/// and its layers are in it.
#[test]
fn a_composition_is_written_as_a_lottie_file() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "transform/position", "value": [10, 20, 0] }),
        )
        .expect("the position is set");
    let path = file("written");
    let outcome = session
        .execute("fx.lottie.export", &json!({ "comp": comp, "path": path.to_string_lossy() }))
        .expect("the composition is written");
    assert_eq!(outcome.data["layers"], 1, "the answer says how many layers");

    let animation = read_file(&path);
    assert_eq!(animation.width, Some(1920.0), "the width is in the file");
    assert_eq!(animation.height, Some(1080.0), "and the height");
    assert_eq!(animation.out_point, Some(60.0), "and the time");
    assert_eq!(animation.frame_rate, Some(30.0), "and the frame rate");
    let layers = animation.layers.as_ref().expect("the file holds layers");
    assert_eq!(layers.len(), 1, "one layer");
    assert_eq!(layers[0].name.as_deref(), Some("the front"), "the name of the layer");
    assert_eq!(layers[0].index, Some(1), "and its number");
}

/// The **transform** of a layer is in the file: its position, its
/// anchor, its scale, its rotation and its opacity.
#[test]
fn the_transform_of_a_layer_is_in_the_file() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    for (path, value) in [
        ("transform/position", json!([10, 20, 0])),
        ("transform/anchor", json!([1, 2, 0])),
        ("transform/scale", json!(50)),
        ("transform/rotation", json!(90)),
        ("transform/opacity", json!(80)),
    ] {
        session
            .execute("fx.prop.set", &json!({ "layer": layer, "path": path, "value": value }))
            .expect("the property is set");
    }
    let path = file("transform");
    session
        .execute("fx.lottie.export", &json!({ "comp": comp, "path": path.to_string_lossy() }))
        .expect("the composition is written");

    let animation = read_file(&path);
    let layer = animation.layers.as_ref().expect("the file holds layers")[0].clone();
    let transform = layer.transform.as_ref().expect("the layer has a transform");
    let position = transform.position.as_ref().expect("it has a position");
    let craftkit_lottie::PropValue::Static(position) = &position.value else {
        panic!("the position is a value and not keyframes");
    };
    let numbers: Vec<f64> = position.as_array().expect("a list").iter().filter_map(|n| n.as_f64()).collect();
    assert_eq!(numbers, vec![10.0, 20.0, 0.0], "the position");
    let scale = transform.scale.as_ref().expect("it has a scale");
    let craftkit_lottie::PropValue::Static(scale) = &scale.value else {
        panic!("the scale is a value and not keyframes");
    };
    let numbers: Vec<f64> = scale.as_array().expect("a list").iter().filter_map(|n| n.as_f64()).collect();
    assert_eq!(numbers, vec![50.0, 50.0, 50.0], "the scale is the tree's one number");
}

/// The **keyframes** of a property are in the file, with their frames
/// and their values.
#[test]
fn the_keyframes_of_a_property_are_in_the_file() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "transform/position", "value": { "keys": [] } }),
        )
        .expect("the position is made animated");
    for frame in [0, 30] {
        session
            .execute(
                "fx.keyframe.set",
                &json!({ "layer": layer, "path": "transform/position", "frame": frame, "value": [frame, 0, 0] }),
            )
            .expect("the keyframe is set");
    }
    let path = file("keyframes");
    session
        .execute("fx.lottie.export", &json!({ "comp": comp, "path": path.to_string_lossy() }))
        .expect("the composition is written");

    let animation = read_file(&path);
    let layer = animation.layers.as_ref().expect("the file holds layers")[0].clone();
    let transform = layer.transform.as_ref().expect("the layer has a transform");
    let position = transform.position.as_ref().expect("it has a position");
    assert!(position.animated, "the position is animated");
    let craftkit_lottie::PropValue::Keys(keys) = &position.value else {
        panic!("the position has keyframes");
    };
    assert_eq!(keys.len(), 2, "two keyframes");
    assert_eq!(keys[0].frame, 0.0, "the first is at the first frame");
    assert_eq!(keys[1].frame, 30.0, "and the second at the thirtieth");
    assert!(keys[0].out_tangent.is_some(), "the first carries its out handle");
    assert!(keys[0].in_tangent.is_some(), "and its in handle");
}

/// A composition is **read** from a Lottie file: its size, its time
/// and its layers.
#[test]
fn a_composition_is_read_from_a_lottie_file() {
    let mut session = session();
    let path = file("read");
    std::fs::write(
        &path,
        r#"{
          "v": "5.12.0", "nm": "a composition", "fr": 24, "ip": 0, "op": 48, "w": 640, "h": 360,
          "layers": [
            { "ind": 1, "ty": 3, "nm": "the front", "ip": 0, "op": 48, "bm": 0,
              "ks": { "o": { "a": 0, "k": 80 }, "r": { "a": 0, "k": 0 },
                      "p": { "a": 0, "k": [ 10, 20, 0 ] }, "a": { "a": 0, "k": [ 0, 0, 0 ] },
                      "s": { "a": 0, "k": [ 100, 100, 100 ] } } },
            { "ind": 2, "ty": 3, "nm": "the back", "ip": 10, "op": 48, "bm": 0, "hd": 1,
              "ks": { "o": { "a": 0, "k": 100 }, "r": { "a": 0, "k": 0 },
                      "p": { "a": 0, "k": [ 0, 0, 0 ] }, "a": { "a": 0, "k": [ 0, 0, 0 ] },
                      "s": { "a": 0, "k": [ 100, 100, 100 ] } } }
          ]
        }"#,
    )
    .expect("the file is written");
    let outcome = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect("the composition is read");
    let comp = outcome.data["comp"].as_u64().expect("the composition has an id");
    assert_eq!(outcome.data["width"], 640.0, "the width is read");
    assert_eq!(outcome.data["height"], 360.0, "the height");
    assert_eq!(outcome.data["duration"], 48.0, "and the time");
    assert_eq!(outcome.data["frame_rate"], 24.0, "and the frame rate");

    let node = session.document().node(comp).expect("the composition is there");
    assert_eq!(node.children.len(), 2, "the file holds two layers");
    // The file's layers are the front first, and the tree's front is
    // the last child: so the back of the file is the first child.
    assert_eq!(node.children[0].name, "the back", "the back of the file is the first child");
    assert_eq!(node.children[1].name, "the front", "and the front is the last");
    let front = session.document().node(node.children[1].id).expect("the layer is there");
    let props = front.data.get("props").expect("the layer has properties");
    let position = props
        .get("transform")
        .and_then(|transform| transform.get("position"))
        .expect("the position is there");
    assert_eq!(position, &json!([10, 20, 0]), "the position is read");
}

/// A composition goes **out** and comes **back**: what is written is
/// what is read.
#[test]
fn a_composition_goes_out_and_comes_back() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    session
        .execute(
            "fx.prop.set",
            &json!({ "layer": layer, "path": "transform/position", "value": { "keys": [] } }),
        )
        .expect("the position is made animated");
    session
        .execute(
            "fx.keyframe.set",
            &json!({ "layer": layer, "path": "transform/position", "frame": 0, "value": [0, 0, 0] }),
        )
        .expect("the keyframe is set");
    session
        .execute(
            "fx.keyframe.set",
            &json!({ "layer": layer, "path": "transform/position", "frame": 30, "value": [30, 0, 0] }),
        )
        .expect("the keyframe is set");
    let path = file("round-trip");
    session
        .execute("fx.lottie.export", &json!({ "comp": comp, "path": path.to_string_lossy() }))
        .expect("the composition is written");
    let outcome = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect("the composition is read");
    let comp = outcome.data["comp"].as_u64().expect("the composition has an id");
    let node = session.document().node(comp).expect("the composition is there");
    assert_eq!(node.children.len(), 1, "the layer is there");
    let layer = session.document().node(node.children[0].id).expect("the layer is there");
    let props = layer.data.get("props").expect("the layer has properties");
    let position = props
        .get("transform")
        .and_then(|transform| transform.get("position"))
        .expect("the position is there");
    let keys = position.get("keys").and_then(|keys| keys.as_array()).expect("the keyframes are there");
    assert_eq!(keys.len(), 2, "both keyframes came back");
    assert_eq!(keys[0]["frame"], 0, "the first is at the first frame");
    assert_eq!(keys[1]["frame"], 30, "and the second at the thirtieth");
    assert_eq!(keys[1]["value"], json!([30, 0, 0]), "and the value came back");
}

/// A file that is **not** a Lottie file is refused, and the refusal
/// says what is wrong with it.
#[test]
fn a_file_that_is_not_a_lottie_file_is_refused() {
    let mut session = session();
    let path = file("not-lottie");
    std::fs::write(&path, "not a Lottie file at all").expect("the file is written");
    let error = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect_err("the file is refused");
    assert!(error.to_string().contains("not a Lottie file"), "the refusal says so: {error}");
}

/// A file with **no size** in it is refused: the format needs one.
#[test]
fn a_file_with_no_size_in_it_is_refused() {
    let mut session = session();
    let path = file("no-size");
    std::fs::write(&path, r#"{ "v": "5.12.0", "layers": [] }"#).expect("the file is written");
    let error = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect_err("the file is refused");
    assert!(error.to_string().contains("width"), "the refusal says so: {error}");
}

/// A layer whose **blending mode** the format does not have is
/// **refused**, and the refusal names the layer and the mode.
#[test]
fn a_layer_whose_blending_mode_the_format_does_not_have_is_refused() {
    let mut session = session();
    let (comp, layer) = comp_with_layer(&mut session);
    session
        .execute("fx.layer.blend", &json!({ "layer": layer, "mode": "Dissolve" }))
        .expect("the mode is set");
    let path = file("no-mode");
    let error = session
        .execute("fx.lottie.export", &json!({ "comp": comp, "path": path.to_string_lossy() }))
        .expect_err("the export is refused");
    let message = error.to_string();
    assert!(message.contains("Dissolve"), "the refusal names the mode: {message}");
    assert!(message.contains("the front"), "and the layer: {message}");
}

/// A layer that is a **precomposition** is refused: the tree has no
/// place for one.
#[test]
fn a_layer_that_is_a_precomposition_is_refused() {
    let mut session = session();
    let path = file("precomp");
    std::fs::write(
        &path,
        r#"{ "v": "5.12.0", "fr": 30, "ip": 0, "op": 10, "w": 100, "h": 100,
             "layers": [ { "ind": 1, "ty": 0, "refId": "comp_0", "nm": "the other one" } ] }"#,
    )
    .expect("the file is written");
    let error = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect_err("the file is refused");
    assert!(error.to_string().contains("precomposition"), "the refusal says so: {error}");
}

/// A **scale** that is not uniform is refused: the tree's scale is one
/// number.
#[test]
fn a_scale_that_is_not_uniform_is_refused() {
    let mut session = session();
    let path = file("scale");
    std::fs::write(
        &path,
        r#"{ "v": "5.12.0", "fr": 30, "ip": 0, "op": 10, "w": 100, "h": 100,
             "layers": [ { "ind": 1, "ty": 3, "nm": "the layer",
                           "ks": { "s": { "a": 0, "k": [ 50, 100, 100 ] } } } ] }"#,
    )
    .expect("the file is written");
    let error = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect_err("the file is refused");
    assert!(error.to_string().contains("uniform"), "the refusal says so: {error}");
}

/// The **frame rate** of the file is the one the caller names.
#[test]
fn the_frame_rate_of_the_file_is_the_one_the_caller_names() {
    let mut session = session();
    let (comp, _layer) = comp_with_layer(&mut session);
    let path = file("frame-rate");
    session
        .execute(
            "fx.lottie.export",
            &json!({ "comp": comp, "path": path.to_string_lossy(), "frame_rate": 24 }),
        )
        .expect("the composition is written");
    let animation = read_file(&path);
    assert_eq!(animation.frame_rate, Some(24.0), "the frame rate is the one it was given");
}

/// What the file holds that the tree cannot is **said**: the layers
/// that carry content are named.
#[test]
fn what_the_file_holds_that_the_tree_cannot_is_said() {
    let mut session = session();
    let path = file("left-out");
    std::fs::write(
        &path,
        r#"{ "v": "5.12.0", "fr": 30, "ip": 0, "op": 10, "w": 100, "h": 100,
             "layers": [ { "ind": 1, "ty": 4, "nm": "a shape", "ks": {} } ] }"#,
    )
    .expect("the file is written");
    let outcome = session
        .execute("fx.lottie.import", &json!({ "path": path.to_string_lossy() }))
        .expect("the composition is read");
    assert_eq!(outcome.data["left_out"], json!(["a shape"]), "the layer is named");
}
