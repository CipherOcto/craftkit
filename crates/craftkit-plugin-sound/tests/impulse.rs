//! **Impulse responses and convolution**: loading a response into the IR
//! Reverb insert, clearing it, listing and stepping through a folder of
//! responses, and convolving a clip's sound with one.

use std::path::Path;

use craftkit_plugin_sound::{MAX_IMPULSE_SECONDS, MAX_LOOKED_AT};
use craftkit_sdk::serde_json::{Value, json};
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
    craftkit_scratch::dir(&format!("craftkit-impulse-{name}"))
        .expect("the directory is made")
        .to_string_lossy()
        .to_string()
}

/// Write `channels` as a WAV at `rate`.
fn wav(path: &Path, rate: u32, channels: Vec<Vec<f32>>) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("the folder is made");
    }
    let count = channels.len();
    let frames = channels.first().map(Vec::len).unwrap_or(0);
    let mut samples = Vec::with_capacity(frames * count);
    for frame in 0..frames {
        for channel in &channels {
            samples.push(channel.get(frame).copied().unwrap_or(0.0));
        }
    }
    let bytes = craftkit_wav::write(u16::try_from(count).unwrap_or(1), rate, &samples);
    std::fs::write(path, bytes).expect("the WAV is written");
}

/// `len` samples of silence with a click of `level` at `at`.
fn click(len: usize, at: usize, level: f32) -> Vec<f32> {
    let mut out = vec![0.0_f32; len];
    if let Some(slot) = out.get_mut(at) {
        *slot = level;
    }
    out
}

/// A track with an insert of `plugin` on it.
fn a_track_with_insert(session: &mut Session, name: &str, plugin: &str) -> (u64, u64) {
    let track = session
        .execute("sound.track.add", &json!({ "name": name, "track_kind": "audio" }))
        .expect("the track is added");
    let track = track.data["id"].as_u64().expect("the track has an id");
    let made = session
        .execute("sound.insert.add", &json!({ "track": track, "plugin": plugin }))
        .expect("the insert is added");
    (track, made.data["id"].as_u64().expect("the insert has an id"))
}

/// A source node at `path`.
fn a_source(session: &mut Session, path: &str, channels: u32, frames: i64) -> u64 {
    let made = session
        .execute("sound.source.add", &json!({ "path": path, "channels": channels, "frames": frames }))
        .expect("the source is added");
    made.data["id"].as_u64().expect("the source has an id")
}

/// Load a response into the insert and give the answer.
fn load(session: &mut Session, insert: u64, path: &str) -> Value {
    session
        .execute("sound.insert.impulse.load", &json!({ "insert": insert, "path": path }))
        .expect("the response loads")
        .data
}

/// The source the insert plays, if any.
fn response_of(session: &Session, insert: u64) -> Option<u64> {
    session.document().relations_from(insert, Some("impulse")).first().map(|relation| relation.to)
}

/// The loudest frame and its level in a mono WAV at `path`.
fn loudest(path: &str) -> (usize, f32) {
    let bytes = std::fs::read(path).expect("the file is read");
    let sound = craftkit_wav::read(&bytes, &craftkit_wav::Limits::default()).expect("the WAV is read");
    sound
        .samples
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap_or((0, 0.0))
}

/// A response is loaded onto the insert, replaced by a newer one, cleared,
/// and undo takes each step back.
#[test]
fn loading_clearing_and_replacing_a_response() {
    let dir = directory("load");
    let mut session = session();
    let (_, insert) = a_track_with_insert(&mut session, "Dialog", "ir_reverb");
    let room = Path::new(&dir).join("room.wav");
    wav(&room, 48_000, vec![click(24_000, 12_000, 0.8)]);
    let loaded = load(&mut session, insert, &room.to_string_lossy());
    assert_eq!(loaded["frames"], json!(24_000));
    assert_eq!(loaded["channels"], json!(1));
    assert_eq!(loaded["sample_rate"], json!(48_000));
    assert_eq!(loaded["name"], json!("room"));
    let source = loaded["source"].as_u64().expect("the answer names the source");
    assert_eq!(response_of(&session, insert), Some(source));
    assert_eq!(
        session.document().node(source).map(|node| node.kind.clone()),
        Some("sound.source".to_string())
    );
    // A newer response replaces it.
    let nearer = Path::new(&dir).join("nearer.wav");
    wav(&nearer, 48_000, vec![click(4_800, 2_400, 1.0)]);
    let replaced = load(&mut session, insert, &nearer.to_string_lossy());
    let second = replaced["source"].as_u64().expect("the second source has an id");
    assert_ne!(second, source);
    assert_eq!(response_of(&session, insert), Some(second), "the insert plays the newer one");
    // Clearing takes the response away, and undo brings it back.
    let cleared = session
        .execute("sound.insert.impulse.clear", &json!({ "insert": insert }))
        .expect("the response clears");
    assert_eq!(cleared.data["cleared"], json!(second));
    assert_eq!(response_of(&session, insert), None);
    session.undo().expect("the clear is undone");
    assert_eq!(response_of(&session, insert), Some(second), "undo brings the response back");
    session.undo().expect("the replace is undone");
    assert_eq!(response_of(&session, insert), Some(source), "and then the one before it");
}

