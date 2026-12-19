//! The **track preset**: a named set of the track's facts, and applying
//! one writes those facts.

use craftkit_sdk::serde_json;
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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-preset-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A track called `bass`, an instrument track, and its id.
fn a_track(session: &mut Session) -> u64 {
    session
        .execute("sound.track.add", &json!({ "name": "bass", "track_kind": "instrument" }))
        .expect("the track is added")
        .data["id"]
        .as_u64()
        .expect("the track has an id")
}

/// **Applying a preset writes the facts it holds**, and a fact the preset
/// does not hold is left as it was.
#[test]
fn applying_a_preset_writes_the_facts_it_holds() {
    let mut session = session();
    let directory = directory("applied");
    let path = format!("{directory}/vocal.json");
    let preset = json!({
        "format": "craftkit-track-preset",
        "version": 1,
        "name": "vocal",
        "fader_db": -6.0,
        "pan": 0.25,
        "phase_invert": true,
        "comment": "close",
        "instrument": "subtractive_synth",
        "timebase": "ticks",
    });
    std::fs::write(&path, serde_json::to_string_pretty(&preset).expect("the preset is written"))
        .expect("the preset file is written");
    let track = a_track(&mut session);
    let outcome = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": path }))
        .expect("the preset is applied");
    assert_eq!(outcome.data["name"], json!("vocal"), "the answer names the preset");
    assert_eq!(outcome.data["track"], json!(track), "and the track it was applied to");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["fader_db"], json!(-6.0), "the fader is the preset's");
    assert_eq!(node.data["pan"], json!(0.25), "the pan is the preset's");
    assert_eq!(node.data["phase_invert"], json!(true), "the phase is the preset's");
    assert_eq!(node.data["comment"], json!("close"), "the comment is the preset's");
    assert_eq!(node.data["instrument"], json!("subtractive_synth"), "the instrument is the preset's");
    assert_eq!(node.data["timebase"], json!("ticks"), "the timebase is the preset's");
    assert_eq!(node.data["trim_db"], json!(0.0), "a fact the preset does not hold is left as it was");
    assert_eq!(node.data["mute"], json!(false), "and so is the mute");
}

/// A **preset that is not there** is refused, and so are a file that is
/// not a track preset, a field that is not one of the track's facts, a
/// value a fact cannot hold, a track that is not there and a node that is
/// not a track: a refused command leaves the track as it was.
#[test]
fn a_preset_that_is_not_there_is_refused() {
    let mut session = session();
    let directory = directory("refused");
    let track = a_track(&mut session);
    let missing = format!("{directory}/missing.json");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": missing }))
        .expect_err("a preset that is not there is refused");
    assert!(refused.to_string().contains("cannot be read"), "the refusal says why: {refused}");
    let words = format!("{directory}/words.json");
    std::fs::write(&words, b"not json at all").expect("the file is written");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": words }))
        .expect_err("a file that is not JSON is refused");
    assert!(refused.to_string().contains("not a track preset"), "the refusal says why: {refused}");
    let other = format!("{directory}/other.json");
    std::fs::write(&other, json!({ "format": "something-else", "name": "vocal" }).to_string())
        .expect("the file is written");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": other }))
        .expect_err("a file with another format is refused");
    assert!(refused.to_string().contains("not a track preset"), "the refusal says why: {refused}");
    let strange = format!("{directory}/strange.json");
    std::fs::write(
        &strange,
        json!({ "format": "craftkit-track-preset", "name": "vocal", "colour": "red" }).to_string(),
    )
    .expect("the file is written");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": strange }))
        .expect_err("an unknown field is refused");
    assert!(refused.to_string().contains("colour"), "the refusal names the field: {refused}");
    let loud = format!("{directory}/loud.json");
    std::fs::write(
        &loud,
        json!({ "format": "craftkit-track-preset", "name": "vocal", "fader_db": 100.0 }).to_string(),
    )
    .expect("the file is written");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": loud }))
        .expect_err("a fader out of range is refused");
    assert!(refused.to_string().contains("fader"), "the refusal says which fact: {refused}");
    assert!(refused.to_string().contains("100"), "and what it said: {refused}");
    let trumpet = format!("{directory}/trumpet.json");
    std::fs::write(
        &trumpet,
        json!({ "format": "craftkit-track-preset", "name": "vocal", "instrument": "trumpet" }).to_string(),
    )
    .expect("the file is written");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": track, "path": trumpet }))
        .expect_err("an instrument the tree does not have is refused");
    assert!(refused.to_string().contains("trumpet"), "the refusal names the instrument: {refused}");
    let node = session.document().node(track).expect("the track is there");
    assert_eq!(node.data["fader_db"], json!(0.0), "the track keeps the fader it had");
    assert_eq!(node.data["instrument"], json!(null), "and the instrument it had");
    let refused = session
        .execute("sound.track.preset.apply", &json!({ "track": 999_999, "path": loud }))
        .expect_err("a track that is not there is refused");
    assert!(refused.to_string().contains("no track"), "the refusal says why: {refused}");
}
