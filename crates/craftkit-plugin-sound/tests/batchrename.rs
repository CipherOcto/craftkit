//! **Batch track rename**: several tracks renamed in one step, with a preview
//! that plans the same names.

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

/// A session with one track per name, in that order.
fn with_tracks(names: &[&str]) -> (Session, Vec<u64>) {
    let mut session = session();
    let mut ids = Vec::new();
    for name in names {
        session.execute("sound.track.add", &json!({ "name": name })).expect("the track is added");
        ids.push(session.document().node_by_name(name).expect("the track is there").id);
    }
    (session, ids)
}

/// The name of a track.
fn name_of(session: &Session, id: u64) -> String {
    session.document().node(id).map(|node| node.name.clone()).unwrap_or_default()
}

/// The names of the rows of a plan answer.
fn planned(value: &Value) -> Vec<(String, String)> {
    value["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    (
                        row["old"].as_str().unwrap_or_default().to_string(),
                        row["name"].as_str().unwrap_or_default().to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_batch_renames_every_target_and_undo_takes_the_whole_batch_back() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass", "Drums"]);
    let applied = session
        .execute(
            "sound.track.rename.batch",
            &json!({ "tracks": [ids[0], ids[2]], "add": { "prefix": "Take 1 - " } }),
        )
        .expect("the batch applies");
    assert_eq!(applied.data["changed"], json!(2));
    assert_eq!(applied.data["valid"], json!(true));
    assert_eq!(name_of(&session, ids[0]), "Take 1 - Lead");
    assert_eq!(name_of(&session, ids[1]), "Bass", "a track outside the batch keeps its name");
    assert_eq!(name_of(&session, ids[2]), "Take 1 - Drums");
    session.undo().expect("the batch is undone");
    assert_eq!(name_of(&session, ids[0]), "Lead");
    assert_eq!(name_of(&session, ids[2]), "Drums");
    session.redo(None).expect("the batch is redone");
    assert_eq!(name_of(&session, ids[0]), "Take 1 - Lead");
}

#[test]
fn numbering_follows_the_document_order_and_pads_its_digits() {
    let (mut session, ids) = with_tracks(&["Kick", "Snare", "Hat"]);
    // The targets are named in another order; the rows are the document's order.
    let named = session
        .execute(
            "sound.track.rename.batch",
            &json!({
                "tracks": [ids[2], ids[0], ids[1]],
                "numbering": { "position": "end", "start": 1, "increment": 2, "places": 3, "separator": "_" },
            }),
        )
        .expect("the batch applies");
    assert_eq!(
        planned(&named.data),
        [
            ("Kick".to_string(), "Kick_001".to_string()),
            ("Snare".to_string(), "Snare_003".to_string()),
            ("Hat".to_string(), "Hat_005".to_string()),
        ]
    );
    assert_eq!(name_of(&session, ids[0]), "Kick_001");
    assert_eq!(name_of(&session, ids[1]), "Snare_003");
    assert_eq!(name_of(&session, ids[2]), "Hat_005");
}

#[test]
fn the_stages_run_in_order_replace_then_trim_then_add_then_number() {
    let (mut session, ids) = with_tracks(&["VO_Take_Old_A", "VO_Take_Old_B"]);
    let applied = session
        .execute(
            "sound.track.rename.batch",
            &json!({
                "track": ids[0],
                "replace": { "find": "Old", "with": "New" },
                "trim": { "beginning": 3, "end": 2 },
                "add": { "prefix": "[", "suffix": "]" },
                "numbering": {},
            }),
        )
        .expect("the batch applies");
    // replace: VO_Take_New_A, trim 3 from the front and 2 from the end: Take_New,
    // add: [Take_New], number: 1 [Take_New]
    assert_eq!(planned(&applied.data), [("VO_Take_Old_A".to_string(), "1[Take_New]".to_string())]);
    assert_eq!(name_of(&session, ids[0]), "1[Take_New]");
}

#[test]
fn clear_empties_the_name_before_the_later_stages_and_an_empty_result_is_refused() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass"]);
    // Clearing the name, then adding a prefix and numbering, is a name again.
    let applied = session
        .execute(
            "sound.track.rename.batch",
            &json!({
                "track": ids[0],
                "replace": { "clear": true },
                "add": { "prefix": "Track" },
                "numbering": { "position": "end", "separator": " " },
            }),
        )
        .expect("the batch applies");
    assert_eq!(planned(&applied.data), [("Lead".to_string(), "Track 1".to_string())]);
    assert_eq!(name_of(&session, ids[0]), "Track 1");
    // Clearing the name with nothing after it leaves no name: the plan says so
    // and the apply refuses it, changing nothing.
    let preview = session
        .execute(
            "sound.track.rename.preview",
            &json!({ "tracks": [ids[0], ids[1]], "replace": { "clear": true } }),
        )
        .expect("the preview is made");
    assert_eq!(preview.data["valid"], json!(false));
    assert_eq!(preview.data["rows"][0]["error"], json!("name must not be empty"));
    let refused = session.execute(
        "sound.track.rename.batch",
        &json!({ "tracks": [ids[0], ids[1]], "replace": { "clear": true } }),
    );
    assert!(refused.is_err(), "an invalid row refuses the whole apply");
    assert_eq!(name_of(&session, ids[0]), "Track 1");
    assert_eq!(name_of(&session, ids[1]), "Bass");
}