/// What is not a response, and what is not the IR Reverb, is refused and
/// changes nothing.
#[test]
fn what_is_not_a_response_is_refused_and_changes_nothing() {
    let dir = directory("refuse");
    let mut session = session();
    let (track, insert) = a_track_with_insert(&mut session, "Dialog", "ir_reverb");
    let gain = session
        .execute("sound.insert.add", &json!({ "track": track, "plugin": "gain" }))
        .expect("the gain insert is added");
    let gain = gain.data["id"].as_u64().expect("the gain insert has an id");
    let before = session.document().nodes.len();
    let silent = Path::new(&dir).join("silent.wav");
    wav(&silent, 48_000, vec![vec![0.0_f32; 4_800]]);
    let text = Path::new(&dir).join("notes.wav");
    std::fs::write(&text, b"not audio").expect("the text is written");
    let quad = Path::new(&dir).join("quad.wav");
    wav(&quad, 48_000, vec![click(480, 10, 0.5), vec![0.0; 480], vec![0.0; 480], vec![0.0; 480]]);
    let long = Path::new(&dir).join("long.wav");
    let frames = (8_000.0 * (MAX_IMPULSE_SECONDS + 1.0)) as usize;
    wav(&long, 8_000, vec![click(frames, 10, 0.5)]);
    let refuse = |session: &mut Session, params: Value| {
        session.execute("sound.insert.impulse.load", &params).expect_err("the request is refused").to_string()
    };
    let path = |name: &Path| json!({ "insert": insert, "path": name.to_string_lossy() });
    assert!(refuse(&mut session, path(&silent)).contains("silent"));
    assert!(refuse(&mut session, path(&text)).contains("notes.wav"));
    assert!(refuse(&mut session, path(&quad)).contains("4 channels"));
    assert!(refuse(&mut session, path(&long)).contains("longer than"));
    assert!(
        refuse(
            &mut session,
            json!({ "insert": insert, "path": Path::new(&dir).join("missing.wav").to_string_lossy() })
        )
        .contains("missing.wav")
    );
    assert!(refuse(&mut session, json!({ "insert": insert })).contains("path"));
    assert!(refuse(&mut session, json!({ "insert": 999_999, "path": "x.wav" })).contains("no insert"));
    assert!(refuse(&mut session, json!({ "insert": track, "path": "x.wav" })).contains("not an insert"));
    assert!(refuse(&mut session, json!({ "insert": gain, "path": "x.wav" })).contains("not the IR Reverb"));
    assert!(
        session.execute("sound.insert.impulse.clear", &json!({ "insert": gain })).is_err(),
        "the gain insert has no response to clear"
    );
    assert_eq!(session.document().nodes.len(), before, "a refused load adds no node");
    assert_eq!(response_of(&session, insert), None);
    std::fs::remove_dir_all(&dir).ok();
}

/// Clearing an insert that holds no response is a no-op and leaves the
/// redo history as it is.
#[test]
fn clearing_without_a_response_keeps_the_redo_history() {
    let dir = directory("clear-noop");
    let mut session = session();
    let (_, insert) = a_track_with_insert(&mut session, "Dialog", "ir_reverb");
    let ir = Path::new(&dir).join("ir.wav");
    wav(&ir, 48_000, vec![click(4_800, 480, 1.0)]);
    load(&mut session, insert, &ir.to_string_lossy());
    session.undo().expect("the load is undone");
    let cleared = session
        .execute("sound.insert.impulse.clear", &json!({ "insert": insert }))
        .expect("the clear is accepted");
    assert!(cleared.data["cleared"].is_null(), "{}", cleared.data);
    assert!(!cleared.changed, "clearing without a response changes nothing");
    session.redo(None).expect("the load is redone");
    assert!(response_of(&session, insert).is_some(), "the load is redone");
    std::fs::remove_dir_all(&dir).ok();
}

