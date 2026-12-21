//! The **unit** in the document: an identity, an audio shape and its
//! parameters.
//!
//! An AU unit is a program, and the document cannot hold a program. So the
//! document holds what the unit *said*: its portable class info — who it
//! is, its two stream formats and its parameters — and the host opens the
//! library, gives the unit that class info and asks what it does.
//!
//! The door only exists where a shared library can be opened. Every test
//! that needs a **real** library is therefore unix-only, and the last test
//! in this file is the one that runs everywhere else: it says what the
//! tree does on a target with no shared libraries.

use craftkit_au_abi::{ClassInfo, MANUFACTURER_CRAFTKIT, SUBTYPE_DYNAMIC_GAIN, TYPE_EFFECT};
use craftkit_sdk::serde_json::json;

/// The name of the shared library cargo writes for a fixture.
///
/// Cargo names a shared library differently on each platform, and the tree's
/// tests open a **real** one, so the name has to be right on all three.
fn fixture_name(crate_name: &str) -> String {
    let stem = crate_name.replace('-', "_");
    if cfg!(target_os = "windows") {
        format!("{stem}.dll")
    } else if cfg!(target_os = "macos") {
        format!("lib{stem}.dylib")
    } else {
        format!("lib{stem}.so")
    }
}

/// The shared library the tests open.
///
/// It is a **dev dependency** of the studio, so cargo builds it before
/// the tests run, and it is a `cdylib`, so what is built is a shared
/// library and not a Rust library.
fn library_path() -> String {
    let binary = std::env::current_exe().expect("the test binary knows where it is");
    let directory =
        binary.parent().and_then(|parent| parent.parent()).expect("the target directory is there");
    directory.join(fixture_name("craftkit-au-fixture")).to_string_lossy().to_string()
}

/// The name the reference unit gives itself.
#[cfg(unix)]
const UNIT_NAME: &str = "Craftkit Reference AU";

/// The session of the studio, with the AU battery linked in.
#[cfg(all(feature = "au", unix))]
fn session() -> craftkit_sdk::Session {
    craftkit_studio::ecosystem().expect("the ecosystem is built").session()
}

/// The state the node holds, decoded from its base64 portable bytes.
#[cfg(all(feature = "au", unix))]
fn state_of(session: &craftkit_sdk::Session, node: u64) -> ClassInfo {
    let node = session.document().node(node).expect("the node is there");
    let state = node.data.get("state").and_then(|state| state.as_str()).expect("there is a state");
    let bytes = craftkit_sdk::bytes::decode(state).expect("the state is base64");
    ClassInfo::decode(&bytes).expect("the state is a portable class info")
}

/// A unit is **attached** to the document.
///
/// The node says which library it came from, its name, and its class info
/// as portable bytes: who it is, its two stream formats and its
/// parameters.
#[cfg(all(feature = "au", unix))]
#[test]
fn a_unit_is_attached_to_the_document() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");

    let node = session.document().nodes.first().expect("there is a node");
    assert_eq!(node.kind, "au.plugin", "the node is a unit");
    assert_eq!(node.name, UNIT_NAME, "and it is the unit's name");
    assert_eq!(
        node.data.get("max_frames").and_then(|frames| frames.as_u64()),
        Some(1024),
        "and the slice it takes"
    );
    let info = state_of(&session, node.id);
    assert_eq!(info.name, UNIT_NAME, "the class info says the name");
    assert_eq!(info.unit_type, TYPE_EFFECT, "an effect");
    assert_eq!(info.unit_subtype, SUBTYPE_DYNAMIC_GAIN, "a dynamic gain");
    assert_eq!(info.manufacturer, MANUFACTURER_CRAFTKIT, "this tree's");
    assert_eq!(info.version, 1, "the first version");
    assert_eq!(info.input.channels_per_frame, 1, "one channel in");
    assert_eq!(info.output.channels_per_frame, 1, "and one out");
    assert_eq!(info.parameters.len(), 1, "one parameter");
    assert_eq!(info.parameters[0].name, "gain", "the gain");
    assert_eq!(info.parameters[0].value, 1.0, "which starts at one");
    assert_eq!((info.parameters[0].min, info.parameters[0].max), (0.0, 2.0), "in zero to two");
}

/// The **state** is the unit's portable class info, and the unit reads
/// back the same class info the document holds.
#[cfg(all(feature = "au", unix))]
#[test]
fn the_state_is_the_units_portable_class_info() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node");
    let held = state_of(&session, node.id).encode().expect("the state encodes");

    let outcome = session.execute("au.state", &json!({ "node": node.id })).expect("the state is read");
    assert_eq!(
        outcome.data.get("state_bytes").and_then(|bytes| bytes.as_u64()),
        Some(held.len() as u64),
        "the unit reads the same bytes the document holds"
    );
    assert_eq!(outcome.data.get("name").and_then(|name| name.as_str()), Some(UNIT_NAME), "and the same name");
    assert_eq!(
        outcome.data.get("channels_in").and_then(|channels| channels.as_u64()),
        Some(1),
        "one channel in"
    );
    assert_eq!(
        outcome.data.get("max_frames").and_then(|frames| frames.as_u64()),
        Some(1024),
        "and the same slice"
    );
    let params = outcome.data.get("params").and_then(|params| params.as_array()).expect("params");
    let gain = params.iter().find(|param| param.get("name").and_then(|name| name.as_str()) == Some("gain"));
    let gain = gain.expect("there is a gain");
    assert!((gain.get("value").and_then(|value| value.as_f64()).unwrap_or(0.0) - 1.0).abs() < 0.001);
}

