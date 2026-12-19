//! The **text in a frame**: wrapping it, fitting it, laying it on a grid and
//! threading it from one frame to the next.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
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

/// A **document** and a **spread** in it.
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

/// A **frame** of a given width and height.
fn a_frame(session: &mut Session, spread: u64, name: &str, width: f64, height: f64) -> u64 {
    let outcome = session
        .execute(
            "layout.item.add",
            &json!({
                "spread": spread,
                "name": name,
                "kind": "layout.item.frame",
                "rect": { "x": 0.0, "y": 0.0, "width": width, "height": height },
            }),
        )
        .expect("the frame is added");
    outcome.data["id"].as_u64().expect("the frame has an id")
}

/// Give a frame a **story** with text.
fn give_text(session: &mut Session, document: u64, frame: u64, text: &str) -> u64 {
    let outcome = session
        .execute("layout.story.add", &json!({ "document": document, "name": "the story", "text": text }))
        .expect("the story is added");
    let story = outcome.data["id"].as_u64().expect("the story has an id");
    session
        .execute("layout.item.story", &json!({ "item": frame, "story": story }))
        .expect("the story is shown");
    story
}

/// The **facts** of an item, as the plan reports them.
fn facts_of(session: &mut Session, item: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == item).expect("the item is in the plan");
    entry.value.clone()
}

/// The lines of a fact as strings.
fn lines_of(facts: &Json) -> Vec<String> {
    facts["lines"]
        .as_array()
        .expect("the lines are a list")
        .iter()
        .map(|line| line.as_str().expect("a line is text").to_string())
        .collect()
}

/// The text in a **wrapped** frame is wrapped at the frame's width.
#[test]
fn the_text_in_a_wrapped_frame_is_wrapped_at_the_frame_width() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let frame = a_frame(&mut session, spread, "the frame", 8.0, 10.0);
    give_text(&mut session, document, frame, "one two three four");
    let before = facts_of(&mut session, frame);
    assert_eq!(before["wrap"], json!(false), "a frame is not wrapped to begin with");
    assert_eq!(lines_of(&before), vec!["one two three four"], "and keeps its text on one line");
    session
        .execute("layout.frame.wrap.set", &json!({ "frame": frame, "wrap": true }))
        .expect("the frame is wrapped");
    let wrapped = facts_of(&mut session, frame);
    assert_eq!(wrapped["wrap"], json!(true), "the frame is wrapped");
    assert_eq!(lines_of(&wrapped), vec!["one two", "three", "four"], "the text wraps at eight characters");
    session
        .execute("layout.frame.wrap.set", &json!({ "frame": frame, "wrap": false }))
        .expect("the frame is not wrapped");
    let unwrapped = facts_of(&mut session, frame);
    assert_eq!(lines_of(&unwrapped), vec!["one two three four"], "the text is one line again");
}

/// The **fitted** text fits.
#[test]
fn the_fitted_text_fits() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let frame = a_frame(&mut session, spread, "the frame", 8.0, 1.0);
    give_text(&mut session, document, frame, "one two three four");
    session
        .execute("layout.frame.wrap.set", &json!({ "frame": frame, "wrap": true }))
        .expect("the frame is wrapped");
    let before = facts_of(&mut session, frame);
    assert_eq!(before["capacity"], json!(1), "the frame holds one line");
    assert_eq!(lines_of(&before), vec!["one two"], "and shows the first line");
    assert_eq!(before["overflow"], json!(true), "the text overflows the frame");
    session
        .execute("layout.frame.fit.set", &json!({ "frame": frame, "fit": "height" }))
        .expect("the frame is fitted to its height");
    let after = facts_of(&mut session, frame);
    assert_eq!(after["fit"], json!("height"), "the fit is a fact of the frame");
    assert_eq!(after["capacity"], json!(3), "the frame grew to hold three lines");
    assert_eq!(lines_of(&after), vec!["one two", "three", "four"], "all three lines are shown");
    assert_eq!(after["overflow"], json!(false), "and the text fits");
    let height = after["rect"]["height"].as_f64().expect("the rectangle has a height");
    assert!((height - 3.0).abs() < 1e-9, "the height is three lines, not a guess: {height}");
    session
        .execute("layout.frame.fit.set", &json!({ "frame": frame, "fit": "none" }))
        .expect("the fit is taken away");
    let none = facts_of(&mut session, frame);
    assert_eq!(none["fit"], Json::Null, "the frame has no fit fact any more");
    let height = none["rect"]["height"].as_f64().expect("the rectangle has a height");
    assert!((height - 3.0).abs() < 1e-9, "and the rectangle stays where it was");
    let refused = session
        .execute("layout.frame.fit.set", &json!({ "frame": frame, "fit": "sideways" }))
        .expect_err("the fit is refused");
    assert!(refused.to_string().contains("is not a fit"), "the refusal says: {refused}");
}

