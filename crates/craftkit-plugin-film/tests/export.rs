//! **Exporting a composition to a video file.**
//!
//! The file is an MP4 of uncompressed frames, written by the tree's own
//! container library and read back as the format that was asked for; the
//! quality is one of the four presets, and anything else is refused.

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

/// A **sequence** two frames long at one frame a second: a bin, an item,
/// a video track and a clip.
fn a_sequence(session: &mut Session) -> u64 {
    let outcome = session.execute("film.bin.add", &json!({ "name": "the bin" })).expect("the bin is added");
    let bin = outcome.data["id"].as_u64().expect("the bin has an id");
    let outcome = session
        .execute("film.item.add", &json!({ "bin": bin, "name": "the sequence", "item": 1 }))
        .expect("the sequence is added");
    let sequence = outcome.data["id"].as_u64().expect("the sequence has an id");
    session
        .execute("film.sequence.rate.set", &json!({ "sequence": sequence, "rate": "1" }))
        .expect("the rate is set");
    let outcome = session
        .execute("film.track.add", &json!({ "name": "the track", "sequence": sequence, "kind": "video" }))
        .expect("the track is added");
    let track = outcome.data["id"].as_u64().expect("the track has an id");
    session
        .execute(
            "film.clip.add",
            &json!({ "track": track, "item": sequence, "start": 0, "duration": 2, "source_in": 0 }),
        )
        .expect("the clip is added");
    sequence
}

/// The **exported file** is an MP4, and it is read back as the format
/// asked for: its size, its rate and its frames.
#[test]
fn the_exported_file_is_a_video_file() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-export-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("the-movie.mp4").to_string_lossy().to_string();
    let outcome = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": sequence,
                "format": "mp4",
                "quality": "high",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect("the movie is exported");
    assert_eq!(outcome.data["format"], json!("mp4"), "the answer says the format");
    assert_eq!(outcome.data["quality"], json!("high"), "and the quality");
    assert_eq!(outcome.data["frames"], json!(2), "the composition is two frames long");
    let bytes = std::fs::read(&to).expect("the movie is on disk");
    assert_eq!(
        bytes.len(),
        outcome.data["bytes"].as_u64().unwrap_or(0) as usize,
        "the file is the bytes counted"
    );
    let movie = craftkit_video::read(&bytes).expect("the movie is read back");
    assert_eq!(movie.width, 4, "the movie is as wide as asked");
    assert_eq!(movie.height, 4, "and as tall");
    assert_eq!(movie.fps, 1, "at the rate of the sequence");
    assert_eq!(movie.frames.len(), 2, "with its two frames");
    assert_eq!(movie.frames[0].len(), 4 * 4 * 4, "each frame is four bytes a pixel");
}

/// A **quality preset that is not one of the presets** is refused by name.
#[test]
fn a_quality_that_is_not_a_preset_is_refused() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-export-quality-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("the-movie.mp4").to_string_lossy().to_string();
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": sequence,
                "format": "mp4",
                "quality": "ultra",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect_err("there is no quality called ultra");
    let message = error.to_string();
    assert!(message.contains("ultra"), "the refusal names the quality: {message}");
    assert!(message.contains("very_high"), "and says what quality is: {message}");
}

/// **WebM** is refused by name, and says why; any other format too.
#[test]
fn webm_is_refused_by_name() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-export-webm-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("the-movie.webm").to_string_lossy().to_string();
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": sequence,
                "format": "webm",
                "quality": "high",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect_err("the tree compresses no picture, and a WebM track is compressed");
    let message = error.to_string();
    assert!(message.contains("WebM"), "the refusal names the format: {message}");
    assert!(message.contains("mp4"), "and says what the tree writes: {message}");
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": sequence,
                "format": "avi",
                "quality": "high",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect_err("there is no video format called avi");
    assert!(error.to_string().contains("avi"), "the refusal names the format: {error}");
}

/// The **sound** is refused by name: the tree writes a picture track.
#[test]
fn the_sound_is_refused_by_name() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-export-sound-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("the-movie.mp4").to_string_lossy().to_string();
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": sequence,
                "format": "mp4",
                "quality": "high",
                "width": 4,
                "height": 4,
                "include_audio": true,
                "to": to,
            }),
        )
        .expect_err("the tree carries no sound into a movie");
    assert!(error.to_string().contains("sound"), "the refusal says what is wrong: {error}");
}

/// A composition **of no length** has no frame to write and is refused.
#[test]
fn a_composition_of_no_length_is_refused() {
    let mut session = session();
    let outcome = session.execute("film.bin.add", &json!({ "name": "the bin" })).expect("the bin is added");
    let bin = outcome.data["id"].as_u64().expect("the bin has an id");
    let outcome = session
        .execute("film.item.add", &json!({ "bin": bin, "name": "the empty sequence", "item": 1 }))
        .expect("the sequence is added");
    let sequence = outcome.data["id"].as_u64().expect("the sequence has an id");
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-export-empty-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("the-movie.mp4").to_string_lossy().to_string();
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": sequence,
                "format": "mp4",
                "quality": "high",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect_err("an empty composition has no frames");
    assert!(error.to_string().contains("no length"), "the refusal says what is wrong: {error}");
}

/// A **node that is not a sequence** is refused by name.
#[test]
fn a_node_that_is_not_a_sequence_is_refused() {
    let mut session = session();
    let sequence = a_sequence(&mut session);
    let track = session
        .document()
        .walk()
        .find(|node| node.kind == "film.track")
        .map(|node| node.id)
        .expect("the track is there");
    let directory = craftkit_scratch::dir(&format!("craftkit-v2-export-track-{}", std::process::id()))
        .expect("the directory is made");
    let to = directory.join("the-movie.mp4").to_string_lossy().to_string();
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": track,
                "format": "mp4",
                "quality": "high",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect_err("a track is not a sequence");
    let message = error.to_string();
    assert!(message.contains("a sequence is an item"), "the refusal says what is wrong: {message}");
    assert!(message.contains("film.track"), "and names what was given: {message}");
    let error = session
        .execute(
            "film.export.video",
            &json!({
                "sequence": 999,
                "format": "mp4",
                "quality": "high",
                "width": 4,
                "height": 4,
                "to": to,
            }),
        )
        .expect_err("there is no sequence 999");
    assert!(error.to_string().contains("no sequence"), "the refusal says what is wrong: {error}");
    let _ = sequence;
}
