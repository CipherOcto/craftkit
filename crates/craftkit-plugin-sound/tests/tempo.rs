//! The **tempo curve**: a range of the timeline whose tempo moves from
//! one speed to another, and a point that is not on the timeline is
//! refused.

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

/// The **tempos** of the document, as `(tick, bpm)`.
fn tempos_of(session: &Session) -> Vec<(i64, f64)> {
    let mut tempos: Vec<(i64, f64)> = session
        .document()
        .walk()
        .filter(|node| node.kind == "sound.tempo")
        .filter_map(|node| {
            let tick = node.data.get("tick").and_then(|tick| tick.as_i64())?;
            let bpm = node.data.get("bpm").and_then(|bpm| bpm.as_f64())?;
            Some((tick, bpm))
        })
        .collect();
    tempos.sort_by_key(|(tick, _)| *tick);
    tempos
}

/// The tempo at a tick of the document, if there is one there.
fn tempo_at(session: &Session, tick: i64) -> Option<f64> {
    tempos_of(session).into_iter().find(|(at, _)| *at == tick).map(|(_, bpm)| bpm)
}

/// **The tempo curve says where the tempo changes**: the curve writes a
/// tempo event at every step of its resolution, the changes inside the
/// range are taken away, and the tempo after the range is kept.
#[test]
fn the_tempo_curve_says_where_the_tempo_changes() {
    let mut session = session();
    session.execute("sound.tempo.set", &json!({ "tick": 0, "bpm": 100.0 })).expect("the tempo is set");
    // A change inside the range that the curve will take away.
    session.execute("sound.tempo.set", &json!({ "tick": 480, "bpm": 55.0 })).expect("the tempo is set");
    let outcome = session
        .execute(
            "sound.tempo.curve.set",
            &json!({
                "start": 0,
                "end": 3840,
                "start_bpm": 120.0,
                "end_bpm": 160.0,
                "resolution": "1/4",
            }),
        )
        .expect("the curve is set");
    assert_eq!(outcome.data["events"], json!(4), "a quarter-note curve over four quarters is four events");
    assert_eq!(outcome.data["start_tick"], json!(0));
    assert_eq!(outcome.data["end_tick"], json!(3840));
    assert_eq!(outcome.data["shape"], json!("linear"));
    assert_eq!(
        tempos_of(&session),
        vec![(0, 120.0), (960, 130.0), (1920, 140.0), (2880, 150.0), (3840, 55.0)],
        "the curve climbs a step at a time, the inside change is gone and the tempo after is kept"
    );
    // An S-curve with an event already at its end keeps that event.
    session.execute("sound.tempo.set", &json!({ "tick": 7680, "bpm": 60.0 })).expect("the tempo is set");
    let outcome = session
        .execute(
            "sound.tempo.curve.set",
            &json!({
                "start": 3840,
                "end": 7680,
                "start_bpm": 100.0,
                "end_bpm": 180.0,
                "shape": "s_curve",
                "resolution": "1/2",
            }),
        )
        .expect("the S-curve is set");
    assert_eq!(outcome.data["events"], json!(2), "a half-note S-curve over two halves is two events");
    assert_eq!(tempo_at(&session, 3840), Some(100.0), "the curve starts at its start tempo");
    assert_eq!(tempo_at(&session, 5760), Some(140.0), "the S-curve is half way at its middle");
    assert_eq!(tempo_at(&session, 7680), Some(60.0), "the event at the end stays as it was");
    // A parabolic curve is bent by its curvature: f squared at curvature 1.
    session
        .execute(
            "sound.tempo.curve.set",
            &json!({
                "start": 7680,
                "end": 11520,
                "start_bpm": 100.0,
                "end_bpm": 200.0,
                "shape": "parabolic",
                "curvature": 1.0,
                "resolution": "1/4",
            }),
        )
        .expect("the parabolic curve is set");
    let bent = tempo_at(&session, 8640).expect("the curve has an event a quarter of the way in");
    assert!((bent - 100.390625).abs() < 1e-6, "the parabolic curve bends: {bent}");
    assert_eq!(tempo_at(&session, 11520), Some(60.0), "the tempo after the range is still kept");
}

/// A **point that is not on the timeline** is refused, and so is any
/// other part of a curve that is not a curve: the tempo map is left as it
/// was.
#[test]
fn a_point_that_is_not_on_the_timeline_is_refused() {
    let mut session = session();
    session.execute("sound.tempo.set", &json!({ "tick": 0, "bpm": 120.0 })).expect("the tempo is set");
    let refused = session
        .execute("sound.tempo.curve.set", &json!({ "end": 0, "end_bpm": 150.0 }))
        .expect_err("a range that ends where it starts is empty");
    assert!(refused.to_string().contains("is empty"), "the error says why: {refused}");
    let refused = session
        .execute("sound.tempo.curve.set", &json!({ "start": -1, "end": 3840, "end_bpm": 150.0 }))
        .expect_err("a point before the beginning is not on the timeline");
    assert!(refused.to_string().contains("before the beginning"), "the error says why: {refused}");
    let refused = session
        .execute("sound.tempo.curve.set", &json!({ "end": 1.0e30, "end_bpm": 150.0 }))
        .expect_err("a point past the end of time is not on the timeline");
    assert!(refused.to_string().contains("past the end of time"), "the error says why: {refused}");
    let refused = session
        .execute("sound.tempo.curve.set", &json!({ "end": 3840, "end_bpm": 2000.0 }))
        .expect_err("two thousand beats a minute is not a tempo");
    assert!(refused.to_string().contains("not a tempo"), "the error says why: {refused}");
    let refused = session
        .execute("sound.tempo.curve.set", &json!({ "end": 3840, "end_bpm": 150.0, "shape": "sine" }))
        .expect_err("sine is not a shape the battery has");
    assert!(refused.to_string().contains("not one"), "the error says why: {refused}");
    let refused = session
        .execute("sound.tempo.curve.set", &json!({ "end": 3840, "end_bpm": 150.0, "resolution": "1/3" }))
        .expect_err("an eighth triplet is not a note value here");
    assert!(refused.to_string().contains("no note value"), "the error says why: {refused}");
    let refused = session
        .execute(
            "sound.tempo.curve.set",
            &json!({ "end": 3840, "end_bpm": 150.0, "curvature": 2.0, "shape": "parabolic" }),
        )
        .expect_err("a curvature past one is refused");
    assert!(refused.to_string().contains("curvature"), "the error says why: {refused}");
    let refused = session
        .execute(
            "sound.tempo.curve.set",
            &json!({ "end": 19_200_000, "end_bpm": 150.0, "resolution": "1/4" }),
        )
        .expect_err("a curve of twenty thousand events is too many");
    assert!(refused.to_string().contains("too many tempo events"), "the error says why: {refused}");
    assert_eq!(tempos_of(&session), vec![(0, 120.0)], "the tempo map is left as it was");
}
