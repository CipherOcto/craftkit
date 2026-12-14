//! The **TIFF** file is a picture the tree reads.
//!
//! The battery's job here is small and it is the whole point: a
//! picture node says where it is and which file it is, and the **paint**
//! reads that file and puts the pixels on the canvas.
//!
//! The file in the test is a **TIFF written by the tree's own writer**,
//! so the test does not carry a picture in the tree — the tree has no
//! artwork of any kind, and a test that brought its own would break
//! that rule.

use craftkit_plugin_image::{ADD_PICTURE, PICTURE_KIND};
use craftkit_sdk::Registry;
use craftkit_sdk::Session;
use craftkit_sdk::command::CommandSpec;
use craftkit_sdk::document::{NodeKindSpec, RecordingCanvas};
use craftkit_sdk::serde_json::json;

/// A session with this battery's commands in it.
fn session() -> Session {
    let mut commands: Registry<CommandSpec> = Registry::new();
    commands.register(ADD_PICTURE.clone()).expect("the command is registered");
    let mut kinds: Registry<NodeKindSpec> = Registry::new();
    kinds.register(PICTURE_KIND).expect("the kind is registered");
    Session::with_formats(
        commands,
        kinds,
        Registry::<craftkit_sdk::format::FormatSpec>::new(),
        Registry::<craftkit_sdk::format::MigrationSpec>::new(),
        Registry::<craftkit_sdk::evaluator::EvaluatorSpec>::new(),
    )
}

/// A TIFF file of that many pixels, in colour.
///
/// It is written with the tree's own writer, so the tree carries no
/// artwork and the fixture is made here and not shipped.
fn a_tiff_file(name: &str) -> String {
    let raster = craftkit_tiff::Raster::new(2, 2, 3, vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    let bytes =
        craftkit_tiff::write(&raster, &craftkit_tiff::WriteOptions::default()).expect("the file is written");
    let path =
        craftkit_scratch::file(&format!("craftkit-v2-image-{name}.tiff")).expect("the scratch is made");
    std::fs::write(&path, bytes).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// The picture is **drawn**: the paint puts the file's pixels on the
/// canvas, in the place the node says.
#[test]
fn a_tiff_is_drawn() {
    let path = a_tiff_file("drawn");
    let mut session = session();
    session
        .execute(
            "image.add",
            &json!({ "path": path, "name": "square", "rect": { "x": 0.0, "y": 0.0, "w": 10.0, "h": 10.0 } }),
        )
        .expect("the picture is added");
    let node = session.document().node(1).expect("the picture is there").clone();
    assert_eq!(
        node.data.get("format").and_then(|format| format.as_str()),
        Some("tiff"),
        "the file is a TIFF: {}",
        node.data
    );
    assert_eq!(node.data.get("width").and_then(|width| width.as_u64()), Some(2), "and it is two wide");
    let mut canvas = RecordingCanvas::default();
    (PICTURE_KIND.paint)(&node, session.document(), &mut canvas);
    assert_eq!(canvas.drawn.len(), 1, "the picture is drawn once: {:?}", canvas.drawn);
    assert!(canvas.drawn[0].starts_with("picture("), "it is drawn as a picture: {:?}", canvas.drawn);
}

/// A file that is **not** a picture is refused by name.
#[test]
fn a_file_that_is_not_a_picture_is_refused() {
    let path = craftkit_scratch::file("craftkit-v2-image-not-a-picture.tiff").expect("the scratch is made");
    std::fs::write(&path, b"not a picture at all").expect("the file is written");
    let mut session = session();
    let error = session
        .execute("image.add", &json!({ "path": path.to_string_lossy(), "name": "square" }))
        .expect_err("the picture is refused");
    assert!(error.to_string().contains("not a picture"), "the error says why: {error}");
}
