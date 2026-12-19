//! The **setup of the session** and the **devices** it uses: the session
//! says what they are, and a device that is not there is refused by name.

use craftkit_sdk::serde_json::Value as Json;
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

/// The session's own settings, as the battery says them.
fn settings(session: &mut Session) -> Json {
    session.execute("sound.session.set", &json!({})).expect("the session is read").data
}

/// The session's payload as the document holds it.
fn payload(session: &Session) -> Json {
    session.document().data["sound"].clone()
}

/// A track of the given kind, and its id.
fn a_track(session: &mut Session, name: &str, kind: &str) -> u64 {
    session
        .execute("sound.track.add", &json!({ "name": name, "track_kind": kind }))
        .expect("the track is added")
        .data["id"]
        .as_u64()
        .expect("the track has an id")
}

/// The **setup** is what was set, and a rate, a depth or a buffer size
/// the battery does not know is refused without changing what the
/// session had.
#[test]
fn the_setup_is_what_was_set() {
    let mut session = session();
    let held = settings(&mut session);
    assert_eq!(held["frame_rate"], json!("24"), "a session is read at twenty-four frames a second");
    assert_eq!(held["bit_depth"], json!("24"), "and at twenty-four bits");
    assert_eq!(held["output_device"], json!(null), "and names no output device");
    assert_eq!(held["buffer_size"], json!(null), "and asks for no buffer size");

    let outcome = session
        .execute(
            "sound.setup.set",
            &json!({
                "name": "The Mix",
                "frame_rate": "29.97 Drop",
                "bit_depth": "32f",
                "device": "Built-In Audio",
                "buffer_size": 256,
            }),
        )
        .expect("the setup is set");
    assert_eq!(outcome.data["name"], json!("The Mix"), "the session is named");
    assert_eq!(outcome.data["frame_rate"], json!("29.97 Drop"), "the frame rate is set");
    assert_eq!(outcome.data["bit_depth"], json!("32f"), "the bit depth is set");
    assert_eq!(outcome.data["output_device"], json!("Built-In Audio"), "the device is set");
    assert_eq!(outcome.data["buffer_size"], json!(256), "the buffer size is set");
    assert_eq!(session.document().name, "The Mix", "the document carries the session's name");
    let held = payload(&session);
    assert_eq!(held["frame_rate"], json!("29.97 Drop"), "the document says the frame rate");
    assert_eq!(held["bit_depth"], json!("32f"), "the document says the bit depth");
    assert_eq!(held["output_device"], json!("Built-In Audio"), "the document says the device");
    assert_eq!(held["buffer_size"], json!(256), "the document says the buffer size");

    // The session's own set command reports the setup beside its settings.
    let outcome =
        session.execute("sound.session.set", &json!({ "sample_rate": 96_000 })).expect("the rate is set");
    assert_eq!(outcome.data["frame_rate"], json!("29.97 Drop"), "the session says the frame rate");
    assert_eq!(outcome.data["bit_depth"], json!("32f"), "the session says the bit depth");
    assert_eq!(outcome.data["output_device"], json!("Built-In Audio"), "the session says the device");
    assert_eq!(outcome.data["buffer_size"], json!(256), "the session says the buffer size");

    // Every rate the tree has and every depth is accepted.
    for rate in [
        "23.976",
        "24",
        "25",
        "29.97",
        "29.97 Drop",
        "30",
        "47.952",
        "48",
        "50",
        "59.94",
        "59.94 Drop",
        "60",
        "100",
        "119.88",
        "120",
    ] {
        let outcome =
            session.execute("sound.setup.set", &json!({ "frame_rate": rate })).expect("the rate is set");
        assert_eq!(outcome.data["frame_rate"], json!(rate), "the rate is `{rate}`");
    }
    for depth in ["16", "24", "32f"] {
        let outcome =
            session.execute("sound.setup.set", &json!({ "bit_depth": depth })).expect("the depth is set");
        assert_eq!(outcome.data["bit_depth"], json!(depth), "the depth is `{depth}`");
    }

    // An empty device name clears the device, and the buffer size is
    // cleared by its own flag.
    let outcome = session
        .execute("sound.setup.set", &json!({ "device": "", "clear_buffer_size": true }))
        .expect("the device and the buffer are cleared");
    assert_eq!(outcome.data["output_device"], json!(null), "an empty name clears the device");
    assert_eq!(outcome.data["buffer_size"], json!(null), "the flag clears the buffer size");
    let held = payload(&session);
    assert_eq!(held["output_device"], json!(null), "the document says the device is gone");
    assert_eq!(held["buffer_size"], json!(null), "and the buffer size is gone");

    // A rate, a depth or a buffer size that is not one, and a name that
    // is empty, are refused by name.
    let refused = session
        .execute("sound.setup.set", &json!({ "frame_rate": "23.98" }))
        .expect_err("an unknown frame rate is refused");
    assert!(
        refused.to_string().contains("23.98") && refused.to_string().contains("29.97 Drop"),
        "the refusal names the rate and the rates there are: {refused}"
    );
    let refused = session
        .execute("sound.setup.set", &json!({ "bit_depth": "20" }))
        .expect_err("an unknown bit depth is refused");
    assert!(
        refused.to_string().contains("20") && refused.to_string().contains("32f"),
        "the refusal names the depth and the depths there are: {refused}"
    );
    for size in [json!(8), json!(8193), json!(128.5), json!(-16), json!(0)] {
        let refused = session
            .execute("sound.setup.set", &json!({ "buffer_size": size }))
            .expect_err("a buffer size that is not one is refused");
        assert!(refused.to_string().contains("buffer_size"), "the refusal says why: {refused}");
    }
    let refused =
        session.execute("sound.setup.set", &json!({ "name": "   " })).expect_err("an empty name is refused");
    assert!(refused.to_string().contains("needs a name"), "the refusal says why: {refused}");
    let refused = session
        .execute("sound.setup.set", &json!({ "buffer_size": 128, "clear_buffer_size": true }))
        .expect_err("setting and clearing the buffer size together is refused");
    assert!(refused.to_string().contains("set and cleared"), "the refusal says why: {refused}");
    // The session kept what it had: the last rate and depth that were
    // accepted, and no device or buffer size.
    let held = settings(&mut session);
    assert_eq!(held["frame_rate"], json!("120"), "the session keeps the rate it had");
    assert_eq!(held["bit_depth"], json!("32f"), "the session keeps the depth it had");
    assert_eq!(held["output_device"], json!(null), "the session keeps no device");
    assert_eq!(held["buffer_size"], json!(null), "the session keeps no buffer size");
    assert_eq!(session.document().name, "The Mix", "the session keeps its name");
}

