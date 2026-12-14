//! The **slices**: the document cut apart, and each slice on its own.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

use craftkit_plugin_vector::MAX_SLICES;

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_vector::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the vector battery.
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

/// A **rectangle** at a place, and its id.
fn a_rectangle(session: &mut Session, x: f64, y: f64, width: f64, height: f64) -> u64 {
    let read = session
        .execute("vector.rectangle", &json!({ "x": x, "y": y, "width": width, "height": height }))
        .expect("the rectangle is added");
    read.data["id"].as_u64().expect("the rectangle has an id")
}

/// A **folder** in the scratch, for the slices to be written into.
fn a_folder(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-slices-{name}")).expect("the scratch is made");
    path.to_string_lossy().to_string()
}

/// The drawing is **cut** into slices, and each slice is written out on
/// its own.
#[test]
fn the_drawing_is_cut_into_slices() {
    let mut session = session();
    a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    a_rectangle(&mut session, 0.0, 20.0, 10.0, 10.0);
    let folder = a_folder("cut");
    let read = session
        .execute("vector.export.slices", &json!({ "to": folder, "height": 15.0 }))
        .expect("the drawing is cut");
    let slices = read.data["slices"].as_array().expect("the cut made slices");
    assert_eq!(slices.len(), 2, "the drawing is cut in two: {read:?}");
    // Each slice is a **file** of its own.
    for slice in slices {
        let file = slice["file"].as_str().expect("the slice has a file");
        assert!(std::path::Path::new(file).is_file(), "the slice is written: {file}");
    }
}

/// A path that reaches a band is **cut** to it, and a path that does not
/// reach it is not in that file.
#[test]
fn a_path_is_cut_to_its_band() {
    let mut session = session();
    a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    a_rectangle(&mut session, 0.0, 20.0, 10.0, 10.0);
    let folder = a_folder("cut-to-band");
    session
        .execute("vector.export.slices", &json!({ "to": folder, "height": 15.0 }))
        .expect("the drawing is cut");
    // The **first** slice is the bottom band, and it holds the lower
    // rectangle and not the upper one.
    let first = std::fs::read_to_string(std::path::Path::new(&folder).join("slice-1.svg"))
        .expect("the first slice is written");
    let second = std::fs::read_to_string(std::path::Path::new(&folder).join("slice-2.svg"))
        .expect("the second slice is written");
    assert_ne!(first, second, "the two slices are not the same file");
    assert_eq!(first.matches("<path").count(), 1, "and each holds one path: {first}");
}

/// A drawing with **no path** is refused: there is nothing to cut.
#[test]
fn a_drawing_with_no_path_is_refused() {
    let mut session = session();
    let folder = a_folder("empty");
    let refused = session.execute("vector.export.slices", &json!({ "to": folder, "height": 10.0 }));
    let message = match refused {
        Ok(_) => panic!("a drawing with no path is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("no path"), "the refusal says why: {message}");
}

/// A height of **nothing** is refused.
#[test]
fn a_height_of_nothing_is_refused() {
    let mut session = session();
    a_rectangle(&mut session, 0.0, 0.0, 10.0, 10.0);
    let folder = a_folder("no-height");
    let refused = session.execute("vector.export.slices", &json!({ "to": folder, "height": 0.0 }));
    let message = match refused {
        Ok(_) => panic!("a height of nothing is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("taller than nothing"), "the refusal says why: {message}");
}

/// A cut of more slices than the battery's **bound** is refused.
#[test]
fn a_cut_over_the_bound_is_refused() {
    let mut session = session();
    a_rectangle(&mut session, 0.0, 0.0, 10.0, 1000.0);
    let folder = a_folder("over-the-bound");
    let refused = session.execute("vector.export.slices", &json!({ "to": folder, "height": 1.0 }));
    let message = match refused {
        Ok(_) => panic!("a cut over the bound is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains(&MAX_SLICES.to_string()), "the refusal names the bound: {message}");
}
