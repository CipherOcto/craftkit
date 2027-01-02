//! **Linear timecode**: encoding a timecode into a WAV file and decoding the
//! frames back, forward, backwards and at other speeds.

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

/// A directory of this test's own.
fn directory(name: &str) -> String {
    craftkit_scratch::dir(&format!("craftkit-ltc-{name}"))
        .expect("the directory is made")
        .to_string_lossy()
        .to_string()
}

/// Encode `frames` frames at `rate` starting at `timecode` into `path`.
fn encode(
    session: &mut Session,
    path: &str,
    timecode: &str,
    rate: &str,
    frames: i64,
) -> craftkit_sdk::serde_json::Value {
    session
        .execute(
            "sound.ltc.encode",
            &json!({
                "path": path,
                "timecode": timecode,
                "rate": rate,
                "frames": frames,
                "sample_rate": 48_000,
            }),
        )
        .expect("the timecode is encoded")
        .data
}

/// The decoded answer of the file at `path`.
fn decode(
    session: &mut Session,
    path: &str,
    params: craftkit_sdk::serde_json::Value,
) -> craftkit_sdk::serde_json::Value {
    let mut with_path = params;
    with_path["path"] = json!(path);
    session.execute("sound.ltc.decode", &with_path).expect("the file is decoded").data
}

/// The timecode labels of the decoded frames.
fn labels(answer: &craftkit_sdk::serde_json::Value) -> Vec<String> {
    answer["frames"]
        .as_array()
        .map(|frames| {
            frames.iter().filter_map(|frame| frame["timecode"].as_str().map(str::to_string)).collect()
        })
        .unwrap_or_default()
}

/// A timecode is encoded into a WAV file and decoded back frame for frame,
/// with every frame's parity right.
#[test]
fn a_timecode_round_trips_through_a_wav() {
    let directory = directory("roundtrip");
    let path = format!("{directory}/code.wav");
    let mut session = session();
    let made = encode(&mut session, &path, "01:00:00:00", "30", 30);
    assert_eq!(made["rate"], json!("30"));
    assert_eq!(made["timecode"], json!("01:00:00:00"));
    assert_eq!(made["frames"], json!(30));
    assert_eq!(made["sample_rate"], json!(48_000));
    assert!(made["bytes"].as_u64().unwrap_or(0) > 44, "the WAV has samples");
    let answer = decode(&mut session, &path, json!({ "rate": "30" }));
    assert_eq!(answer["sample_rate"], json!(48_000));
    assert_eq!(answer["channels"], json!(1));
    assert_eq!(answer["rate"], json!("30"));
    assert_eq!(answer["locked"], json!(true));
    assert_eq!(answer["directions"], json!(["forward"]));
    assert_eq!(answer["parity_errors"], json!(0), "every frame's parity is right");
    assert_eq!(answer["first"], json!("01:00:00:00"));
    let seen = answer["frames_seen"].as_u64().expect("a count");
    assert!(seen >= 25, "about a second of 30 fps frames: {seen}");
    let list = answer["frames"].as_array().expect("frames are listed");
    assert_eq!(list.len() as u64, seen);
    assert!(list.iter().all(|frame| frame["parity_ok"] == json!(true)));
    let found = labels(&answer);
    assert_eq!(found[0], "01:00:00:00");
    assert!(found.iter().any(|label| label == "01:00:00:10"), "{found:?}");
    assert!(answer["truncated"].as_bool() == Some(false));
    assert!(list[0]["sample"].as_u64().is_some(), "a frame names its sample");
}

/// Every rate LTC supports round-trips, and the answer names the rate it saw.
#[test]
fn every_supported_rate_round_trips() {
    let directory = directory("rates");
    let mut session = session();
    for (rate, nominal) in
        [("23.976", 24_i64), ("24", 24), ("25", 25), ("29.97", 30), ("29.97 Drop", 30), ("30", 30)]
    {
        let path = format!("{directory}/rate-{}.wav", rate.replace(' ', "-"));
        let made = encode(&mut session, &path, "01:00:00:00", rate, nominal);
        assert_eq!(made["rate"], json!(rate));
        let answer = decode(&mut session, &path, json!({ "rate": rate }));
        assert_eq!(answer["rate"], json!(rate), "{rate}: the answer names the rate");
        assert_eq!(answer["parity_errors"], json!(0), "{rate}: parity");
        assert_eq!(answer["errors"], json!(0), "{rate}: no errors");
        let seen = answer["frames_seen"].as_u64().expect("a count");
        assert!(seen >= (nominal as u64).saturating_sub(3), "{rate}: {seen} frames in a second");
        let found = labels(&answer);
        let start = if rate.contains("Drop") { "01:00:00;00" } else { "01:00:00:00" };
        assert_eq!(found[0], start, "{rate}");
    }
}

