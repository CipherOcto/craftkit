//! The **window's own state**: its options are facts of the session, and a
//! saved view is those facts kept under a name.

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

/// The window's own state as the document holds it.
fn options(session: &Session) -> craftkit_sdk::serde_json::Value {
    session.document().data["sound"].clone()
}

/// The **options set** are the session's, and a name the battery does not
/// know is refused without changing what the session had.
#[test]
fn the_window_options_are_the_sessions() {
    let mut session = session();
    let outcome = session
        .execute(
            "sound.session.options.set",
            &json!({
                "scrolling": "continuous",
                "solo_mode": "afl",
                "keyboard_focus": "commands",
                "columns": ["track_color", "comments"],
                "clip_display": ["name", "gain_line"],
            }),
        )
        .expect("the options are set");
    assert_eq!(outcome.data["scrolling"], json!("continuous"), "the scrolling mode is set");
    assert_eq!(outcome.data["solo_mode"], json!("afl"), "the solo mode is set");
    assert_eq!(outcome.data["keyboard_focus"], json!("commands"), "the focus is set");
    assert_eq!(outcome.data["columns"], json!(["track_color", "comments"]), "the columns are set");
    assert_eq!(
        outcome.data["clip_display"],
        json!(["name", "gain_line"]),
        "the clip display options are set"
    );
    let held = options(&session);
    assert_eq!(held["scrolling"], json!("continuous"), "the document holds the scrolling mode");
    assert_eq!(held["solo_mode"], json!("afl"), "the document holds the solo mode");
    assert_eq!(held["keyboard_focus"], json!("commands"), "the document holds the focus");
    assert_eq!(held["columns"], json!(["track_color", "comments"]), "the document holds the columns");

    let refused = session
        .execute("sound.session.options.set", &json!({ "scrolling": "sideways" }))
        .expect_err("an unknown scrolling mode is refused");
    assert!(refused.to_string().contains("sideways"), "the refusal names the mode: {refused}");
    let refused = session
        .execute("sound.session.options.set", &json!({ "columns": ["track_color", "mood"] }))
        .expect_err("an unknown column is refused");
    assert!(refused.to_string().contains("mood"), "the refusal names the column: {refused}");
    let refused = session
        .execute("sound.session.options.set", &json!({ "clip_display": ["name", "name"] }))
        .expect_err("a name given twice is refused");
    assert!(refused.to_string().contains("twice"), "the refusal says why: {refused}");
    assert_eq!(options(&session), held, "a refused set leaves the session as it was");
}

/// A **saved view** is what was saved and is read back the same; a view
/// that was never saved is refused.
#[test]
fn a_saved_view_is_read_back_the_same_and_a_missing_one_is_refused() {
    let mut session = session();
    session
        .execute(
            "sound.session.options.set",
            &json!({
                "scrolling": "page",
                "solo_mode": "pfl",
                "keyboard_focus": "clips",
                "columns": ["comments"],
                "clip_display": ["gain_line", "name"],
            }),
        )
        .expect("the options are set");
    let saved = session.execute("sound.view.save", &json!({ "name": "mix" })).expect("the view is saved");
    assert_eq!(saved.data["name"], json!("mix"), "the view is saved under its name");
    assert_eq!(saved.data["view"]["scrolling"], json!("page"), "the saved view holds the scrolling");
    assert_eq!(saved.data["view"]["solo_mode"], json!("pfl"), "the saved view holds the solo mode");

    // The session moves on: the saved view does not.
    session
        .execute("sound.session.options.set", &json!({ "scrolling": "center" }))
        .expect("the scrolling changes");
    let listed = session.execute("sound.view.list", &json!({})).expect("the views are listed");
    assert_eq!(listed.data["count"], json!(1), "one view is saved");
    assert_eq!(listed.data["views"][0]["name"], json!("mix"), "the list names the view");
    assert_eq!(listed.data["views"][0]["scrolling"], json!("page"), "the round trip holds the scrolling");
    assert_eq!(
        listed.data["views"][0]["clip_display"],
        json!(["gain_line", "name"]),
        "the round trip holds the clip display options"
    );
    let one = session.execute("sound.view.list", &json!({ "view": "mix" })).expect("the view is read back");
    assert_eq!(one.data["name"], json!("mix"), "the view is read by its name");
    assert_eq!(one.data["view"]["keyboard_focus"], json!("clips"), "the view holds the focus");

    let refused = session
        .execute("sound.view.list", &json!({ "view": "unheard" }))
        .expect_err("a view that was never saved is refused");
    assert!(refused.to_string().contains("unheard"), "the refusal names the view: {refused}");
    let refused =
        session.execute("sound.view.save", &json!({ "name": "  " })).expect_err("an empty name is refused");
    assert!(refused.to_string().contains("needs a name"), "the refusal says why: {refused}");
}
