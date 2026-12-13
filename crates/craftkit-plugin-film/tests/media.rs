//! The **media** of an item: footage, an image sequence, or audio.
//!
//! The facts of a media file are given — the tree reads no video — and
//! an image sequence is worked out from the files beside one another.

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

/// A **directory** a test writes its files in.
fn folder(name: &str) -> std::path::PathBuf {
    craftkit_scratch::dir(&format!("craftkit-v2-filmmedia-{name}-{}", std::process::id()))
        .expect("the scratch is made")
}

/// A **bin** with an **item** in it, and their ids.
fn item(session: &mut Session) -> (u64, u64) {
    let outcome = session.execute("film.bin.add", &json!({ "name": "the bin" })).expect("the bin is added");
    let bin = outcome.data["id"].as_u64().expect("the bin has an id");
    let outcome = session
        .execute("film.item.add", &json!({ "bin": bin, "name": "the item", "item": 1 }))
        .expect("the item is added");
    let item = outcome.data["id"].as_u64().expect("the item has an id");
    (bin, item)
}

/// The **media** of an item, as the reader says it.
fn media(session: &mut Session, item: u64) -> craftkit_sdk::serde_json::Value {
    let outcome = session.execute("film.media.get", &json!({ "item": item })).expect("the media is read");
    outcome.data.clone()
}

/// An item may be **footage**, and it holds the facts of the file.
#[test]
fn an_item_may_be_footage() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    session
        .execute(
            "film.media.footage",
            &json!({
                "item": item,
                "path": "/x/movie.mov",
                "width": 1920,
                "height": 1080,
                "frame_rate": "25",
                "duration": 250,
                "has_audio": true,
            }),
        )
        .expect("the item is footage");
    let read = media(&mut session, item);
    assert_eq!(read["kind"], "footage", "the item is footage");
    let facts = read["media"].as_object().expect("the media is there");
    assert_eq!(facts["width"], 1920.0, "the width is held");
    assert_eq!(facts["height"], 1080.0, "the height is held");
    assert_eq!(facts["duration"], 250, "the duration is held");
    assert_eq!(facts["has_audio"], true, "and whether it has a sound");
    assert_eq!(facts["frame_rate"]["num"], 25, "the rate is the tree's own");
}

/// A **size** outside the bound is refused.
#[test]
fn a_size_outside_the_bound_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    for (width, height) in [(0.0, 100.0), (100.0, 40_000.0)] {
        let error = session
            .execute("film.media.footage", &json!({ "item": item, "width": width, "height": height }))
            .expect_err("the media is refused");
        assert!(error.to_string().contains("pixels"), "the refusal says so: {error}");
    }
}

/// A **rate** that is not one the tree has is refused.
#[test]
fn a_rate_that_is_not_one_the_tree_has_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    let error = session
        .execute(
            "film.media.footage",
            &json!({ "item": item, "width": 100, "height": 100, "frame_rate": "0" }),
        )
        .expect_err("the media is refused");
    assert!(error.to_string().contains("positive"), "the refusal says so: {error}");
}

/// An item may be an **image sequence**, and the run is worked out from
/// the files beside one another.
#[test]
fn an_item_may_be_an_image_sequence() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    let folder = folder("run");
    for name in ["plate_0001.png", "plate_0002.png", "plate_0003.png"] {
        std::fs::write(folder.join(name), b"not a picture").expect("the frame is written");
    }
    std::fs::write(folder.join("other_0001.png"), b"not a picture").expect("the frame is written");
    session
        .execute(
            "film.media.sequence",
            &json!({ "item": item, "path": folder.join("plate_0001.png").to_string_lossy() }),
        )
        .expect("the item is a sequence");
    let read = media(&mut session, item);
    assert_eq!(read["kind"], "sequence", "the item is a sequence");
    let facts = read["media"].as_object().expect("the media is there");
    assert_eq!(facts["frames"], 3, "the sequence is three frames long");
    assert_eq!(facts["files"].as_array().expect("there are files").len(), 3, "and three files");
    assert_eq!(facts["gaps"], json!([]), "and no gaps");
}

/// The frame count of a sequence is the **span** of its numbering, and
/// the frames that are not there are **gaps**.
#[test]
fn the_frame_count_is_the_span_of_the_numbering_and_the_gaps_are_said() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    let folder = folder("gaps");
    for name in ["plate_0001.png", "plate_0002.png", "plate_0005.png"] {
        std::fs::write(folder.join(name), b"not a picture").expect("the frame is written");
    }
    session
        .execute(
            "film.media.sequence",
            &json!({ "item": item, "path": folder.join("plate_0001.png").to_string_lossy() }),
        )
        .expect("the item is a sequence");
    let read = media(&mut session, item);
    let facts = read["media"].as_object().expect("the media is there");
    assert_eq!(facts["frames"], 5, "the sequence is five frames long");
    assert_eq!(facts["gaps"], json!([3, 4]), "and the gaps are said");
    assert_eq!(facts["missing"], "3–4", "and said as the upstream says them");
}

/// A path that names **no file** is refused.
#[test]
fn a_path_that_names_no_file_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    let folder = folder("nothing");
    let error = session
        .execute(
            "film.media.sequence",
            &json!({ "item": item, "path": folder.join("plate_0001.png").to_string_lossy() }),
        )
        .expect_err("the sequence is refused");
    assert!(error.to_string().contains("no file at"), "the refusal says so: {error}");
}

/// A file with **no run** beside it is a file and not a sequence.
#[test]
fn a_file_with_no_run_beside_it_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    let folder = folder("alone");
    std::fs::write(folder.join("plate_0001.png"), b"not a picture").expect("the frame is written");
    let error = session
        .execute(
            "film.media.sequence",
            &json!({ "item": item, "path": folder.join("plate_0001.png").to_string_lossy() }),
        )
        .expect_err("the sequence is refused");
    assert!(error.to_string().contains("not a run"), "the refusal says so: {error}");
}

/// An item may be **audio**, and it holds the rate of the file.
#[test]
fn an_item_may_be_audio() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    session
        .execute(
            "film.media.audio",
            &json!({ "item": item, "path": "/x/sound.wav", "sample_rate": 44100, "duration": 100 }),
        )
        .expect("the item is audio");
    let read = media(&mut session, item);
    assert_eq!(read["kind"], "audio", "the item is audio");
    let facts = read["media"].as_object().expect("the media is there");
    assert_eq!(facts["sample_rate"], 44100, "the sample rate is held");
    assert_eq!(facts["duration"], 100, "and the duration");
}

/// A **sample rate** outside the bound is refused.
#[test]
fn a_sample_rate_outside_the_bound_is_refused() {
    let mut session = session();
    let (_bin, item) = item(&mut session);
    for rate in [100.0, 1_000_000.0] {
        let error = session
            .execute("film.media.audio", &json!({ "item": item, "sample_rate": rate }))
            .expect_err("the media is refused");
        assert!(error.to_string().contains("hertz"), "the refusal says so: {error}");
    }
}