/// A drop-frame rate writes and reads its semicolon labels, and the dropped
/// labels of an ordinary minute never appear.
#[test]
fn drop_frame_labels_are_read_and_dropped_ones_are_skipped() {
    let directory = directory("drop");
    let mut session = session();
    let path = format!("{directory}/minute.wav");
    encode(&mut session, &path, "00:00:59:28", "29.97 Drop", 6);
    let answer = decode(&mut session, &path, json!({ "rate": "29.97 Drop" }));
    let found = labels(&answer);
    assert!(found.iter().any(|label| label == "00:01:00;02"), "{found:?}");
    assert!(!found.iter().any(|label| label == "00:01:00;00"), "{found:?}");
    assert!(!found.iter().any(|label| label == "00:01:00;01"), "{found:?}");
    let path = format!("{directory}/tenth.wav");
    encode(&mut session, &path, "00:09:59:28", "29.97 Drop", 6);
    let answer = decode(&mut session, &path, json!({ "rate": "29.97 Drop" }));
    let found = labels(&answer);
    assert!(found.iter().any(|label| label == "00:10:00;00"), "{found:?}");
}

/// A file played backwards decodes as reverse frames in descending timecode.
#[test]
fn reverse_playback_decodes_descending_timecode() {
    let directory = directory("reverse");
    let forward = format!("{directory}/forward.wav");
    let backward = format!("{directory}/backward.wav");
    let mut session = session();
    encode(&mut session, &forward, "01:00:00:00", "30", 30);
    let bytes = std::fs::read(&forward).expect("the code is there");
    let sound = craftkit_wav::read(&bytes, &craftkit_wav::Limits::default()).expect("the code reads");
    let mut reversed = sound.samples.clone();
    reversed.reverse();
    let bytes = craftkit_wav::write(sound.channels, sound.rate, &reversed);
    std::fs::write(&backward, bytes).expect("the reversed code is written");
    let answer = decode(&mut session, &backward, json!({ "rate": "30" }));
    assert_eq!(answer["directions"], json!(["reverse"]), "the frames are read backwards");
    let found = labels(&answer);
    assert!(found.len() > 20, "{found:?}");
    assert!(found[0] > found[found.len() - 1], "descending timecode: {found:?}");
    assert!(answer["frames_seen"].as_u64().unwrap_or(0) > 20);
}

/// A slowed signal decodes with the speed hint.
#[test]
fn half_speed_needs_the_speed_hint() {
    let directory = directory("half");
    let normal = format!("{directory}/normal.wav");
    let slowed = format!("{directory}/slowed.wav");
    let mut session = session();
    encode(&mut session, &normal, "01:00:00:00", "30", 30);
    let bytes = std::fs::read(&normal).expect("the code is there");
    let sound = craftkit_wav::read(&bytes, &craftkit_wav::Limits::default()).expect("the code reads");
    let stretched: Vec<f32> = sound.samples.iter().flat_map(|&sample| [sample, sample]).collect();
    let bytes = craftkit_wav::write(sound.channels, sound.rate, &stretched);
    std::fs::write(&slowed, bytes).expect("the slowed code is written");
    let answer = decode(&mut session, &slowed, json!({ "rate": "30", "speed": 0.5 }));
    assert!(
        answer["frames_seen"].as_u64().unwrap_or(0) > 20,
        "half speed decodes with the hint: {}",
        answer["frames_seen"]
    );
    assert_eq!(answer["speed"], json!(0.5));
}

/// Without a rate the decoder finds the rate from the signal, and a frame
/// limit truncates the list without hiding how many were seen.
#[test]
fn the_rate_is_found_without_a_hint_and_the_list_is_capped() {
    let directory = directory("auto");
    let path = format!("{directory}/auto.wav");
    let mut session = session();
    encode(&mut session, &path, "01:00:00:00", "25", 25);
    let answer = decode(&mut session, &path, json!({ "max_frames": 5 }));
    assert_eq!(answer["rate"], json!("25"), "the rate is found from the signal");
    assert_eq!(answer["truncated"], json!(true), "the list is cut at the cap");
    assert_eq!(answer["frames"].as_array().map(|frames| frames.len()), Some(5));
    assert!(answer["frames_seen"].as_u64().unwrap_or(0) > 5);
}

