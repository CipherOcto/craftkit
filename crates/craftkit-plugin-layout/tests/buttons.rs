//! **Buttons and forms**: the events of a button form field and the ordered
//! list of actions each event runs.

use craftkit_plugin_layout::{MAX_ACTION_TEXT, MAX_ACTIONS_PER_EVENT, MAX_TARGETS};
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands linked
/// into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_layout::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the layout battery.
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

/// A **document** with a **spread** in it.
fn a_spread(session: &mut Session) -> (u64, u64) {
    let outcome = session
        .execute("layout.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("layout.spread.add", &json!({ "document": document, "name": "the spread" }))
        .expect("the spread is added");
    let spread = outcome.data["id"].as_u64().expect("the spread has an id");
    (document, spread)
}

/// An **item** on a spread.
fn an_item(session: &mut Session, spread: u64, name: &str) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": name,
                "kind": "layout.item.graphic",
                "shape": "rectangle",
                "rect": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 50.0 },
            }),
        )
        .expect("the item is added");
    outcome.data["id"].as_u64().expect("the item has an id")
}

/// A **button** form field called `Next` on a document of its own.
fn a_button(session: &mut Session) -> (u64, u64) {
    let (document, _) = a_spread(session);
    let outcome = session
        .execute("layout.form.field.add", &json!({ "document": document, "name": "Next", "kind": "button" }))
        .expect("the button is added");
    (document, outcome.data["id"].as_u64().expect("the button has an id"))
}

/// Add an action to the default event of the button.
fn add(session: &mut Session, field: u64, action: Json) -> Json {
    session
        .execute("layout.button.action.add", &json!({ "field": field, "action": action }))
        .expect("the action is added")
        .data
}

/// Read the button's events.
fn read(session: &mut Session, field: u64) -> Json {
    session.execute("layout.button.read", &json!({ "field": field })).expect("the button is read").data
}