#[test]
fn a_name_longer_than_the_bound_is_an_error_row_that_refuses_the_apply() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass"]);
    let long = "x".repeat(256);
    let preview = session
        .execute("sound.track.rename.preview", &json!({ "track": ids[0], "add": { "suffix": long } }))
        .expect("the preview is made");
    assert_eq!(preview.data["valid"], json!(false));
    let error = preview.data["rows"][0]["error"].as_str().unwrap_or_default();
    assert!(error.contains("256"), "{error}");
    assert!(
        session
            .execute(
                "sound.track.rename.batch",
                &json!({ "track": ids[0], "add": { "suffix": "x".repeat(256) } }),
            )
            .is_err()
    );
    assert_eq!(name_of(&session, ids[0]), "Lead");
}

#[test]
fn the_preview_plans_the_names_the_apply_makes_and_changes_nothing() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass"]);
    let params = json!({
        "tracks": [ids[0], ids[1]],
        "replace": { "find": "a", "with": "o" },
        "numbering": { "position": "beginning", "separator": " " },
    });
    let preview = session.execute("sound.track.rename.preview", &params).expect("the preview is made");
    assert_eq!(
        planned(&preview.data),
        [("Lead".to_string(), "1 Leod".to_string()), ("Bass".to_string(), "2 Boss".to_string())]
    );
    assert_eq!(preview.data["valid"], json!(true));
    assert_eq!(preview.data["changed"], json!(2));
    assert_eq!(name_of(&session, ids[0]), "Lead", "the preview changes nothing");
    let applied = session.execute("sound.track.rename.batch", &params).expect("the batch applies");
    assert_eq!(planned(&applied.data), planned(&preview.data));
    assert_eq!(name_of(&session, ids[1]), "2 Boss");
}

#[test]
fn a_track_is_named_by_id_or_by_a_name_that_belongs_to_one_track() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass", "Lead 2"]);
    let by_name = session
        .execute("sound.track.rename.batch", &json!({ "track": "Bass", "add": { "prefix": "Sub " } }))
        .expect("the batch applies");
    assert_eq!(by_name.data["rows"][0]["track"], json!(ids[1]));
    assert_eq!(name_of(&session, ids[1]), "Sub Bass");
    // Two tracks now share the name `Lead`: naming it is refused.
    session
        .execute(
            "sound.track.rename.batch",
            &json!({ "track": ids[2], "replace": { "clear": true }, "add": { "prefix": "Lead" } }),
        )
        .expect("the second Lead is made");
    assert_eq!(name_of(&session, ids[0]), "Lead");
    assert_eq!(name_of(&session, ids[2]), "Lead");
    let shared =
        session.execute("sound.track.rename.batch", &json!({ "track": "Lead", "add": { "prefix": "X" } }));
    assert!(shared.is_err(), "a name with two tracks needs an id");
    // And a repeated target is refused.
    let twice = session.execute(
        "sound.track.rename.batch",
        &json!({ "tracks": [ids[0], ids[0]], "add": { "prefix": "X" } }),
    );
    assert!(twice.is_err(), "a track appears once in a batch");
}

