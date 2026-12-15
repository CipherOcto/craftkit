//! The **mute** of a track.
//!
//! A track that has sound may be muted: the flag is on the lane, and what
//! is on the lane does not move, does not leave and does not change its
//! length.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_art::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the art battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A project with a scene and three tracks: a video track with one
/// element on it, an audio track and a text track.
fn a_project() -> (Session, u64, u64, u64) {
    let ecosystem = ecosystem();
    let mut session = ecosystem.session();
    let project = session
        .execute("art.project.add", &json!({ "name": "the film" }))
        .expect("the project is added")
        .data["id"]
        .as_u64()
        .expect("the project has an id");
    let scene = session
        .execute("art.scene.add", &json!({ "project": project, "name": "act one", "main": true }))
        .expect("the scene is added")
        .data["id"]
        .as_u64()
        .expect("the scene has an id");
    let video = session
        .execute("art.track.video.add", &json!({ "scene": scene, "name": "V1" }))
        .expect("the video track is added")
        .data["id"]
        .as_u64()
        .expect("the video track has an id");
    let audio = session
        .execute("art.track.audio.add", &json!({ "scene": scene, "name": "A1" }))
        .expect("the audio track is added")
        .data["id"]
        .as_u64()
        .expect("the audio track has an id");
    let text = session
        .execute("art.track.text.add", &json!({ "scene": scene, "name": "T1" }))
        .expect("the text track is added")
        .data["id"]
        .as_u64()
        .expect("the text track has an id");
    session
        .execute(
            "art.element.video.add",
            &json!({ "track": video, "name": "the shot", "start": 0, "duration": 100, "media": "m_1" }),
        )
        .expect("the element is added");
    (session, video, audio, text)
}

/// A track is **muted**, and it says so.
#[test]
fn a_track_is_muted() {
    let (mut session, video, _, _) = a_project();
    let outcome = session.execute("art.track.mute", &json!({ "track": video })).expect("the track is muted");
    assert_eq!(outcome.data["muted"], json!(true), "the answer says it is muted");
    let track = session.document().node(video).expect("the track is there");
    assert!(track.muted, "and the track says it is muted");
}

/// A track that has sound **may be muted too**.
#[test]
fn an_audio_track_is_muted() {
    let (mut session, _, audio, _) = a_project();
    let outcome = session.execute("art.track.mute", &json!({ "track": audio })).expect("the track is muted");
    assert_eq!(outcome.data["muted"], json!(true), "the answer says it is muted");
}

/// Muting the same track **twice** leaves it as it was: the same command
/// flips the flag, and an explicit value sets it.
#[test]
fn a_track_is_muted_and_unmuted() {
    let (mut session, video, _, _) = a_project();
    session.execute("art.track.mute", &json!({ "track": video })).expect("the track is muted");
    let outcome =
        session.execute("art.track.mute", &json!({ "track": video })).expect("the track is unmuted");
    assert_eq!(outcome.data["muted"], json!(false), "the second run unmutes it");
    let track = session.document().node(video).expect("the track is there");
    assert!(!track.muted, "and the track says it is not muted");
    // An explicit value sets the flag rather than flipping it.
    let outcome = session
        .execute("art.track.mute", &json!({ "track": video, "muted": true }))
        .expect("the track is muted");
    assert_eq!(outcome.data["muted"], json!(true), "an explicit true mutes it");
    let outcome = session
        .execute("art.track.mute", &json!({ "track": video, "muted": true }))
        .expect("the track is muted");
    assert_eq!(outcome.data["muted"], json!(true), "and an explicit true again keeps it muted");
}

/// A mute does not change what is **on** the track: the element is still
/// there, and the timeline still measures it.
#[test]
fn a_muted_track_keeps_its_elements() {
    let (mut session, video, _, _) = a_project();
    let before = session.evaluate();
    session.execute("art.track.mute", &json!({ "track": video })).expect("the track is muted");
    let track = session.document().node(video).expect("the track is there");
    assert_eq!(track.children.len(), 1, "the element is still on the track");
    let after = session.evaluate();
    assert_eq!(
        after.items.iter().find(|item| item.kind == "art.timeline").map(|item| item.value["end"].clone()),
        before.items.iter().find(|item| item.kind == "art.timeline").map(|item| item.value["end"].clone()),
        "and the track is as long as it was"
    );
}

/// Muting a track that is **not there** is refused.
#[test]
fn a_mute_of_a_track_that_is_not_there_is_refused() {
    let (mut session, _, _, _) = a_project();
    let error =
        session.execute("art.track.mute", &json!({ "track": 999 })).expect_err("there is no track 999");
    assert!(error.to_string().contains("there is no track"), "the refusal says what is wrong: {error}");
}

/// Muting a track that has **no sound** is refused by name.
#[test]
fn a_mute_of_a_track_with_no_sound_is_refused() {
    let (mut session, _, _, text) = a_project();
    let error =
        session.execute("art.track.mute", &json!({ "track": text })).expect_err("a text track has no sound");
    assert!(error.to_string().contains("no sound to mute"), "the refusal says what is wrong: {error}");
}

/// Muting something that is **not a track** is refused.
#[test]
fn a_mute_of_something_that_is_not_a_track_is_refused() {
    let (mut session, video, _, _) = a_project();
    let element = session.document().node(video).and_then(|track| track.children.first()).map(|c| c.id);
    let element = element.expect("the element is there");
    let error = session
        .execute("art.track.mute", &json!({ "track": element }))
        .expect_err("an element is not a track");
    assert!(error.to_string().contains("not a track"), "the refusal says what is wrong: {error}");
}
