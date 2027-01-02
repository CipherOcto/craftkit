//! **Room tone**: setting a window of a source as the session's tone, reading
//! and clearing it, and filling the gaps of a range with crossfaded clips of
//! it.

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

/// Add a source of that many frames and give its id.
fn a_source(session: &mut Session, name: &str, frames: i64) -> u64 {
    let made = session
        .execute(
            "sound.source.add",
            &json!({ "path": format!("/tmp/craftkit-roomtone-{name}.wav"), "channels": 1, "frames": frames }),
        )
        .expect("the source is added");
    made.data["id"].as_u64().expect("the source has an id")
}

/// Add an audio track and give its id.
fn an_audio_track(session: &mut Session, name: &str) -> u64 {
    let made = session
        .execute("sound.track.add", &json!({ "name": name, "track_kind": "audio" }))
        .expect("the track is added");
    made.data["id"].as_u64().expect("the track has an id")
}

/// Add a clip on the track playing the source, and give its id.
fn a_clip(session: &mut Session, track: u64, source: u64, start: i64, length: i64) -> u64 {
    let made = session
        .execute(
            "sound.clip.add",
            &json!({ "track": track, "source": source, "start": start, "length": length }),
        )
        .expect("the clip is added");
    made.data["id"].as_u64().expect("the clip has an id")
}

/// The clips named Room Tone in the document, as `(start, length, fade_in, fade_out)`.
fn fill_clips(session: &Session) -> Vec<(i64, i64, i64, i64)> {
    session
        .document()
        .walk()
        .filter(|node| node.kind == "sound.clip" && node.name == "Room Tone")
        .map(|node| {
            (
                node.data["start"].as_i64().unwrap_or(0),
                node.data["length"].as_i64().unwrap_or(0),
                node.data["fade_in"]["len"].as_i64().unwrap_or(0),
                node.data["fade_out"]["len"].as_i64().unwrap_or(0),
            )
        })
        .collect()
}

/// A tone is set from a clip, read back, cleared, and can be undone.
#[test]
fn setting_reading_and_clearing_the_room_tone() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "take", 48_000);
    let clip = a_clip(&mut session, track, source, 0, 48_000);
    let set = session.execute("sound.room.tone.set", &json!({ "clip": clip })).expect("the tone is set");
    assert_eq!(set.data["source"], json!(source));
    assert_eq!(set.data["offset"], json!(0));
    assert_eq!(set.data["length"], json!(48_000));
    assert_eq!(set.data["gain_db"], json!(0.0));
    assert_eq!(
        set.data["source_name"],
        json!("/tmp/craftkit-roomtone-take.wav"),
        "the answer names the source it plays"
    );
    let read = session.execute("sound.room.tone.read", &json!({})).expect("the tone is read");
    assert_eq!(read.data["tone"]["source"], json!(source));
    assert_eq!(read.data["tone"]["length"], json!(48_000), "the tone reads back as it was set");
    let cleared = session.execute("sound.room.tone.clear", &json!({})).expect("the tone is cleared");
    assert_eq!(cleared.data["cleared"], json!(true));
    let read = session.execute("sound.room.tone.read", &json!({})).expect("the tone is read again");
    assert!(read.data["tone"].is_null(), "there is no tone after the clear: {}", read.data);
    let again = session.execute("sound.room.tone.clear", &json!({})).expect("clearing again is a no-op");
    assert_eq!(again.data["cleared"], json!(false));
    assert!(!again.changed, "clearing without a tone changes nothing");
    session.undo().expect("the first clear is undone");
    let read = session.execute("sound.room.tone.read", &json!({})).expect("the tone is read after undo");
    assert_eq!(read.data["tone"]["length"], json!(48_000), "undo brings the tone back");
}

/// A clip longer than its source is cut to the source's frames.
#[test]
fn setting_cuts_the_window_to_the_sources_frames() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "short", 48_000);
    let clip = a_clip(&mut session, track, source, 0, 96_000);
    let set = session.execute("sound.room.tone.set", &json!({ "clip": clip })).expect("the tone is set");
    assert_eq!(set.data["length"], json!(48_000), "the window stops at the source's last frame");
}