#[test]
fn what_cannot_be_a_batch_is_refused_by_name() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass"]);
    let refuse = |session: &mut Session, params: Value| {
        session.execute("sound.track.rename.batch", &params).expect_err("the request is refused")
    };
    // No target at all.
    assert!(
        refuse(&mut session, json!({ "add": { "prefix": "X" } })).to_string().contains("name the tracks")
    );
    // Both spellings.
    assert!(
        refuse(&mut session, json!({ "track": ids[0], "tracks": [ids[1]], "add": { "prefix": "X" } }))
            .to_string()
            .contains("either")
    );
    // A track that is not there, and a node that is not a track.
    assert!(
        refuse(&mut session, json!({ "track": 999_999, "add": { "prefix": "X" } }))
            .to_string()
            .contains("no track")
    );
    assert!(
        refuse(&mut session, json!({ "tracks": [ids[0], ids[1], 999_999], "add": { "prefix": "X" } }))
            .to_string()
            .contains("no track")
    );
    // Replace with no Find and no Clear.
    assert!(
        refuse(&mut session, json!({ "track": ids[0], "replace": { "with": "X" } }))
            .to_string()
            .contains("Replace")
    );
    // A stage field that is not known.
    assert!(
        refuse(&mut session, json!({ "track": ids[0], "add": { "prefix": "X", "middle": "Y" } }))
            .to_string()
            .contains("unknown field")
    );
    // A trim count past the working limit, and a separator that is not one scalar.
    assert!(
        refuse(&mut session, json!({ "track": ids[0], "trim": { "beginning": 2000 } }))
            .to_string()
            .contains("1024")
    );
    assert!(
        refuse(&mut session, json!({ "track": ids[0], "numbering": { "separator": "ab" } }))
            .to_string()
            .contains("one Unicode scalar")
    );
    // Text past 256 bytes.
    assert!(
        refuse(&mut session, json!({ "track": ids[0], "add": { "prefix": "x".repeat(300) } }))
            .to_string()
            .contains("256")
    );
    // Targets past the batch bound.
    let many: Vec<Value> = (0..4097).map(|_| json!(ids[0])).collect();
    assert!(
        refuse(&mut session, json!({ "tracks": many, "add": { "prefix": "X" } }))
            .to_string()
            .contains("4096")
    );
    assert_eq!(name_of(&session, ids[0]), "Lead", "nothing was changed by a refusal");
    assert_eq!(name_of(&session, ids[1]), "Bass");
}

#[test]
fn a_batch_that_changes_nothing_leaves_the_redo_history_as_it_is() {
    let (mut session, ids) = with_tracks(&["Lead", "Bass"]);
    session
        .execute("sound.track.rename.batch", &json!({ "track": ids[0], "add": { "prefix": "A " } }))
        .expect("the first batch applies");
    session.undo().expect("the first batch is undone");
    let same = session
        .execute(
            "sound.track.rename.batch",
            &json!({ "track": ids[0], "replace": { "find": "zz", "with": "yy" } }),
        )
        .expect("the batch is accepted");
    assert_eq!(same.data["changed"], json!(0));
    assert_eq!(name_of(&session, ids[0]), "Lead");
    session.redo(None).expect("the first batch is redone");
    assert_eq!(name_of(&session, ids[0]), "A Lead", "the redo history was not dropped");
}