/// The **gridded** frame puts the text on the grid.
#[test]
fn the_gridded_frame_puts_the_text_on_the_grid() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let frame = a_frame(&mut session, spread, "the frame", 8.0, 10.0);
    give_text(&mut session, document, frame, "one two three four");
    session
        .execute("layout.frame.wrap.set", &json!({ "frame": frame, "wrap": true }))
        .expect("the frame is wrapped");
    let before = facts_of(&mut session, frame);
    assert_eq!(before["grid"], Json::Null, "a frame is on no grid to begin with");
    assert_eq!(before["baselines"], Json::Null, "and has no baselines");
    session
        .execute("layout.frame.grid.set", &json!({ "frame": frame, "increment": 12.0 }))
        .expect("the frame is laid on a grid");
    let gridded = facts_of(&mut session, frame);
    assert_eq!(gridded["grid"], json!(12.0), "the grid is a fact of the frame");
    assert_eq!(gridded["baselines"], json!([0.0, 12.0, 24.0]), "the lines sit on the grid");
    for baseline in gridded["baselines"].as_array().expect("the baselines are a list") {
        let value = baseline.as_f64().expect("a baseline is a number");
        let twelfths = value / 12.0;
        assert!((twelfths - twelfths.round()).abs() < 1e-9, "a baseline is a multiple of the increment");
    }
    for increment in [0.0, -4.0] {
        let refused = session
            .execute("layout.frame.grid.set", &json!({ "frame": frame, "increment": increment }))
            .expect_err("the increment is refused");
        assert!(refused.to_string().contains("is not a grid increment"), "the refusal says: {refused}");
    }
    let outcome =
        session.execute("layout.frame.grid.set", &json!({ "frame": frame })).expect("the grid is taken away");
    assert_eq!(outcome.data["grid"], Json::Null, "the answer says no grid");
    let none = facts_of(&mut session, frame);
    assert_eq!(none["grid"], Json::Null, "the frame is on no grid again");
    assert_eq!(none["baselines"], Json::Null, "and has no baselines");
}

/// **Threaded** text continues in the next frame.
#[test]
fn threaded_text_continues_in_the_next_frame() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let first = a_frame(&mut session, spread, "first", 8.0, 1.0);
    let second = a_frame(&mut session, spread, "second", 8.0, 1.0);
    let third = a_frame(&mut session, spread, "third", 8.0, 1.0);
    give_text(&mut session, document, first, "one two three four");
    for frame in [first, second, third] {
        session
            .execute("layout.frame.wrap.set", &json!({ "frame": frame, "wrap": true }))
            .expect("the frame is wrapped");
    }
    let before = facts_of(&mut session, first);
    assert_eq!(before["next"], Json::Null, "the frame has no next frame to begin with");
    assert_eq!(lines_of(&before), vec!["one two"], "the frame shows only what fits");
    assert_eq!(before["overflow"], json!(true), "and the rest overflows");
    session
        .execute("layout.frame.thread.set", &json!({ "frame": first, "next": second }))
        .expect("the first frame is threaded to the second");
    let first_facts = facts_of(&mut session, first);
    assert_eq!(first_facts["next"], json!(second), "the next frame is a fact of the first");
    assert_eq!(lines_of(&first_facts), vec!["one two"], "the first frame still shows its line");
    assert_eq!(first_facts["overflow"], json!(true), "the rest continues in the next frame");
    let second_facts = facts_of(&mut session, second);
    assert_eq!(lines_of(&second_facts), vec!["three"], "the next frame shows the text that continues");
    assert_eq!(second_facts["overflow"], json!(true), "and the rest overflows past it");
    session
        .execute("layout.frame.thread.set", &json!({ "frame": second, "next": third }))
        .expect("the second frame is threaded to the third");
    let third_facts = facts_of(&mut session, third);
    assert_eq!(lines_of(&third_facts), vec!["four"], "the last frame shows the last line");
    assert_eq!(third_facts["overflow"], json!(false), "and nothing is left over");
    session.execute("layout.frame.thread.set", &json!({ "frame": first })).expect("the thread is broken");
    let broken = facts_of(&mut session, first);
    assert_eq!(broken["next"], Json::Null, "the first frame has no next frame any more");
}

/// A frame with **no text** to thread, a frame that would follow itself, a
/// thread that would make a loop and a node that is not a frame are refused.
#[test]
fn a_frame_with_no_text_to_thread_is_refused() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let empty = a_frame(&mut session, spread, "empty", 8.0, 1.0);
    let first = a_frame(&mut session, spread, "first", 8.0, 1.0);
    let second = a_frame(&mut session, spread, "second", 8.0, 1.0);
    give_text(&mut session, document, first, "one two three four");
    let refused = session
        .execute("layout.frame.thread.set", &json!({ "frame": empty, "next": first }))
        .expect_err("the thread is refused");
    assert!(refused.to_string().contains("has no text to thread"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.thread.set", &json!({ "frame": first, "next": first }))
        .expect_err("the thread is refused");
    assert!(refused.to_string().contains("cannot follow itself"), "the refusal says: {refused}");
    session
        .execute("layout.frame.thread.set", &json!({ "frame": first, "next": second }))
        .expect("the thread is set");
    let refused = session
        .execute("layout.frame.thread.set", &json!({ "frame": second, "next": first }))
        .expect_err("the thread is refused");
    assert!(refused.to_string().contains("would make a loop"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.thread.set", &json!({ "frame": first, "next": spread }))
        .expect_err("the thread is refused");
    assert!(refused.to_string().contains("not a frame"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.frame.thread.set", &json!({ "frame": empty }))
        .expect_err("the unthread is refused");
    assert!(refused.to_string().contains("not threaded"), "the refusal says: {refused}");
}