/// A clip that cannot be a room tone is refused, and so is a missing one.
#[test]
fn setting_refuses_what_cannot_be_a_room_tone() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "take", 48_000);
    let short = a_clip(&mut session, track, source, 0, 1_000);
    let without_source = session
        .execute("sound.clip.add", &json!({ "track": track, "start": 0, "length": 48_000 }))
        .expect("a clip with no source is added");
    let without_source = without_source.data["id"].as_u64().expect("the clip has an id");
    let stretched = session
        .execute(
            "sound.clip.add",
            &json!({ "track": track, "start": 0, "length": 48_000, "source": source, "stretch": 2.0 }),
        )
        .expect("a stretched clip is added");
    let stretched = stretched.data["id"].as_u64().expect("the clip has an id");
    let midi = session
        .execute("sound.clip.midi.add", &json!({ "track": track, "start": 0 }))
        .expect("a MIDI clip is added");
    let midi = midi.data["id"].as_u64().expect("the clip has an id");
    for (clip, reason) in [
        (short, "at least 0.1 s"),
        (without_source, "not a clip of sound"),
        (stretched, "time-stretched; render it first"),
        (midi, "holds notes and no sound"),
    ] {
        let refused = session
            .execute("sound.room.tone.set", &json!({ "clip": clip }))
            .expect_err("this clip cannot be a room tone");
        assert!(refused.to_string().contains(reason), "clip {clip}: {refused}");
    }
    let missing = session
        .execute("sound.room.tone.set", &json!({ "clip": 999_999 }))
        .expect_err("a missing clip is refused");
    assert!(missing.to_string().contains("there is no node"), "{missing}");
    let read = session.execute("sound.room.tone.read", &json!({})).expect("the tone is read");
    assert!(read.data["tone"].is_null(), "no refused set left a tone behind");
}

/// A fill puts crossfaded tone clips in every gap of the range and nowhere
/// else, and undo takes the whole fill away.
#[test]
fn fill_puts_crossfaded_tone_clips_in_every_gap_and_nowhere_else() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "take", 48_000);
    let rate = 48_000_i64;
    let tone_clip = a_clip(&mut session, track, source, 0, rate);
    let _speech = a_clip(&mut session, track, source, 3 * rate, rate);
    session.execute("sound.room.tone.set", &json!({ "clip": tone_clip })).expect("the tone is set");
    let filled = session
        .execute("sound.room.tone.fill", &json!({ "start": 0, "end": 6 * rate }))
        .expect("the gaps are filled");
    assert_eq!(filled.data["gaps"], json!(2));
    assert_eq!(filled.data["clips"], json!(6));
    let fills = fill_clips(&session);
    assert_eq!(fills.len(), 6, "three tiles in each of two gaps: {fills:?}");
    for gap in [(rate, 3 * rate), (4 * rate, 6 * rate)] {
        let mut in_gap: Vec<(i64, i64, i64, i64)> =
            fills.iter().copied().filter(|clip| clip.0 >= gap.0 && clip.0 < gap.1).collect();
        in_gap.sort_by_key(|clip| clip.0);
        assert_eq!(in_gap.len(), 3, "a 2 s gap of a 1 s tone with 10 ms overlaps is three tiles");
        assert_eq!(in_gap.first().map(|clip| clip.0), Some(gap.0), "the fill starts at the gap's edge");
        assert_eq!(in_gap.last().map(|clip| clip.0 + clip.1), Some(gap.1), "the fill ends at the gap's edge");
        let fade = rate / 100;
        for pair in in_gap.windows(2) {
            assert_eq!(pair[0].0 + pair[0].1 - pair[1].0, fade, "neighbours overlap by the crossfade");
            assert_eq!((pair[0].3, pair[1].2), (fade, fade), "the crossfade is on both sides");
        }
        let edge = rate / 500;
        assert_eq!(in_gap[0].2, edge, "a short de-click fade at the gap's edge");
        assert_eq!(in_gap[2].3, edge, "and at the far edge");
        for clip in &in_gap {
            assert!(clip.1 <= rate, "no tile reads past the tone");
        }
    }
    // A fill clip plays the tone's source: the relation goes with it.
    let fill_node = session
        .document()
        .walk()
        .find(|node| node.kind == "sound.clip" && node.name == "Room Tone")
        .map(|node| node.id)
        .expect("a fill clip is there");
    assert!(
        session
            .document()
            .relations
            .iter()
            .any(|relation| relation.from == fill_node && relation.to == source && relation.kind == "source"),
        "the fill clip points at the source it plays"
    );
    // Nothing covers the speech clip.
    for clip in &fills {
        assert!(
            clip.0 + clip.1 <= 3 * rate || clip.0 >= 4 * rate,
            "a fill clip covers the speech clip: {clip:?}"
        );
    }
    session.undo().expect("the fill is undone");
    assert_eq!(fill_clips(&session).len(), 0, "one undo takes the whole fill away");
    assert_eq!(session.document().walk().filter(|node| node.kind == "sound.clip").count(), 2);
}