/// The **devices listed** are the devices the session uses: the output
/// device and the instrument of each instrument track; a device that is
/// not there is refused by name.
#[test]
fn the_devices_listed_are_the_devices_the_session_uses() {
    let mut session = session();
    let listed = session.execute("sound.device.list", &json!({})).expect("the devices are listed");
    assert_eq!(listed.data["count"], json!(0), "a fresh session uses no device");
    assert_eq!(listed.data["devices"], json!([]), "and lists none");

    session
        .execute("sound.setup.set", &json!({ "device": "Built-In Audio", "buffer_size": 512 }))
        .expect("the device is set");
    let bass = a_track(&mut session, "bass", "instrument");
    session
        .execute("sound.track.instrument.set", &json!({ "track": bass, "instrument": "subtractive_synth" }))
        .expect("the instrument is set");
    a_track(&mut session, "drums", "audio");

    let listed = session.execute("sound.device.list", &json!({})).expect("the devices are listed");
    assert_eq!(listed.data["count"], json!(2), "the output and the instrument are the devices");
    assert_eq!(listed.data["devices"][0]["kind"], json!("output"), "the output device comes first");
    assert_eq!(listed.data["devices"][0]["name"], json!("Built-In Audio"), "and is named by its name");
    assert_eq!(listed.data["devices"][0]["buffer_size"], json!(512), "and holds its buffer size");
    assert_eq!(listed.data["devices"][1]["kind"], json!("instrument"), "then the instrument");
    assert_eq!(listed.data["devices"][1]["name"], json!("subtractive_synth"), "the instrument's name");
    assert_eq!(listed.data["devices"][1]["track"], json!(bass), "the track it is on");
    assert_eq!(listed.data["devices"][1]["track_name"], json!("bass"), "and that track's name");

    let one = session
        .execute("sound.device.list", &json!({ "device": "Built-In Audio" }))
        .expect("the device is read");
    assert_eq!(one.data["name"], json!("Built-In Audio"), "the device is read by its name");
    assert_eq!(one.data["count"], json!(1), "the name is on one device");
    assert_eq!(one.data["devices"][0]["kind"], json!("output"), "and it is the output device");

    let refused = session
        .execute("sound.device.list", &json!({ "device": "No Such Device" }))
        .expect_err("a device that is not there is refused");
    assert!(refused.to_string().contains("No Such Device"), "the refusal names the device: {refused}");
    let refused = session
        .execute("sound.device.list", &json!({ "device": "  " }))
        .expect_err("a blank device name is refused");
    assert!(refused.to_string().contains("needs a name"), "the refusal says why: {refused}");

    // The device cleared, the session uses only the instrument.
    session.execute("sound.setup.set", &json!({ "device": "" })).expect("the device is cleared");
    let listed = session.execute("sound.device.list", &json!({})).expect("the devices are listed");
    assert_eq!(listed.data["count"], json!(1), "only the instrument is left");
    assert_eq!(listed.data["devices"][0]["kind"], json!("instrument"), "and it is the instrument");
}
