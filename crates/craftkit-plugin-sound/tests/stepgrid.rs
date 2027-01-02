//! **Step grid**: turning a step of one pitch on or off on a MIDI clip, and
//! reading the grid back.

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

/// A MIDI clip on a new track, at a start in samples and a length in samples
/// (a bar of 4/4 at 120 bpm when left out).
fn a_clip(session: &mut Session, name: &str, start: i64, length: Option<i64>) -> u64 {
    session.execute("sound.track.add", &json!({ "name": name })).expect("the track is added");
    let track = session.document().node_by_name(name).expect("the track is there").id;
    let mut params = json!({ "track": track, "start": start });
    if let Some(length) = length {
        params["length"] = json!(length);
    }
    let made = session.execute("sound.clip.midi.add", &params).expect("the clip is made");
    made.data["id"].as_u64().expect("the clip has an id")
}

/// Add a note to a clip, on channel 0 unless a channel is given.
fn add_note(session: &mut Session, clip: u64, pitch: u8, start: i64, length: i64, velocity: u8, channel: u8) {
    session
        .execute(
            "sound.clip.midi.note.add",
            &json!({
                "clip": clip,
                "pitch": pitch,
                "start": start,
                "length": length,
                "velocity": velocity,
                "channel": channel,
            }),
        )
        .expect("the note is added");
}

