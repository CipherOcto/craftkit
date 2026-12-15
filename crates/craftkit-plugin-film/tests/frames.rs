//! **Extracting a frame** out of a video: the frame is a picture.
//!
//! The video is a movie the tree's own container wrote — an MP4 of
//! uncompressed frames — and the frame is taken by its number and written
//! as a PNG. A frame that is not there is refused by name, and so is a
//! file that is not a movie the tree reads.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_film::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the film battery.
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

/// A movie of two 2-by-2 frames, written with the tree's own container:
/// the first frame is red everywhere and the second is blue everywhere.
fn a_movie(name: &str) -> String {
    let red = [255u8, 0, 0, 255].repeat(4);
    let blue = [0u8, 0, 255, 255].repeat(4);
    let movie = craftkit_video::Movie { width: 2, height: 2, fps: 25, frames: vec![red, blue] };
    let bytes = craftkit_video::write(&movie).expect("the movie is written");
    let path =
        craftkit_scratch::file(&format!("craftkit-v2-frames-{name}.mp4")).expect("the scratch is made");
    std::fs::write(&path, &bytes).expect("the movie is written to the file");
    path.to_string_lossy().to_string()
}

/// The **frame at the time asked for** is taken out, and it is the frame
/// that was asked for.
#[test]
fn a_frame_is_taken_out_of_a_video() {
    let path = a_movie("first");
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-frames-out-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("frame.png").to_string_lossy().to_string();
    let mut session = session();
    let outcome = session
        .execute("film.frame.extract", &json!({ "path": path, "frame": 0, "to": to }))
        .expect("the frame is extracted");
    assert_eq!(outcome.data["frame"], json!(0), "the answer says which frame");
    assert_eq!(outcome.data["frames"], json!(2), "and how many the movie has");
    assert_eq!(outcome.data["width"], json!(2), "and how wide a frame is");
    assert_eq!(outcome.data["height"], json!(2), "and how tall");
    assert_eq!(outcome.data["fps"], json!(25), "and the movie's rate");
    let bytes = std::fs::read(&to).expect("the picture is on disk");
    assert_eq!(
        bytes.len(),
        outcome.data["bytes"].as_u64().unwrap_or(0) as usize,
        "the file is the bytes counted"
    );
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10], "and it is a PNG");
    let limits = craftkit_png::Limits::default();
    let picture = craftkit_png::read(&bytes, &limits).expect("the picture is read back");
    assert_eq!(picture.width, 2, "the picture is as wide as a frame");
    assert_eq!(picture.height, 2, "and as tall");
    assert_eq!(picture.channels, 4, "and it has an alpha channel");
    assert_eq!(&picture.samples[..4], &[255, 0, 0, 255], "and its first pixel is the first frame's red");
    let second = directory.join("second.png").to_string_lossy().to_string();
    session
        .execute("film.frame.extract", &json!({ "path": path, "frame": 1, "to": second }))
        .expect("the second frame is extracted");
    let bytes = std::fs::read(&second).expect("the second picture is on disk");
    let picture = craftkit_png::read(&bytes, &limits).expect("the second picture is read back");
    assert_eq!(&picture.samples[..4], &[0, 0, 255, 255], "and the second frame's first pixel is blue");
}

/// A frame **that is not there** is refused by name, and so is a frame
/// that is not a whole number from zero.
#[test]
fn a_frame_that_is_not_there_is_refused() {
    let path = a_movie("missing");
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-frames-missing-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("frame.png").to_string_lossy().to_string();
    let mut session = session();
    let error = session
        .execute("film.frame.extract", &json!({ "path": path, "frame": 2, "to": to }))
        .expect_err("a movie of two frames has no frame 2");
    assert!(error.to_string().contains("no frame 2"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("film.frame.extract", &json!({ "path": path, "frame": -1, "to": to }))
        .expect_err("a frame before zero is not a frame");
    assert!(error.to_string().contains("from zero"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("film.frame.extract", &json!({ "path": path, "frame": 0.5, "to": to }))
        .expect_err("half a frame is not a frame");
    assert!(error.to_string().contains("whole number"), "the refusal says what is wrong: {error}");
}

/// A file that is **not a movie the tree reads** is refused by name.
#[test]
fn a_file_that_is_not_a_movie_is_refused() {
    let path = craftkit_scratch::file(&format!("craftkit-v2-frames-notamp4-{}.mp4", std::process::id()))
        .expect("the scratch is made");
    std::fs::write(&path, b"this is not an mp4 file at all").expect("the file is written");
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-frames-notamp4-out-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("frame.png").to_string_lossy().to_string();
    let mut session = session();
    let error = session
        .execute("film.frame.extract", &json!({ "path": path.to_string_lossy(), "frame": 0, "to": to }))
        .expect_err("the file is not a movie the tree reads");
    assert!(error.to_string().contains("not a movie"), "the refusal says what is wrong: {error}");
    let error = session
        .execute("film.frame.extract", &json!({ "path": "/no/such/file.mp4", "frame": 0, "to": to }))
        .expect_err("there is no such file");
    assert!(error.to_string().contains("cannot be read"), "the refusal says what is wrong: {error}");
}