/// A fill skips gaps shorter than the minimum, and a range with no long gap
/// is refused; a short gap fills with fades that fit it.
#[test]
fn fill_skips_short_gaps_and_fills_what_is_left() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "take", 48_000);
    let rate = 48_000_i64;
    let tone_clip = a_clip(&mut session, track, source, 0, rate);
    let _later = a_clip(&mut session, track, source, rate + 100, rate);
    session.execute("sound.room.tone.set", &json!({ "clip": tone_clip })).expect("the tone is set");
    let refused = session
        .execute("sound.room.tone.fill", &json!({ "start": 0, "end": 2 * rate + 100, "min_gap_ms": 5 }))
        .expect_err("the 100-sample gap is under 5 ms");
    assert!(refused.to_string().contains("no empty space"), "{refused}");
    let filled = session
        .execute("sound.room.tone.fill", &json!({ "start": 0, "end": 2 * rate + 100 }))
        .expect("the short gap is filled");
    assert_eq!((filled.data["gaps"].as_u64(), filled.data["clips"].as_u64()), (Some(1), Some(1)));
    let fills = fill_clips(&session);
    assert_eq!(fills.len(), 1);
    let (start, length, fade_in, fade_out) = fills[0];
    assert_eq!((start, length), (rate, 100), "the fill covers the 100-sample gap");
    assert_eq!((fade_in, fade_out), (50, 50), "the fades fit the short gap");
}

/// A fill that would make too many clips changes nothing.
#[test]
fn a_fill_too_big_changes_nothing() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "tiny", 4_800);
    let tone_clip = a_clip(&mut session, track, source, 0, 4_800);
    session.execute("sound.room.tone.set", &json!({ "clip": tone_clip })).expect("the tone is set");
    let before = session.document().walk().filter(|node| node.kind == "sound.clip").count();
    let refused = session
        .execute("sound.room.tone.fill", &json!({ "start": 0, "end": 48_000_i64 * 4 * 3600 }))
        .expect_err("four hours of 100 ms tiles is too many clips");
    assert!(refused.to_string().contains("more than 20000"), "{refused}");
    assert_eq!(
        session.document().walk().filter(|node| node.kind == "sound.clip").count(),
        before,
        "nothing was written"
    );
    assert_eq!(fill_clips(&session).len(), 0);
}

/// A fill ignores tracks that are not audio and needs a tone to fill with.
#[test]
fn fill_ignores_non_audio_tracks_and_needs_a_tone() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "take", 48_000);
    let rate = 48_000_i64;
    let tone_clip = a_clip(&mut session, track, source, 0, rate);
    let before_tone = session
        .execute("sound.room.tone.fill", &json!({ "start": 0, "end": rate }))
        .expect_err("there is no tone to fill with");
    assert!(before_tone.to_string().contains("set a room tone first"), "{before_tone}");
    session.execute("sound.room.tone.set", &json!({ "clip": tone_clip })).expect("the tone is set");
    let aux = session
        .execute("sound.track.add", &json!({ "name": "Reverb", "track_kind": "aux" }))
        .expect("an aux track is added");
    let aux = aux.data["id"].as_u64().expect("the aux track has an id");
    let filled = session
        .execute("sound.room.tone.fill", &json!({ "tracks": [track, aux], "start": 0, "end": 2 * rate }))
        .expect("the audio track's gap is filled");
    assert_eq!(
        (filled.data["gaps"].as_u64(), filled.data["clips"].as_u64()),
        (Some(1), Some(1)),
        "the aux track is not filled"
    );
}

/// Malformed fill requests are refused and write nothing.
#[test]
fn malformed_fill_requests_are_refused() {
    let mut session = session();
    let track = an_audio_track(&mut session, "Narration");
    let source = a_source(&mut session, "take", 48_000);
    let rate = 48_000_i64;
    let tone_clip = a_clip(&mut session, track, source, 0, rate);
    session.execute("sound.room.tone.set", &json!({ "clip": tone_clip })).expect("the tone is set");
    for params in [
        json!({ "start": 100, "end": 100 }),
        json!({ "start": -1, "end": 100 }),
        json!({ "start": 0, "end": 2 * rate, "fade_ms": 20_000 }),
        json!({ "start": 0, "end": 2 * rate, "edge_fade_ms": -1 }),
        json!({ "start": 0, "end": 2 * rate, "tracks": "0" }),
        json!({ "start": 0, "end": 2 * rate, "tracks": [999_999] }),
    ] {
        let refused = session.execute("sound.room.tone.fill", &params);
        assert!(refused.is_err(), "{params} is refused");
    }
    assert_eq!(fill_clips(&session).len(), 0, "and nothing was written");
}