/// The clip's notes as `(pitch, velocity, start, length)`.
fn notes_of(session: &Session, clip: u64) -> Vec<(u8, u8, i64, i64)> {
    let node = session.document().node(clip).expect("the clip is there");
    node.data["midi"]["notes"]
        .as_array()
        .map(|notes| {
            notes
                .iter()
                .map(|note| {
                    (
                        note["pitch"].as_u64().unwrap_or(0) as u8,
                        note["velocity"].as_u64().unwrap_or(0) as u8,
                        note["start"].as_i64().unwrap_or(0),
                        note["length"].as_i64().unwrap_or(0),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The clip's length in samples.
fn length_of(session: &Session, clip: u64) -> i64 {
    session.document().node(clip).and_then(|node| node.data["length"].as_i64()).unwrap_or(0)
}

/// Read the step grid, with the extra parameters given.
fn grid_of(session: &mut Session, clip: u64, grid: Option<&str>) -> Value {
    let mut params = json!({ "clip": clip });
    if let Some(grid) = grid {
        params["grid"] = json!(grid);
    }
    session.execute("sound.clip.midi.step.grid", &params).expect("the grid is read").data
}

/// Turn a step on or off.
fn set_step(
    session: &mut Session,
    clip: u64,
    pitch: u8,
    step: i64,
    on: bool,
    velocity: Option<u8>,
    grid: Option<&str>,
) -> Value {
    let mut params = json!({ "clip": clip, "pitch": pitch, "step": step, "on": on });
    if let Some(velocity) = velocity {
        params["velocity"] = json!(velocity);
    }
    if let Some(grid) = grid {
        params["grid"] = json!(grid);
    }
    session.execute("sound.clip.midi.step.set", &params).expect("the step is set").data
}

/// The steps of a pitch in a grid read, as `(step, velocity)`.
fn row_of(grid: &Value, pitch: u8) -> Vec<(i64, u8)> {
    grid["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["pitch"].as_u64() == Some(u64::from(pitch))))
        .and_then(|row| row["steps"].as_array())
        .map(|steps| {
            steps
                .iter()
                .map(|step| {
                    (step["step"].as_i64().unwrap_or(-1), step["velocity"].as_u64().unwrap_or(0) as u8)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A step is turned on and the grid reads it back, with a default velocity,
/// a given velocity and an off that removes it.
#[test]
fn a_step_is_turned_on_and_the_grid_reads_it_back() {
    let mut session = session();
    let clip = a_clip(&mut session, "Drums", 0, None);
    let empty = grid_of(&mut session, clip, None);
    assert_eq!(empty["grid"], json!("1/16"));
    assert_eq!(empty["steps"], json!(16), "a bar of 4/4 has sixteen sixteenths");
    assert_eq!(empty["origin_ticks"], json!(0));
    assert_eq!(empty["bar_step"], json!(0));
    assert_eq!(empty["rows"], json!([]));

    let on = set_step(&mut session, clip, 60, 0, true, None, None);
    assert_eq!(on["on"], json!(true));
    assert_eq!(on["step"], json!(0));
    assert_eq!(on["pitch"], json!(60));
    assert_eq!(on["added"], json!(1));
    assert_eq!(on["removed"], json!(0));
    assert_eq!(on["updated"], json!(0));
    assert_eq!(on["notes"], json!(1));
    assert_eq!(on["changed"], json!(true));
    assert_eq!(notes_of(&session, clip), vec![(60, 100, 0, 240)], "one sixteenth long");

    let grid = grid_of(&mut session, clip, None);
    assert_eq!(row_of(&grid, 60), vec![(0, 100)]);

    let fifth = set_step(&mut session, clip, 60, 5, true, Some(90), None);
    assert_eq!(fifth["added"], json!(1));
    assert_eq!(fifth["changed"], json!(true));
    assert!(notes_of(&session, clip).contains(&(60, 90, 1_200, 240)), "step 5 starts at 5 * 240 ticks");
    assert_eq!(row_of(&grid_of(&mut session, clip, None), 60), vec![(0, 100), (5, 90)]);

    // A step already on changes only its velocity, when a new one is given.
    let same = set_step(&mut session, clip, 60, 0, true, None, None);
    assert_eq!(same["added"], json!(0));
    assert_eq!(same["removed"], json!(0));
    assert_eq!(same["updated"], json!(0));
    assert_eq!(same["changed"], json!(false), "nothing changed");
    let louder = set_step(&mut session, clip, 60, 0, true, Some(80), None);
    assert_eq!(louder["updated"], json!(1));
    assert_eq!(louder["added"], json!(0));
    assert_eq!(louder["changed"], json!(true));
    assert_eq!(notes_of(&session, clip), vec![(60, 80, 0, 240), (60, 90, 1_200, 240)]);

    let off = set_step(&mut session, clip, 60, 5, false, None, None);
    assert_eq!(off["removed"], json!(1));
    assert_eq!(off["added"], json!(0));
    assert_eq!(off["notes"], json!(1));
    assert_eq!(off["changed"], json!(true));
    assert_eq!(notes_of(&session, clip), vec![(60, 80, 0, 240)]);
    assert_eq!(row_of(&grid_of(&mut session, clip, None), 60), vec![(0, 80)]);
}

/// The steps are counted from the bar, so a clip that starts off the grid
/// puts step 0 before its head, trims that step's note to the clip and lets
/// a note in the last step make the clip longer.
#[test]
fn a_step_grid_counts_from_the_bar_not_from_the_clip_head() {
    let mut session = session();
    // 48 000 samples a second at 120 bpm: a quarter is 24 000 samples and
    // 960 ticks, so a tick is 25 samples and a sixteenth is 6 000 samples.
    let clip = a_clip(&mut session, "Offbeat", 9_000, None);
    let grid = grid_of(&mut session, clip, None);
    assert_eq!(grid["origin_ticks"], json!(-120), "step 0 starts half a step before the clip");
    assert_eq!(grid["bar_step"], json!(1), "one step into its bar");
    assert_eq!(grid["steps"], json!(17), "the clip covers part of the step before and after a full bar");
    let before = length_of(&session, clip);
    let first = set_step(&mut session, clip, 60, 0, true, Some(100), None);
    assert_eq!(first["added"], json!(1));
    assert!(
        notes_of(&session, clip).contains(&(60, 100, 0, 120)),
        "the step before the head is trimmed to the clip: {:?}",
        notes_of(&session, clip)
    );
    let last = set_step(&mut session, clip, 61, 16, true, Some(100), None);
    assert_eq!(last["added"], json!(1));
    assert!(
        notes_of(&session, clip).contains(&(61, 100, 3_720, 240)),
        "the last step starts 120 ticks before the bar ends"
    );
    assert!(
        length_of(&session, clip) > before,
        "a note past the end makes the clip longer: {} -> {}",
        before,
        length_of(&session, clip)
    );
    let grid = grid_of(&mut session, clip, None);
    assert_eq!(row_of(&grid, 60), vec![(0, 100)]);
    assert_eq!(row_of(&grid, 61), vec![(16, 100)]);
}

/// A note belongs to the step whose start is nearest, the earlier of two
/// equally near, and a cleared step takes its notes of every channel.
#[test]
fn a_note_belongs_to_its_nearest_step_and_off_clears_every_channel() {
    let mut session = session();
    let clip = a_clip(&mut session, "Hats", 0, None);
    // Step 0 is tick 0 and step 1 is tick 240: tick 121 is nearer step 1.
    add_note(&mut session, clip, 42, 0, 60, 50, 3);
    add_note(&mut session, clip, 42, 121, 60, 70, 4);
    let grid = grid_of(&mut session, clip, None);
    assert_eq!(row_of(&grid, 42), vec![(0, 50), (1, 70)]);
    // A note at the start of step 1 is in step 1, and cleared from both
    // channels it is on.
    add_note(&mut session, clip, 42, 240, 30, 80, 0);
    let off = set_step(&mut session, clip, 42, 1, false, None, None);
    assert_eq!(off["removed"], json!(2), "both channels of step 1 go");
    assert_eq!(notes_of(&session, clip), vec![(42, 50, 0, 60)], "step 0 is left alone");
}

/// A step grid on a 3/4 bar has three quarter-note steps, and another grid
/// value counts its steps by its own length.
#[test]
fn a_three_four_bar_has_its_own_steps() {
    let mut session = session();
    session
        .execute("sound.meter.set", &json!({ "tick": 0, "numerator": 3, "denominator": 4 }))
        .expect("the meter is set");
    let clip = a_clip(&mut session, "Waltz", 0, None);
    let grid = grid_of(&mut session, clip, Some("1/4"));
    assert_eq!(grid["grid"], json!("1/4"));
    assert_eq!(grid["steps"], json!(3), "three quarter notes in a 3/4 bar");
    assert_eq!(grid["origin_ticks"], json!(0));
    let on = set_step(&mut session, clip, 60, 2, true, Some(100), Some("1/4"));
    assert_eq!(on["added"], json!(1));
    assert!(notes_of(&session, clip).contains(&(60, 100, 1_920, 960)), "the third quarter starts at 1920");
    // The eighth-note grid has six steps in the same bar.
    let eighths = grid_of(&mut session, clip, Some("1/8"));
    assert_eq!(eighths["steps"], json!(6));
    assert_eq!(row_of(&eighths, 60), vec![(4, 100)], "the third quarter is the fifth eighth");
}

/// A clip too short for half a step is refused, and one that holds exactly
/// half a step has one step.
#[test]
fn a_clip_too_short_for_a_step_is_refused() {
    let mut session = session();
    let too_short = a_clip(&mut session, "Blip", 0, Some(2_000));
    let refused = session.execute("sound.clip.midi.step.grid", &json!({ "clip": too_short }));
    let message = match refused {
        Ok(_) => panic!("a clip shorter than half a step is refused"),
        Err(error) => error.to_string(),
    };
    assert!(message.contains("too short"), "{message}");
    let half = a_clip(&mut session, "Half", 0, Some(3_000));
    let grid = grid_of(&mut session, half, None);
    assert_eq!(grid["steps"], json!(1), "half a step is one step");
    assert_eq!(grid["origin_ticks"], json!(0));
}

/// A pitch, step, velocity, grid or clip that is not valid is refused and
/// changes nothing.
#[test]
fn what_cannot_be_a_step_is_refused() {
    let mut session = session();
    let clip = a_clip(&mut session, "Drums", 0, None);
    let track = session.document().node_by_name("Drums").expect("the track is there").id;
    session.execute("sound.track.add", &json!({ "name": "Plain" })).expect("the track is added");
    let plain_track = session.document().node_by_name("Plain").expect("the track is there").id;
    let plain = session
        .execute("sound.clip.add", &json!({ "track": plain_track, "start": 0, "length": 96_000 }))
        .expect("a sound clip is added")
        .data["id"]
        .as_u64()
        .expect("the clip has an id");
    for (params, reason) in [
        (json!({ "clip": clip, "pitch": 128, "step": 0, "on": true }), "the pitch"),
        (json!({ "clip": clip, "pitch": -1, "step": 0, "on": true }), "the pitch"),
        (json!({ "clip": clip, "pitch": 60, "step": 16, "on": true }), "the step"),
        (json!({ "clip": clip, "pitch": 60, "step": -1, "on": true }), "the step"),
        (json!({ "clip": clip, "pitch": 60, "step": 0, "on": true, "velocity": 0 }), "the velocity"),
        (json!({ "clip": clip, "pitch": 60, "step": 0, "on": true, "velocity": 128 }), "the velocity"),
        (json!({ "clip": clip, "pitch": 60, "step": 0, "on": true, "grid": "1/5" }), "`grid` must be"),
        (json!({ "clip": clip, "pitch": 60, "step": 0, "on": true, "grid": "bar" }), "`grid` must be"),
        (json!({ "clip": plain, "pitch": 60, "step": 0, "on": true }), "holds no notes"),
        (json!({ "clip": track, "pitch": 60, "step": 0, "on": true }), "not a clip"),
        (json!({ "clip": 999_999, "pitch": 60, "step": 0, "on": true }), "there is no node"),
    ] {
        let refused = session.execute("sound.clip.midi.step.set", &params);
        let message = match refused {
            Ok(_) => panic!("{params} is refused"),
            Err(error) => error.to_string(),
        };
        assert!(message.contains(reason), "{params}: {message}");
    }
    for (params, reason) in [
        (json!({ "clip": plain }), "holds no notes"),
        (json!({ "clip": clip, "grid": "1/3" }), "`grid` must be"),
        (json!({ "clip": 999_999 }), "there is no node"),
    ] {
        let refused = session.execute("sound.clip.midi.step.grid", &params);
        let message = match refused {
            Ok(_) => panic!("{params} is refused"),
            Err(error) => error.to_string(),
        };
        assert!(message.contains(reason), "{params}: {message}");
    }
    assert!(notes_of(&session, clip).is_empty(), "no refused call wrote a note");
}

/// A step call that changes nothing leaves no undo step and keeps the redo
/// history.
#[test]
fn a_write_that_changes_nothing_keeps_the_redo_history() {
    let mut session = session();
    let clip = a_clip(&mut session, "Drums", 0, None);
    set_step(&mut session, clip, 60, 0, true, None, None);
    add_note(&mut session, clip, 65, 500, 100, 100, 0);
    session.undo().expect("the second note is undone");
    assert_eq!(notes_of(&session, clip).len(), 1);
    let same = set_step(&mut session, clip, 60, 0, true, None, None);
    assert_eq!(same["changed"], json!(false));
    session.redo(None).expect("the second note is redone");
    assert_eq!(notes_of(&session, clip).len(), 2, "the redo history was not dropped");
}