/// A timecode says the frame it is: a frame past the rate's count, a dropped
/// label, an unsupported rate and an out-of-range level are refused.
#[test]
fn the_timecode_and_its_bounds_are_checked() {
    let directory = directory("checks");
    let path = format!("{directory}/checks.wav");
    let mut session = session();
    for (params, reason) in [
        (
            json!({ "path": path, "timecode": "01:00:00:30", "rate": "30", "frames": 1 }),
            "frames are from 0 to 29",
        ),
        (
            json!({ "path": path, "timecode": "00:01:00;00", "rate": "29.97 Drop", "frames": 1 }),
            "dropped label",
        ),
        (
            json!({ "path": path, "timecode": "01:00:00:00", "rate": "50", "frames": 1 }),
            "LTC does not support",
        ),
        (
            json!({ "path": path, "timecode": "01:00:00:00", "rate": "24", "frames": 1, "level_db": 5.0 }),
            "not one",
        ),
        (
            json!({ "path": path, "timecode": "01:00:00:00", "rate": "24", "frames": 0 }),
            "whole number from 1",
        ),
        (
            json!({ "path": path, "timecode": "01:00:00:00", "rate": "24", "frames": 1, "sample_rate": 100 }),
            "whole number from 8000",
        ),
        (json!({ "path": path, "timecode": "not a timecode", "rate": "24", "frames": 1 }), "not a timecode"),
        (json!({ "path": path, "timecode": "-01:00:00:00", "rate": "24", "frames": 1 }), "not negative"),
        (
            json!({ "path": path, "timecode": "24:00:00:00", "rate": "24", "frames": 1 }),
            "not a timecode at 24 fps",
        ),
        (
            json!({ "path": path, "timecode": "01:00:00:00", "rate": "4", "frames": 1 }),
            "LTC does not support",
        ),
    ] {
        let refused = session.execute("sound.ltc.encode", &params);
        let message = match refused {
            Ok(_) => panic!("{params} is refused"),
            Err(error) => error.to_string(),
        };
        assert!(message.contains(reason), "{params}: {message}");
    }
}

/// A missing or unreadable file, an out-of-range channel, speed or cap, and
/// a silent file are refused or read as no frames.
#[test]
fn what_cannot_be_decoded_is_refused() {
    let directory = directory("refused");
    let path = format!("{directory}/good.wav");
    let mut session = session();
    encode(&mut session, &path, "01:00:00:00", "30", 30);
    for (params, reason) in [
        (json!({ "path": format!("{directory}/missing.wav") }), "No such file"),
        (json!({ "path": path, "rate": "30", "channel": 1 }), "outside the file's 1 channels"),
        (json!({ "path": path, "rate": "30", "speed": 0.1 }), "from 0.25 to 4"),
        (json!({ "path": path, "rate": "30", "speed": 5.0 }), "from 0.25 to 4"),
        (json!({ "path": path, "rate": "30", "max_frames": 0 }), "whole number from 1"),
        (json!({ "path": path, "rate": "60" }), "LTC does not support"),
    ] {
        let refused = session.execute("sound.ltc.decode", &params);
        let message = match refused {
            Ok(_) => panic!("{params} is refused"),
            Err(error) => error.to_string(),
        };
        assert!(message.contains(reason), "{params}: {message}");
    }
    let not_wav = format!("{directory}/text.wav");
    std::fs::write(&not_wav, b"this is not a wav file").expect("the text is written");
    let refused = session
        .execute("sound.ltc.decode", &json!({ "path": not_wav, "rate": "30" }))
        .expect_err("a file that is not a WAV is refused");
    assert!(refused.to_string().contains("not"), "{refused}");
    let silent = format!("{directory}/silent.wav");
    std::fs::write(&silent, craftkit_wav::write(1, 48_000, &[0.0_f32; 4_800]))
        .expect("the silence is written");
    let answer = decode(&mut session, &silent, json!({ "rate": "30" }));
    assert_eq!(answer["frames_seen"], json!(0), "silence has no frames");
    assert_eq!(answer["locked"], json!(false));
}