/// A **parameter** moves, the class info follows, and the audio follows the
/// parameter.
#[cfg(all(feature = "au", unix))]
#[test]
fn a_parameter_moves_and_the_audio_follows() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node").id;

    let outcome = session
        .execute("au.parameter.set", &json!({ "node": node, "parameter": "gain", "value": 0.5 }))
        .expect("the parameter is set");
    assert!(
        (outcome.data.get("value").and_then(|value| value.as_f64()).unwrap_or(0.0) - 0.5).abs() < 0.001,
        "the unit holds the new value"
    );
    let info = state_of(&session, node);
    assert!((info.parameters[0].value - 0.5).abs() < 0.001, "and the document holds it too");

    let outcome = session
        .execute("au.process", &json!({ "node": node, "input": [1.0, -0.5, 0.25, 2.0] }))
        .expect("the block is processed");
    let output = outcome.data.get("output").and_then(|output| output.as_array()).expect("output");
    let expected = [0.5, -0.25, 0.125, 1.0];
    assert_eq!(output.len(), expected.len(), "four samples come out");
    for (got, want) in output.iter().zip(expected) {
        let got = got.as_f64().unwrap_or(0.0);
        assert!((got - want).abs() < 0.0001, "the sample is {got} and should be {want}");
    }
}

/// The **audio** goes through the unit, and with its default gain what goes
/// in is what comes out.
#[cfg(all(feature = "au", unix))]
#[test]
fn the_audio_goes_through_the_unit() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node");

    let outcome = session
        .execute("au.process", &json!({ "node": node.id, "input": [0.25, 0.5, -0.25, 1.0] }))
        .expect("the block is processed");
    let output = outcome.data.get("output").and_then(|output| output.as_array()).expect("output");
    assert_eq!(output.len(), 4, "four samples come out");
    let first = output[0].as_f64().unwrap_or(0.0);
    assert!((first - 0.25).abs() < 0.0001, "the first sample is what went in");
    let last = output[3].as_f64().unwrap_or(0.0);
    assert!((last - 1.0).abs() < 0.0001, "and the last");
}

/// A value outside the unit's range is **refused**, and the document does
/// not change.
#[cfg(all(feature = "au", unix))]
#[test]
fn a_parameter_outside_its_range_is_refused() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node").id;
    let before = session
        .document()
        .node(node)
        .and_then(|node| node.data.get("state"))
        .and_then(|state| state.as_str())
        .map(str::to_string);

    let error = session
        .execute("au.parameter.set", &json!({ "node": node, "parameter": "gain", "value": 3.0 }))
        .expect_err("3.0 is past the maximum 2.0");
    assert!(error.to_string().contains("range"), "{error}");
    let after = session
        .document()
        .node(node)
        .expect("the node is there")
        .data
        .get("state")
        .and_then(|state| state.as_str())
        .map(str::to_string);
    assert_eq!(before, after, "the class info did not change");
}

/// A parameter the unit does not have is **refused by name**.
#[cfg(all(feature = "au", unix))]
#[test]
fn a_parameter_that_is_not_there_is_refused() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node");
    let error = session
        .execute("au.parameter.set", &json!({ "node": node.id, "parameter": "mix", "value": 1.0 }))
        .expect_err("there is no mix parameter");
    assert!(error.to_string().contains("no parameter called `mix`"), "{error}");
}

/// A block that is not a list of finite numbers, or is empty, is **refused**.
#[cfg(all(feature = "au", unix))]
#[test]
fn a_block_that_is_not_a_list_of_numbers_is_refused() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node").id;
    for input in [json!("loud"), json!([]), json!([1.0, "x"])] {
        assert!(
            session.execute("au.process", &json!({ "node": node, "input": input })).is_err(),
            "the block `{input}` was accepted"
        );
    }
}

/// A unit is **detached**, and the node goes with it.
#[cfg(all(feature = "au", unix))]
#[test]
fn a_unit_is_detached() {
    let mut session = session();
    session.execute("au.attach", &json!({ "path": library_path() })).expect("the unit is attached");
    let node = session.document().nodes.first().expect("there is a node");
    session.execute("au.detach", &json!({ "node": node.id })).expect("the unit is detached");
    assert!(session.document().nodes.is_empty(), "and the node is gone");
}

/// A library that is not a unit is **refused**, and the refusal says what
/// went wrong.
#[cfg(feature = "au")]
#[test]
fn a_library_that_is_not_a_unit_is_refused() {
    let mut session = craftkit_studio::ecosystem().expect("the ecosystem is built").session();
    let error = session
        .execute("au.attach", &json!({ "path": "/nonexistent/libcraftkit_nothing.so" }))
        .expect_err("the library is refused");
    assert!(error.to_string().contains("au.attach"), "{error}");
    assert!(session.document().nodes.is_empty(), "the node was added anyway");
}

/// Where there is no shared library, the door **refuses**, and says why.
///
/// This test runs on every target that is not unix, so the door is not
/// untested there: it is tested for what it does, which is refuse.
#[cfg(all(feature = "au", not(unix)))]
#[test]
fn a_shared_library_cannot_be_opened_on_this_target() {
    let mut session = craftkit_studio::ecosystem().expect("the ecosystem is built").session();
    let error = session
        .execute("au.attach", &json!({ "path": library_path() }))
        .expect_err("there is no door on this target");
    assert!(error.to_string().contains("a shared library cannot be opened on this target"), "{error}");
    assert!(session.document().nodes.is_empty(), "the node was added anyway");
}
