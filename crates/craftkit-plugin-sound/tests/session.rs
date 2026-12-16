//! The **session read from outside**: an imported file registered as a
//! source, the session written as text, the media checked and the
//! document inspected.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-session-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **mono** sound of a second, and its path.
fn a_sound(name: &str) -> String {
    let directory = directory(name);
    let path = format!("{directory}/{name}.wav");
    let samples: Vec<f32> = (0..48_000_u32).map(|frame| frame as f32 / 48_000.0).collect();
    std::fs::write(&path, craftkit_wav::write(1, 48_000, &samples)).expect("the file is on the disk");
    path
}

/// The number of nodes in the document.
fn nodes(session: &Session) -> usize {
    session.document().walk().count()
}

/// An **imported file becomes a source** that is registered with the
/// file's own shape.
#[test]
fn an_imported_file_becomes_a_source() {
    let mut session = session();
    let path = a_sound("imported");
    let outcome =
        session.execute("sound.source.import", &json!({ "path": path })).expect("the file is imported");
    let id = outcome.data["id"].as_u64().expect("the source has an id");
    assert_eq!(outcome.data["channels"], json!(1), "the channels are the file's");
    assert_eq!(outcome.data["frames"], json!(48_000), "the frames are the file's");
    assert_eq!(outcome.data["sample_rate"], json!(48_000), "the rate is the file's");
    let node = session.document().node(id).expect("the source is in the document");
    assert_eq!(node.kind, "sound.source", "the source is registered as a source");
    assert_eq!(node.name, path, "and it is named by the file it came from");
    let refused = session
        .execute("sound.source.import", &json!({ "path": format!("{}/missing.wav", directory("missing")) }))
        .expect_err("a file that is not there is refused");
    assert!(refused.to_string().contains("cannot be read"), "the refusal says why: {refused}");
}

/// The **text written out** holds the session's facts, and the same text
/// is written to a file when a path is given.
#[test]
fn the_text_written_out_holds_the_sessions_facts() {
    let mut session = session();
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    session
        .execute(
            "sound.clip.add",
            &json!({ "track": track, "start": 0, "length": 1_000, "name": "take one" }),
        )
        .expect("the clip is added");
    let outcome = session.execute("sound.session.text", &json!({})).expect("the session is written");
    let text = outcome.data["text"].as_str().expect("the text is there").to_string();
    assert!(text.contains("SAMPLE RATE:\t48000"), "the text holds the session's rate: {text}");
    assert!(text.contains("TRACK NAME:\tdrums"), "the text holds the track: {text}");
    assert!(text.contains("take one"), "the text holds the clip: {text}");
    let directory = directory("text");
    let path = format!("{directory}/session.txt");
    session.execute("sound.session.text", &json!({ "path": path })).expect("the text is written to the file");
    let written = std::fs::read_to_string(&path).expect("the file is readable");
    assert_eq!(written, text, "the file holds the same text");
    let refused = session
        .execute("sound.session.text", &json!({ "path": path }))
        .expect_err("an existing file is refused without replace");
    assert!(refused.to_string().contains("set replace"), "the refusal says why: {refused}");
    session
        .execute("sound.session.text", &json!({ "path": path, "replace": true }))
        .expect("the file is written over with replace");
}

/// A **health check** reports a missing file and changes nothing.
#[test]
fn a_health_check_reports_a_missing_file_and_changes_nothing() {
    let mut session = session();
    let path = a_sound("health");
    let id =
        session.execute("sound.source.import", &json!({ "path": path })).expect("the file is imported").data
            ["id"]
            .as_u64()
            .expect("the source has an id");
    let healthy = session.execute("sound.health.read", &json!({})).expect("the health is read");
    assert_eq!(healthy.data["healthy"], json!(true), "a file that is there is healthy");
    std::fs::remove_file(&path).expect("the file is removed");
    let before = nodes(&session);
    let outcome = session.execute("sound.health.read", &json!({})).expect("the health is read");
    assert_eq!(outcome.data["healthy"], json!(false), "a missing file is not healthy");
    assert_eq!(outcome.data["issue_count"], json!(1), "one issue is reported");
    assert_eq!(outcome.data["issues"][0]["source"], json!(id), "the issue names the source");
    assert_eq!(outcome.data["issues"][0]["path"], json!(path), "and the file it wants");
    assert_eq!(nodes(&session), before, "the document is unchanged");
    assert!(session.document().node(id).is_some(), "the source is still there");
}

/// An **inspect** answers with what the document holds and writes
/// nothing.
#[test]
fn an_inspect_answers_with_what_the_document_holds() {
    let mut session = session();
    let path = a_sound("inspect");
    session.execute("sound.source.import", &json!({ "path": path })).expect("the file is imported");
    session.execute("sound.track.add", &json!({ "name": "drums" })).expect("the track is added");
    let track = session.document().node_by_name("drums").expect("the track is there").id;
    session
        .execute(
            "sound.clip.add",
            &json!({ "track": track, "start": 0, "length": 1_000, "name": "take one" }),
        )
        .expect("the clip is added");
    let before = nodes(&session);
    let summary = session.execute("sound.session.inspect", &json!({})).expect("the session is inspected");
    assert_eq!(summary.data["tracks"], json!(1), "the inspect counts the tracks");
    assert_eq!(summary.data["clips"], json!(1), "the clips");
    assert_eq!(summary.data["sources"], json!(1), "the sources");
    assert_eq!(summary.data["sample_rate"], json!(48_000), "and the session's rate");
    assert!(summary.data.get("track_list").is_none(), "the summary has no lists");
    let full = session
        .execute("sound.session.inspect", &json!({ "detail": "full" }))
        .expect("the full inspect is read");
    assert_eq!(full.data["track_list"][0]["name"], json!("drums"), "the full inspect lists the track");
    assert_eq!(full.data["clip_list"][0]["name"], json!("take one"), "and the clip");
    assert_eq!(full.data["source_list"][0]["path"], json!(path), "and the source");
    let refused = session
        .execute("sound.session.inspect", &json!({ "detail": "deep" }))
        .expect_err("an unknown detail is refused");
    assert!(refused.to_string().contains("not one"), "the refusal names the detail: {refused}");
    assert_eq!(nodes(&session), before, "the inspect wrote nothing");
}
