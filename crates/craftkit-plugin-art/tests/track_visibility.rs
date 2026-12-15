//! The **visibility** of a track.
//!
//! Every kind of track but the audio one may be hidden: the flag is on the
//! lane, and the elements are still on the timeline when it is set.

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

/// A track is **hidden**, and it says so.
#[test]
fn a_track_is_hidden() {
    let (mut session, video, _, _) = a_project();
    let outcome =
        session.execute("art.track.visibility", &json!({ "track": video })).expect("the track is hidden");
    assert_eq!(outcome.data["hidden"], json!(true), "the answer says it is hidden");
    let track = session.document().node(video).expect("the track is there");
    assert!(track.hidden, "and the track says it is hidden");
}

/// A text track may be hidden too, and the **same command** flips the
/// flag back: a hidden track says so otherwise.
#[test]
fn a_track_is_hidden_and_shown_again() {
    let (mut session, _, _, text) = a_project();
    session.execute("art.track.visibility", &json!({ "track": text })).expect("the track is hidden");
    let outcome =
        session.execute("art.track.visibility", &json!({ "track": text })).expect("the track is shown");
    assert_eq!(outcome.data["hidden"], json!(false), "the second run shows it");
    let track = session.document().node(text).expect("the track is there");
    assert!(!track.hidden, "and the track says it is not hidden");
}

/// A hidden track **keeps its elements**: they are still on the timeline,
/// and the timeline still measures them.
#[test]
fn a_hidden_track_keeps_its_elements() {
    let (mut session, video, _, _) = a_project();
    let before = session.evaluate();
    session.execute("art.track.visibility", &json!({ "track": video })).expect("the track is hidden");
    let track = session.document().node(video).expect("the track is there");
    assert_eq!(track.children.len(), 1, "the element is still on the track");
    assert_eq!(track.children[0].data["start"], json!(0), "and it did not move");
    let after = session.evaluate();
    assert_eq!(
        after.items.iter().find(|item| item.kind == "art.timeline").map(|item| item.value["end"].clone()),
        before.items.iter().find(|item| item.kind == "art.timeline").map(|item| item.value["end"].clone()),
        "and the track is as long as it was"
    );
}

/// Hiding an **audio** track is refused by name: it is not drawn.
#[test]
fn a_hide_of_an_audio_track_is_refused() {
    let (mut session, _, audio, _) = a_project();
    let error = session
        .execute("art.track.visibility", &json!({ "track": audio }))
        .expect_err("an audio track is not drawn");
    assert!(error.to_string().contains("not drawn"), "the refusal says what is wrong: {error}");
}

/// Hiding a track that is **not there** is refused.
#[test]
fn a_hide_of_a_track_that_is_not_there_is_refused() {
    let (mut session, _, _, _) = a_project();
    let error =
        session.execute("art.track.visibility", &json!({ "track": 999 })).expect_err("there is no track 999");
    assert!(error.to_string().contains("there is no track"), "the refusal says what is wrong: {error}");
}

/// Hiding something that is **not a track** is refused.
#[test]
fn a_hide_of_something_that_is_not_a_track_is_refused() {
    let (mut session, video, _, _) = a_project();
    let element = session.document().node(video).and_then(|track| track.children.first()).map(|c| c.id);
    let element = element.expect("the element is there");
    let error = session
        .execute("art.track.visibility", &json!({ "track": element }))
        .expect_err("an element is not a track");
    assert!(error.to_string().contains("not a track"), "the refusal says what is wrong: {error}");
}