/// The actions of one event, each as its stored action object.
fn actions_of(session: &mut Session, field: u64, event: &str) -> Vec<Json> {
    read(session, field)["events"]
        .as_array()
        .map(|events| {
            events
                .iter()
                .find(|entry| entry["event"] == json!(event))
                .and_then(|entry| entry["actions"].as_array())
                .map(|actions| actions.iter().map(|entry| entry["action"].clone()).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// The kinds table names the eight events and the fifteen action kinds.
#[test]
fn the_kinds_table_names_the_events_and_the_actions() {
    let mut session = session();
    let kinds = session.execute("layout.button.action.kinds", &json!({})).expect("the kinds are read").data;
    let events: Vec<&str> = kinds["events"]
        .as_array()
        .map(|events| events.iter().filter_map(|event| event["id"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(events, ["releaseOrTap", "release", "tap", "click", "rollOver", "rollOff", "focus", "blur"]);
    let actions = kinds["actions"].as_array().cloned().unwrap_or_default();
    assert_eq!(actions.len(), 15);
    let page = actions.iter().find(|action| action["id"] == json!("page")).cloned().unwrap_or(Json::Null);
    assert_eq!(page["label"], json!("Go To Page"));
    assert_eq!(page["params"], json!("page, zoom"));
    let destination =
        actions.iter().find(|action| action["id"] == json!("destination")).cloned().unwrap_or(Json::Null);
    assert_eq!(destination["params"], json!("anchor, document, anchor_name, zoom"));
}

/// An action is added to an event and read back in order, with the defaults
/// its kind fills in.
#[test]
fn an_action_is_added_to_an_event_and_read_back_in_order() {
    let mut session = session();
    let (_, field) = a_button(&mut session);
    // No event named: the action goes to the first event.
    let first = add(&mut session, field, json!({ "action": "page", "page": 2 }));
    assert_eq!(first["event"], json!("releaseOrTap"));
    assert_eq!(first["index"], json!(0));
    assert_eq!(first["enabled"], json!(true));
    assert_eq!(first["action"], json!({ "action": "page", "page": 2, "zoom": "inherit" }));
    // On the same event, an action at the end, and one at an index.
    session
        .execute(
            "layout.button.action.add",
            &json!({ "field": field, "event": "release", "action": { "action": "url", "url": "https://example.com" } }),
        )
        .expect("the URL action is added");
    let inserted = session
        .execute(
            "layout.button.action.add",
            &json!({
                "field": field,
                "event": "release",
                "index": 0,
                "enabled": false,
                "action": { "action": "nextPage", "zoom": "fitWidth" },
            }),
        )
        .expect("the action is inserted");
    assert_eq!(inserted.data["index"], json!(0));
    assert_eq!(
        actions_of(&mut session, field, "release"),
        [
            json!({ "action": "nextPage", "zoom": "fitWidth" }),
            json!({ "action": "url", "url": "https://example.com" }),
        ]
    );
    let read = read(&mut session, field);
    assert_eq!(read["field"], json!(field));
    assert_eq!(read["name"], json!("Next"));
    let events: Vec<&str> = read["events"]
        .as_array()
        .map(|events| events.iter().filter_map(|entry| entry["event"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(events, ["releaseOrTap", "release"], "events are read in the fixed order");
    assert_eq!(read["events"][1]["actions"][0]["enabled"], json!(false));
}

/// Changing one field of an action keeps the others, and changing the kind
/// keeps what the new kind takes.
#[test]
fn a_changed_action_keeps_its_fields_and_a_new_kind_keeps_what_it_takes() {
    let mut session = session();
    let (_, field) = a_button(&mut session);
    add(&mut session, field, json!({ "action": "page", "page": 2, "zoom": "fitWidth" }));
    let changed = session
        .execute(
            "layout.button.action.set",
            &json!({ "field": field, "index": 0, "action": { "action": "page", "page": 5 } }),
        )
        .expect("the action is changed");
    assert_eq!(changed.data["action"], json!({ "action": "page", "page": 5, "zoom": "fitWidth" }));
    let next = session
        .execute(
            "layout.button.action.set",
            &json!({ "field": field, "index": 0, "action": { "action": "nextPage" } }),
        )
        .expect("the kind is changed");
    assert_eq!(
        next.data["action"],
        json!({ "action": "nextPage", "zoom": "fitWidth" }),
        "the zoom the new kind takes is kept"
    );
    // A destination action has its own defaults.
    add(&mut session, field, json!({ "action": "destination" }));
    assert_eq!(
        actions_of(&mut session, field, "releaseOrTap")[1],
        json!({ "action": "destination", "anchor": 0, "document": "", "anchor_name": "", "zoom": "inherit" })
    );
}

/// An action is switched off and on, removed, and the event it empties goes
/// with it; undo takes the removal back.
#[test]
fn an_action_is_switched_off_and_removed_and_an_empty_event_goes() {
    let mut session = session();
    let (_, field) = a_button(&mut session);
    add(&mut session, field, json!({ "action": "nextPage" }));
    add(&mut session, field, json!({ "action": "viewZoom", "view": "twoUp" }));
    let off = session
        .execute("layout.button.action.set", &json!({ "field": field, "index": 0, "enabled": false }))
        .expect("the action is switched off");
    assert_eq!(off.data["enabled"], json!(false));
    assert_eq!(off.data["action"], json!({ "action": "nextPage", "zoom": "inherit" }));
    let removed = session
        .execute("layout.button.action.remove", &json!({ "field": field, "index": 0 }))
        .expect("the action is removed");
    assert_eq!(removed.data["removed"], json!({ "action": "nextPage", "zoom": "inherit" }));
    assert_eq!(removed.data["left"], json!(1));
    assert_eq!(
        actions_of(&mut session, field, "releaseOrTap"),
        [json!({ "action": "viewZoom", "view": "twoUp" })]
    );
    session
        .execute("layout.button.action.remove", &json!({ "field": field, "index": 0 }))
        .expect("the last action is removed");
    let read = read(&mut session, field);
    assert_eq!(read["events"], json!([]), "an event whose list empties is gone");
    session.undo().expect("the last removal is undone");
    assert_eq!(
        actions_of(&mut session, field, "releaseOrTap"),
        [json!({ "action": "viewZoom", "view": "twoUp" })],
        "undo brings the action back"
    );
}

/// Moving an action reorders its event's list, and a move to where the
/// action already is leaves no undo step and keeps the redo history.
#[test]
fn moving_an_action_reorders_the_list_and_a_move_in_place_is_not_an_edit() {
    let mut session = session();
    let (_, field) = a_button(&mut session);
    add(&mut session, field, json!({ "action": "firstPage" }));
    add(&mut session, field, json!({ "action": "lastPage" }));
    add(&mut session, field, json!({ "action": "nextPage" }));
    // A move to the end, then an edit to undo and keep in the redo history.
    session
        .execute("layout.button.action.move", &json!({ "field": field, "from": 0, "to": 2 }))
        .expect("the action is moved");
    assert_eq!(
        actions_of(&mut session, field, "releaseOrTap"),
        [
            json!({ "action": "lastPage", "zoom": "inherit" }),
            json!({ "action": "nextPage", "zoom": "inherit" }),
            json!({ "action": "firstPage", "zoom": "inherit" }),
        ]
    );
    session.undo().expect("the move is undone");
    let in_place = session
        .execute("layout.button.action.move", &json!({ "field": field, "from": 1, "to": 1 }))
        .expect("the move in place is accepted");
    assert_eq!(in_place.data["moved"], json!(false));
    assert!(!in_place.changed, "a move in place changes nothing");
    session.redo(None).expect("the move is redone");
    assert_eq!(
        actions_of(&mut session, field, "releaseOrTap")[0],
        json!({ "action": "lastPage", "zoom": "inherit" })
    );
}

/// A Show/Hide target must be a node of the document, and the button is
/// never its own target.
#[test]
fn a_show_hide_target_must_exist_and_a_button_is_never_its_own_target() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let outcome = session
        .execute("layout.form.field.add", &json!({ "document": document, "name": "Next", "kind": "button" }))
        .expect("the button is added");
    let field = outcome.data["id"].as_u64().expect("the button has an id");
    let panel = an_item(&mut session, spread, "panel");
    let added = add(
        &mut session,
        field,
        json!({
            "action": "showHide",
            "targets": [{ "id": panel, "show": true }, { "id": field, "show": false }],
        }),
    );
    assert_eq!(
        added["action"],
        json!({ "action": "showHide", "targets": [{ "id": panel, "show": true }] }),
        "the button leaves itself out of its targets"
    );
    let missing = session.execute(
        "layout.button.action.add",
        &json!({
            "field": field,
            "action": { "action": "showHide", "targets": [{ "id": 999_999, "show": true }] },
        }),
    );
    assert!(missing.is_err(), "a target that names no node is refused");
}

/// What is not an action, an event, a target or a button is refused by name,
/// and nothing is changed.
#[test]
fn what_is_not_an_action_or_a_button_is_refused() {
    let mut session = session();
    let (document, _) = a_spread(&mut session);
    let (_, field) = a_button(&mut session);
    let text_field = session
        .execute("layout.form.field.add", &json!({ "document": document, "name": "Name", "kind": "text" }))
        .expect("the text field is added");
    let text_field = text_field.data["id"].as_u64().expect("the text field has an id");
    let refuse = |session: &mut Session, params: Json| {
        session.execute("layout.button.action.add", &params).expect_err("the request is refused").to_string()
    };
    // A field that is not a button, not a form field, and not there.
    assert!(
        refuse(&mut session, json!({ "field": text_field, "action": { "action": "nextPage" } }))
            .contains("not a button")
    );
    assert!(
        refuse(&mut session, json!({ "field": document, "action": { "action": "nextPage" } }))
            .contains("not a form field")
    );
    assert!(
        refuse(&mut session, json!({ "field": 999_999, "action": { "action": "nextPage" } }))
            .contains("no form field")
    );
    // An event the tree does not know.
    assert!(
        refuse(
            &mut session,
            json!({ "field": field, "event": "doubleClick", "action": { "action": "nextPage" } })
        )
        .contains("unknown event")
    );
    // An action kind the tree does not know.
    assert!(
        refuse(&mut session, json!({ "field": field, "action": { "action": "runScript" } }))
            .contains("unknown action")
    );
    // A field the kind does not take, a value out of its table, a missing
    // required field.
    assert!(
        refuse(&mut session, json!({ "field": field, "action": { "action": "nextPage", "page": 2 } }))
            .contains("unknown field")
    );
    assert!(refuse(&mut session, json!({ "field": field, "action": { "action": "page" } })).contains("page"));
    assert!(
        refuse(&mut session, json!({ "field": field, "action": { "action": "page", "page": -1 } }))
            .contains("page")
    );
    assert!(
        refuse(&mut session, json!({ "field": field, "action": { "action": "nextPage", "zoom": "huge" } }))
            .contains("zoom")
    );
    assert!(
        refuse(&mut session, json!({ "field": field, "action": { "action": "viewZoom", "view": "mirror" } }))
            .contains("view")
    );
    // A URL a system may not follow, and a path that climbs.
    assert!(
        refuse(
            &mut session,
            json!({ "field": field, "action": { "action": "url", "url": "javascript:alert(1)" } })
        )
        .contains("url")
    );
    assert!(
        refuse(
            &mut session,
            json!({ "field": field, "action": { "action": "openFile", "path": "../secret" } })
        )
        .contains("path")
    );
    // Text past its bound and a list past the cap of actions.
    assert!(
        refuse(
            &mut session,
            json!({
                "field": field,
                "action": { "action": "url", "url": format!("https://example.com/{}", "x".repeat(MAX_ACTION_TEXT)) },
            }),
        )
        .contains("at most")
    );
    let targets: Vec<Json> = (0..=MAX_TARGETS).map(|_| json!({ "id": field, "show": true })).collect();
    assert!(
        refuse(
            &mut session,
            json!({ "field": field, "action": { "action": "showHide", "targets": targets } })
        )
        .contains("at most")
    );
    for _ in 0..MAX_ACTIONS_PER_EVENT {
        add(&mut session, field, json!({ "action": "nextPage" }));
    }
    assert!(
        refuse(&mut session, json!({ "field": field, "action": { "action": "nextPage" } }))
            .contains("at most")
    );
    // An index that is not there, and a move out of range.
    assert!(session.execute("layout.button.action.remove", &json!({ "field": field, "index": 99 })).is_err());
    assert!(
        session
            .execute("layout.button.action.move", &json!({ "field": field, "from": 0, "to": 99 }))
            .is_err()
    );
    // Nothing was changed by any refusal.
    assert_eq!(
        read(&mut session, field)["events"][0]["actions"].as_array().map(Vec::len),
        Some(MAX_ACTIONS_PER_EVENT)
    );
}

/// A command that says nothing to change, and a change that changes
/// nothing, leave no undo step and keep the redo history.
#[test]
fn a_change_that_changes_nothing_leaves_no_undo_step() {
    let mut session = session();
    let (_, field) = a_button(&mut session);
    add(&mut session, field, json!({ "action": "page", "page": 1 }));
    add(&mut session, field, json!({ "action": "url", "url": "https://example.com" }));
    session.undo().expect("the second action is undone");
    let nothing = session
        .execute("layout.button.action.set", &json!({ "field": field, "index": 0 }))
        .expect("a command that says nothing to change is accepted");
    assert!(!nothing.changed, "there is nothing to change");
    let same = session
        .execute(
            "layout.button.action.set",
            &json!({ "field": field, "index": 0, "action": { "action": "page", "page": 1 } }),
        )
        .expect("the action is set to what it is");
    assert_eq!(same.data["changed"], json!(false));
    assert!(!same.changed, "a change that changes nothing is no change");
    session.redo(None).expect("the second action is redone");
    assert_eq!(actions_of(&mut session, field, "releaseOrTap").len(), 2, "the redo history was not dropped");
}
