//! The **sampler**: a source that plays a sample, and a sample that is not
//! there is refused.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_sound::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the sound battery.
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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-sampler-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// The first sample of what was rendered.
fn rendered(path: &str) -> f32 {
    let written = std::fs::read(path).expect("the sound is on the disk");
    let sound = craftkit_wav::read(&written, &craftkit_wav::Limits::default()).expect("the sound is read");
    sound.samples[0]
}

/// The **sampler plays the sample it was loaded with**: the source names
/// the sample it plays and measures it, and a clip that plays the source
/// plays the sample.
#[test]
fn the_sampler_plays_the_sample_it_was_loaded_with() {
    let mut session = session();
    let directory = directory("plays");
    let path = format!("{directory}/sample.wav");
    let samples = [0.25_f32; 800];
    std::fs::write(&path, craftkit_wav::write(1, 48_000, &samples)).expect("the sample is written");
    let outcome =
        session.execute("sound.sampler.load", &json!({ "path": path })).expect("the sample is loaded");
    let source = outcome.data["id"].as_u64().expect("the source has an id");
    assert_eq!(outcome.data["frames"], json!(800), "the answer says how long the sample is");
    assert_eq!(outcome.data["channels"], json!(1), "and how many channels it has");
    assert_eq!(outcome.data["sample_rate"], json!(48_000), "and the rate it was recorded at");
    let node = session.document().node(source).expect("the source is there");
    assert_eq!(node.kind, "sound.source", "a sampler is a source");
    assert_eq!(node.data["path"], json!(path), "and it names the sample it plays");
    assert_eq!(node.data["frames"], json!(800), "with the sample's length");
    session.execute("sound.track.add", &json!({ "name": "keys" })).expect("the track is added");
    let track = session.document().node_by_name("keys").expect("the track is there").id;
    session
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 800, "source": source }))
        .expect("the clip is added");
    let output = format!("{directory}/out.wav");
    session.execute("sound.render", &json!({ "path": output })).expect("the sound is rendered");
    let sample = rendered(&output);
    assert!((sample - 0.25).abs() < 1e-3, "the sampler plays the sample it was loaded with: {sample}");
}

/// A **sample that is not there** is refused, and so are a path that is
/// empty, a file that is not a sound the kit reads and a sound with no
/// audio in it, and nothing is added to the document.
#[test]
fn a_sample_that_is_not_there_is_refused() {
    let mut session = session();
    let directory = directory("refused");
    let missing = format!("{directory}/missing.wav");
    let refused = session
        .execute("sound.sampler.load", &json!({ "path": missing }))
        .expect_err("a sample that is not there is refused");
    let message = refused.to_string();
    assert!(message.contains("missing.wav"), "the refusal names the sample: {message}");
    let refused = session
        .execute("sound.sampler.load", &json!({ "path": "   " }))
        .expect_err("an empty path is refused");
    assert!(refused.to_string().contains("which sample"), "the refusal says why: {refused}");
    let not_audio = format!("{directory}/words.wav");
    std::fs::write(&not_audio, b"not a sound at all").expect("the file is written");
    let refused = session
        .execute("sound.sampler.load", &json!({ "path": not_audio }))
        .expect_err("a file that is not a sound is refused");
    assert!(refused.to_string().contains("not a sound"), "the refusal says why: {refused}");
    let empty = format!("{directory}/empty.wav");
    std::fs::write(&empty, craftkit_wav::write(1, 48_000, &[])).expect("the sound is written");
    let refused = session
        .execute("sound.sampler.load", &json!({ "path": empty }))
        .expect_err("a sound with no audio is refused");
    assert!(refused.to_string().contains("no audio"), "the refusal says why: {refused}");
    assert_eq!(
        session.document().walk().filter(|node| node.kind == "sound.source").count(),
        0,
        "nothing was added to the document"
    );
}
