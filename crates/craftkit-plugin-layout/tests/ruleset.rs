//! The **rules** the document holds: visibility rules, form fields, tags,
//! preflight rules and item states.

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

/// The **facts** of a node, as the plan reports them.
fn facts_of(session: &mut Session, node: u64) -> Json {
    let plan = session.evaluate();
    let entry = plan.items.iter().find(|entry| entry.node == node).expect("the node is in the plan");
    entry.value.clone()
}

/// A visibility rule that **does not hold** hides the item, and one that
/// **holds** shows it.
#[test]
fn a_visibility_rule_that_does_not_hold_hides_the_item_and_one_that_holds_shows_it() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let hidden = an_item(&mut session, spread, "hidden");
    let shown = an_item(&mut session, spread, "shown");
    assert_eq!(facts_of(&mut session, hidden)["visible"], json!(true), "an item is visible by default");
    session
        .execute(
            "layout.rule.visibility.add",
            &json!({ "document": document, "item": hidden, "holds": false }),
        )
        .expect("the visibility rule is added");
    assert_eq!(facts_of(&mut session, hidden)["visible"], json!(false), "a rule that does not hold hides it");
    assert_eq!(facts_of(&mut session, shown)["visible"], json!(true), "the other item stays visible");
    session
        .execute("layout.rule.visibility.add", &json!({ "document": document, "item": shown, "holds": true }))
        .expect("the showing rule is added");
    assert_eq!(facts_of(&mut session, shown)["visible"], json!(true), "a rule that holds shows it");
    let refused = session
        .execute(
            "layout.rule.visibility.add",
            &json!({ "document": document, "item": 999999, "holds": true }),
        )
        .expect_err("a rule naming a missing item is refused");
    assert!(refused.to_string().contains("there is no item"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.rule.visibility.add",
            &json!({ "document": document, "item": spread, "holds": true }),
        )
        .expect_err("a rule naming a spread is refused");
    assert!(refused.to_string().contains("and not an item"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.rule.visibility.add", &json!({ "document": spread, "item": shown, "holds": true }))
        .expect_err("a rule in a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
}

/// A **form field** is read back as it was added.
#[test]
fn a_form_field_is_read_back_as_it_was_added() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    assert_eq!(facts_of(&mut session, document)["form_fields"], json!([]), "a document has no fields yet");
    let outcome = session
        .execute(
            "layout.form.field.add",
            &json!({
                "document": document,
                "name": "email",
                "kind": "text",
                "value": "ada@example.com",
            }),
        )
        .expect("the form field is added");
    assert_eq!(outcome.data["kind"], json!("text"), "the kind is reported");
    assert_eq!(outcome.data["value"], json!("ada@example.com"), "the value is reported");
    session
        .execute(
            "layout.form.field.add",
            &json!({ "document": document, "name": "agree", "kind": "CHECKBOX" }),
        )
        .expect("the checkbox is added");
    let facts = facts_of(&mut session, document);
    let fields = facts["form_fields"].as_array().expect("the fields are a list");
    assert_eq!(fields.len(), 2, "the document holds both fields");
    assert_eq!(fields[0]["name"], json!("email"), "the field's name is read back");
    assert_eq!(fields[0]["kind"], json!("text"), "the field's kind is read back");
    assert_eq!(fields[0]["value"], json!("ada@example.com"), "the field's value is read back");
    assert_eq!(fields[1]["name"], json!("agree"), "the second field's name is read back");
    assert_eq!(fields[1]["kind"], json!("checkbox"), "the kind is kept lower-cased");
    assert_eq!(fields[1]["value"], Json::Null, "a field without a value reports none");
    let refused = session
        .execute("layout.form.field.add", &json!({ "document": document, "name": " ", "kind": "text" }))
        .expect_err("a field with no name is refused");
    assert!(refused.to_string().contains("a form field has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.form.field.add", &json!({ "document": document, "name": "email", "kind": "text" }))
        .expect_err("a second field of the same name is refused");
    assert!(refused.to_string().contains("already has a form field named"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.form.field.add", &json!({ "document": document, "name": "size", "kind": "slider" }))
        .expect_err("a kind the tree does not know is refused");
    assert!(refused.to_string().contains("is not a kind of form field"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.form.field.add", &json!({ "document": spread, "name": "x", "kind": "text" }))
        .expect_err("a field in a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
    assert_eq!(
        facts_of(&mut session, document)["form_fields"].as_array().map(Vec::len),
        Some(2),
        "nothing is written by a refused field"
    );
}

/// A **tag** is applied to the item it names.
#[test]
fn a_tag_is_applied_to_the_item_it_names() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread, "the shape");
    assert_eq!(facts_of(&mut session, item)["tag"], Json::Null, "an item has no tag to begin with");
    session
        .execute("layout.tag.apply", &json!({ "item": item, "tag": "heading" }))
        .expect("the tag is applied");
    assert_eq!(facts_of(&mut session, item)["tag"], json!("heading"), "the tag is read back");
    session
        .execute("layout.tag.apply", &json!({ "item": item, "tag": "paragraph" }))
        .expect("a second tag replaces it");
    assert_eq!(facts_of(&mut session, item)["tag"], json!("paragraph"), "the item has one tag");
    let refused = session
        .execute("layout.tag.apply", &json!({ "item": item, "tag": " " }))
        .expect_err("an empty tag is refused");
    assert!(refused.to_string().contains("a tag has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.tag.apply", &json!({ "item": 999999, "tag": "heading" }))
        .expect_err("a tag on an item that is not there is refused");
    assert!(refused.to_string().contains("there is no item"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.tag.apply", &json!({ "item": spread, "tag": "heading" }))
        .expect_err("a tag on a node that is not an item is refused");
    assert!(refused.to_string().contains("and not an item"), "the refusal says: {refused}");
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let refused = session
        .execute("layout.tag.apply", &json!({ "item": item, "tag": "locked" }))
        .expect_err("a locked item is not edited");
    assert!(refused.to_string().contains("is locked"), "the refusal says: {refused}");
    assert_eq!(facts_of(&mut session, item)["tag"], json!("paragraph"), "nothing is written by a refusal");
}

/// A **preflight rule** reports the rule it breaks.
#[test]
fn a_preflight_rule_reports_the_rule_it_breaks() {
    let mut session = session();
    let (document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread, "the shape");
    session
        .execute(
            "layout.preflight.rule.add",
            &json!({ "document": document, "name": "every item is described", "check": "alt_text" }),
        )
        .expect("the alt-text rule is added");
    let facts = facts_of(&mut session, document);
    let report = facts["preflight"].as_array().expect("the report is a list");
    assert_eq!(report.len(), 1, "the rule is broken");
    assert_eq!(report[0]["rule"], json!("every item is described"), "the report names the rule");
    assert_eq!(report[0]["check"], json!("alt_text"), "the report names the check");
    assert_eq!(report[0]["items"], json!([item]), "the report names the item that breaks it");
    session
        .execute("layout.item.alt", &json!({ "item": item, "alt": "a rectangle" }))
        .expect("the item says what it is");
    assert_eq!(facts_of(&mut session, document)["preflight"], json!([]), "a rule that holds is not reported");
    session
        .execute(
            "layout.preflight.rule.add",
            &json!({ "document": document, "name": "every item is tagged", "check": "tag" }),
        )
        .expect("the tag rule is added");
    let facts = facts_of(&mut session, document);
    let report = facts["preflight"].as_array().expect("the report is a list");
    assert_eq!(report.len(), 1, "only the rule that is broken is reported");
    assert_eq!(report[0]["rule"], json!("every item is tagged"), "the report names the tag rule");
    session
        .execute("layout.tag.apply", &json!({ "item": item, "tag": "shape" }))
        .expect("the item is tagged");
    assert_eq!(facts_of(&mut session, document)["preflight"], json!([]), "the tag rule holds now");
    session
        .execute(
            "layout.preflight.rule.add",
            &json!({ "document": document, "name": "nothing is hidden", "check": "hidden" }),
        )
        .expect("the hidden rule is added");
    assert_eq!(facts_of(&mut session, document)["preflight"], json!([]), "nothing is hidden yet");
    session
        .execute("layout.rule.visibility.add", &json!({ "document": document, "item": item, "holds": false }))
        .expect("the hiding rule is added");
    let facts = facts_of(&mut session, document);
    let report = facts["preflight"].as_array().expect("the report is a list");
    assert_eq!(report.len(), 1, "the hidden rule is broken");
    assert_eq!(report[0]["rule"], json!("nothing is hidden"), "the report names the hidden rule");
    assert_eq!(report[0]["items"], json!([item]), "a hidden item breaks the hidden rule");
    let refused = session
        .execute(
            "layout.preflight.rule.add",
            &json!({ "document": document, "name": "x", "check": "spelling" }),
        )
        .expect_err("a check the tree does not know is refused");
    assert!(refused.to_string().contains("is not a check the tree runs"), "the refusal says: {refused}");
    let refused = session
        .execute(
            "layout.preflight.rule.add",
            &json!({ "document": document, "name": "every item is described", "check": "tag" }),
        )
        .expect_err("a second rule of the same name is refused");
    assert!(
        refused.to_string().contains("already has a preflight rule named"),
        "the refusal says: {refused}"
    );
    let refused = session
        .execute("layout.preflight.rule.add", &json!({ "document": document, "name": " ", "check": "tag" }))
        .expect_err("a rule with no name is refused");
    assert!(refused.to_string().contains("a preflight rule has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.preflight.rule.add", &json!({ "document": spread, "name": "x", "check": "tag" }))
        .expect_err("a rule in a node that is not a document is refused");
    assert!(refused.to_string().contains("and not a document"), "the refusal says: {refused}");
}

/// A **multi-state item** reports the state it is in.
#[test]
fn a_multi_state_item_reports_the_state_it_is_in() {
    let mut session = session();
    let (_document, spread) = a_spread(&mut session);
    let item = an_item(&mut session, spread, "the shape");
    assert_eq!(facts_of(&mut session, item)["state"], Json::Null, "an item has no state to begin with");
    session
        .execute("layout.item.state.set", &json!({ "item": item, "state": "off" }))
        .expect("the item is in the off state");
    assert_eq!(facts_of(&mut session, item)["state"], json!("off"), "the state is read back");
    session
        .execute("layout.item.state.set", &json!({ "item": item, "state": "on" }))
        .expect("the item is in the on state");
    assert_eq!(facts_of(&mut session, item)["state"], json!("on"), "the item is in one state at a time");
    let refused = session
        .execute("layout.item.state.set", &json!({ "item": item, "state": " " }))
        .expect_err("an empty state is refused");
    assert!(refused.to_string().contains("a state has a name"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.state.set", &json!({ "item": 999999, "state": "on" }))
        .expect_err("a state on an item that is not there is refused");
    assert!(refused.to_string().contains("there is no item"), "the refusal says: {refused}");
    let refused = session
        .execute("layout.item.state.set", &json!({ "item": spread, "state": "on" }))
        .expect_err("a state on a node that is not an item is refused");
    assert!(refused.to_string().contains("and not an item"), "the refusal says: {refused}");
    session.execute("layout.item.lock", &json!({ "item": item })).expect("the item is locked");
    let refused = session
        .execute("layout.item.state.set", &json!({ "item": item, "state": "off" }))
        .expect_err("a locked item is not edited");
    assert!(refused.to_string().contains("is locked"), "the refusal says: {refused}");
    assert_eq!(facts_of(&mut session, item)["state"], json!("on"), "nothing is written by a refusal");
}