/// A library is listed folder by folder, by name, with hidden files and
/// things that are not audio left out.
#[test]
fn the_library_lists_folders_in_order_and_skips_what_is_not_audio() {
    let dir = directory("library");
    let root = Path::new(&dir);
    for name in [
        "Rooms/hall/IR.wav",
        "Rooms/Attic.wav",
        "Rooms/Cellar/close.wav",
        "Rooms/Cellar/far.wav",
        "Tunnel/48k/IR.wav",
        "Rooms/._Attic.wav",
        "Tunnel/.trash/old.wav",
        "Church.wav",
    ] {
        wav(&root.join(name), 48_000, vec![click(480, 0, 0.5)]);
    }
    std::fs::write(root.join("Rooms/hall/notes.txt"), b"a photo and some notes")
        .expect("the notes are written");
    let looked_at_cap = MAX_LOOKED_AT;
    assert!(looked_at_cap >= 4_096, "a library is looked through at least that far");
    let mut session = session();
    let listed = session
        .execute("sound.insert.impulse.list", &json!({ "folder": dir }))
        .expect("the library is listed");
    let rows: Vec<(Option<&str>, &str)> = listed.data["responses"]
        .as_array()
        .map(|responses| {
            responses
                .iter()
                .map(|r| (r["category"].as_str(), r["name"].as_str().unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        rows,
        [
            (None, "Church"),
            (Some("Rooms"), "Attic"),
            (Some("Rooms"), "Cellar/close"),
            (Some("Rooms"), "Cellar/far"),
            (Some("Rooms"), "hall"),
            (None, "Tunnel"),
        ]
    );
    let missing = session.execute("sound.insert.impulse.list", &json!({ "folder": root.join("none") }));
    assert!(missing.is_err(), "a folder that is not there is refused");
    std::fs::remove_dir_all(&dir).ok();
}

/// Stepping goes through the library in the list's order, passes over
/// what cannot be loaded, and stops at its ends.
#[test]
fn stepping_through_the_library_loads_the_next_and_stops_at_its_ends() {
    let dir = directory("step");
    let root = Path::new(&dir);
    wav(&root.join("A_silent.wav"), 48_000, vec![vec![0.0_f32; 480]]);
    wav(&root.join("B_hall.wav"), 48_000, vec![click(4_800, 480, 0.8)]);
    wav(&root.join("C_room.wav"), 48_000, vec![click(4_800, 960, 0.8)]);
    let mut session = session();
    let (_, insert) = a_track_with_insert(&mut session, "Dialog", "ir_reverb");
    let step = |session: &mut Session, by: Value| {
        session
            .execute("sound.insert.impulse.step", &json!({ "insert": insert, "folder": dir, "by": by }))
            .expect("the step is taken")
            .data
    };
    // From an insert with no response, a step forward starts at the first
    // loadable response and says why it passed the silent one.
    let first = step(&mut session, json!(1));
    assert_eq!(first["name"], json!("B_hall"));
    assert_eq!(first["place"], json!(2));
    assert_eq!(first["of"], json!(3));
    assert!(
        first["skipped"]
            .as_array()
            .map(|list| list.iter().any(|s| s.to_string().contains("silent")))
            .unwrap_or(false),
        "the silent response is named: {}",
        first["skipped"]
    );
    assert_eq!(response_of(&session, insert), first["source"].as_u64());
    let second = step(&mut session, json!(1));
    assert_eq!(second["name"], json!("C_room"));
    assert_eq!(second["place"], json!(3));
    // At the end there is nowhere further to go.
    let beyond = step(&mut session, json!(1));
    assert!(beyond["source"].is_null(), "{}", beyond);
    // A step back goes to the one before.
    let back = step(&mut session, json!(-1));
    assert_eq!(back["name"], json!("B_hall"));
    assert_eq!(back["place"], json!(2));
    let start = step(&mut session, json!(-5));
    assert!(start["source"].is_null(), "the step stops at the start of the library");
    let refused =
        session.execute("sound.insert.impulse.step", &json!({ "insert": insert, "folder": dir, "by": 0 }));
    assert!(refused.is_err(), "a step of zero is refused");
    std::fs::remove_dir_all(&dir).ok();
}

/// A clip convolved with a response is the click a quarter of a second
/// later, at the product of the two levels, written to the file named.
#[test]
fn a_clip_convolved_with_a_response_is_its_click_later() {
    let dir = directory("convolve");
    let root = Path::new(&dir);
    let dry = root.join("dry.wav");
    wav(&dry, 48_000, vec![click(48_000, 1_000, 0.5)]);
    let room = root.join("room.wav");
    wav(&room, 48_000, vec![click(24_000, 12_000, 0.8)]);
    let mut session = session();
    let (track, insert) = a_track_with_insert(&mut session, "Dialog", "ir_reverb");
    let source = a_source(&mut session, &dry.to_string_lossy(), 1, 48_000);
    let clip = session
        .execute("sound.clip.add", &json!({ "track": track, "source": source, "start": 0, "length": 48_000 }))
        .expect("the clip is added");
    let clip = clip.data["id"].as_u64().expect("the clip has an id");
    load(&mut session, insert, &room.to_string_lossy());
    let out = root.join("wet.wav");
    let made = session
        .execute(
            "sound.impulse.convolve",
            &json!({ "clip": clip, "insert": insert, "path": out.to_string_lossy() }),
        )
        .expect("the clip is convolved");
    assert_eq!(made.data["frames"], json!(71_999), "the response answers past the sound");
    assert_eq!(made.data["dry_frames"], json!(48_000));
    assert_eq!(made.data["impulse_frames"], json!(24_000));
    assert_eq!(made.data["channels"], json!(1));
    let (at, level) = loudest(&out.to_string_lossy());
    assert_eq!(at, 13_000, "the click, a quarter of a second later");
    assert!((level - 0.4).abs() < 0.02, "{level}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A response at another rate keeps its timing, and a convolution that
/// cannot be made is refused by name.
#[test]
fn a_response_at_another_rate_keeps_its_timing_and_a_bad_convolve_is_refused() {
    let dir = directory("rate");
    let root = Path::new(&dir);
    let dry = root.join("dry.wav");
    wav(&dry, 48_000, vec![click(48_000, 1_000, 0.5)]);
    let room96 = root.join("room96.wav");
    wav(&room96, 96_000, vec![click(48_000, 24_000, 1.0)]);
    let mut session = session();
    let (track, insert) = a_track_with_insert(&mut session, "Dialog", "ir_reverb");
    let source = a_source(&mut session, &dry.to_string_lossy(), 1, 48_000);
    let clip = session
        .execute("sound.clip.add", &json!({ "track": track, "source": source, "start": 0, "length": 48_000 }))
        .expect("the clip is added");
    let clip = clip.data["id"].as_u64().expect("the clip has an id");
    // No response yet: there is nothing to convolve with.
    let none = session.execute(
        "sound.impulse.convolve",
        &json!({ "clip": clip, "insert": insert, "path": root.join("wet.wav").to_string_lossy() }),
    );
    assert!(none.is_err(), "an insert with no response has nothing to convolve with");
    load(&mut session, insert, &room96.to_string_lossy());
    let out = root.join("wet.wav");
    let made = session
        .execute(
            "sound.impulse.convolve",
            &json!({ "clip": clip, "insert": insert, "path": out.to_string_lossy() }),
        )
        .expect("the clip is convolved");
    assert_eq!(made.data["frames"], json!(71_999), "the resampled response is a quarter of a second long");
    let (at, _) = loudest(&out.to_string_lossy());
    assert!((12_995..=13_005).contains(&at), "{at}");
    // A clip of notes has no sound, an empty path is no file, and a clip
    // that is not there is refused.
    let midi = session
        .execute("sound.clip.midi.add", &json!({ "track": track, "start": 0, "length": 9_600 }))
        .expect("the MIDI clip is added");
    let midi = midi.data["id"].as_u64().expect("the MIDI clip has an id");
    let note_clip = session.execute(
        "sound.impulse.convolve",
        &json!({ "clip": midi, "insert": insert, "path": out.to_string_lossy() }),
    );
    assert!(note_clip.is_err(), "a clip of notes is refused");
    let no_path =
        session.execute("sound.impulse.convolve", &json!({ "clip": clip, "insert": insert, "path": "  " }));
    assert!(no_path.is_err(), "an empty path is refused");
    let missing = session.execute(
        "sound.impulse.convolve",
        &json!({ "clip": 999_999, "insert": insert, "path": out.to_string_lossy() }),
    );
    assert!(missing.is_err(), "a missing clip is refused");
    std::fs::remove_dir_all(&dir).ok();
}
