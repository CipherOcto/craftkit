//! The **workflow** of a mail merge: the recipients, the rules, and the
//! written document the merge is finished into.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_prose::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the prose battery.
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

/// A **document** with a letter in it, and the id of the letter.
fn a_document(session: &mut Session) -> (u64, u64) {
    let outcome =
        session.execute("prose.document.add", &json!({ "name": "letter" })).expect("the document is added");
    let document = outcome.data["id"].as_u64().expect("the document has an id");
    let outcome = session
        .execute("prose.block.paragraph.add", &json!({ "document": document, "text": "Dear X, welcome." }))
        .expect("the paragraph is added");
    let block = outcome.data["id"].as_u64().expect("the paragraph has an id");
    // The **field**: the "X" of the letter is the name of a column.
    session
        .execute(
            "prose.block.field.add",
            &json!({ "block": block, "start": 5.0, "end": 6.0, "code": "MERGEFIELD Name" }),
        )
        .expect("the field is added");
    (document, block)
}

/// The **recipients** of a merge, as the command reads them.
fn recipients_of(session: &mut Session, document: u64) -> Json {
    let outcome = session
        .execute("prose.merge.recipients.read", &json!({ "document": document }))
        .expect("the recipients are read");
    outcome.data["recipients"].clone()
}

/// The **rules** of a merge, as the command reads them.
fn rules_of(session: &mut Session, document: u64) -> Json {
    let outcome = session
        .execute("prose.merge.rules.read", &json!({ "document": document }))
        .expect("the rules are read");
    outcome.data["rules"].clone()
}

/// The **texts** of the blocks of a document, in order.
fn texts_of(session: &mut Session, document: u64) -> Vec<String> {
    let plan = session.evaluate();
    let item = plan
        .items
        .iter()
        .find(|item| item.node == document && item.kind == "prose.blocks")
        .expect("the blocks are in the plan");
    item.value["blocks"]
        .as_array()
        .expect("the blocks are a list")
        .iter()
        .map(|block| block["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// The **recipients** are chosen, and they are read back as they were
/// written.
#[test]
fn the_recipients_are_chosen_and_read_back() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({
                "document": document,
                "fields": ["Name", "City"],
                "rows": [["Ann", "Lisbon"], ["Ben", "Porto"]],
            }),
        )
        .expect("the recipients are chosen");

    let recipients = recipients_of(&mut session, document);
    assert_eq!(recipients["fields"], json!(["Name", "City"]), "the columns are named");
    assert_eq!(recipients["rows"][1], json!(["Ben", "Porto"]), "and the rows are kept");
}

/// The rows may be **objects**, and the fields are the names of their
/// keys.
#[test]
fn the_fields_may_be_worked_out_from_the_rows() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({ "document": document, "rows": [{ "Name": "Ann" }, { "Name": "Ben" }] }),
        )
        .expect("the recipients are chosen");

    let recipients = recipients_of(&mut session, document);
    assert_eq!(recipients["fields"], json!(["Name"]), "the field is named");
    assert_eq!(recipients["rows"][0], json!(["Ann"]), "and the row holds the value");
}

/// The **rules** are written, and they are read back as they were
/// written.
#[test]
fn the_rules_are_written_and_read_back() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({ "document": document, "fields": ["Name"], "rows": [["Ann"], ["Ben"]] }),
        )
        .expect("the recipients are chosen");
    session
        .execute(
            "prose.merge.rules",
            &json!({
                "document": document,
                "rules": [{ "field": "Name", "op": "equal", "value": "Ann" }],
                "sort": [{ "field": "Name", "descending": true }],
            }),
        )
        .expect("the rules are written");

    let rules = rules_of(&mut session, document);
    assert_eq!(rules["rules"][0]["op"], Json::String("equal".to_string()), "the operation is kept");
    assert_eq!(rules["rules"][0]["value"], Json::String("Ann".to_string()), "and the value");
    assert_eq!(rules["sort"][0]["descending"], Json::Bool(true), "and the sort");
}

/// The merge is finished into a **written document**: the letter once
/// for every row.
#[test]
fn the_merge_is_finished_into_a_written_document() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({ "document": document, "fields": ["Name"], "rows": [["Ann"], ["Ben"]] }),
        )
        .expect("the recipients are chosen");
    let outcome =
        session.execute("prose.merge.run", &json!({ "document": document })).expect("the merge is run");

    let written = outcome.data["written"].as_u64().expect("the merge is written");
    assert_eq!(outcome.data["count"], Json::from(2), "two records merged");
    let texts = texts_of(&mut session, written);
    assert_eq!(texts, vec!["Dear Ann, welcome.", "Dear Ben, welcome."], "the letter is written once per row");
}

/// A **rule** that is not met keeps its row out of the written
/// document.
#[test]
fn a_rule_that_is_not_met_keeps_its_row_out() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({ "document": document, "fields": ["Name"], "rows": [["Ann"], ["Ben"]] }),
        )
        .expect("the recipients are chosen");
    session
        .execute(
            "prose.merge.rules",
            &json!({
                "document": document,
                "rules": [{ "field": "Name", "op": "equal", "value": "Ben" }],
            }),
        )
        .expect("the rules are written");
    let outcome =
        session.execute("prose.merge.run", &json!({ "document": document })).expect("the merge is run");

    let written = outcome.data["written"].as_u64().expect("the merge is written");
    assert_eq!(outcome.data["count"], Json::from(1), "one record merged");
    let texts = texts_of(&mut session, written);
    assert_eq!(texts, vec!["Dear Ben, welcome."], "and it is the row the rule chose");
}

/// The **sort** says the order the rows merge in.
#[test]
fn the_sort_says_the_order_the_rows_merge_in() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({ "document": document, "fields": ["Name"], "rows": [["Ann"], ["Ben"]] }),
        )
        .expect("the recipients are chosen");
    session
        .execute(
            "prose.merge.rules",
            &json!({ "document": document, "sort": [{ "field": "Name", "descending": true }] }),
        )
        .expect("the rules are written");
    let outcome =
        session.execute("prose.merge.run", &json!({ "document": document })).expect("the merge is run");

    let written = outcome.data["written"].as_u64().expect("the merge is written");
    let texts = texts_of(&mut session, written);
    assert_eq!(
        texts,
        vec!["Dear Ben, welcome.", "Dear Ann, welcome."],
        "they merge from the last to the first"
    );
}

/// A rule on a **field that is not there** is refused, and so is an
/// operation that is not one of the tree's.
#[test]
fn a_rule_that_is_not_the_tree_s_is_refused() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    session
        .execute(
            "prose.merge.recipients",
            &json!({ "document": document, "fields": ["Name"], "rows": [["Ann"]] }),
        )
        .expect("the recipients are chosen");

    let error = session
        .execute(
            "prose.merge.rules",
            &json!({ "document": document, "rules": [{ "field": "Nothing", "op": "equal", "value": "Ann" }] }),
        )
        .expect_err("there is no field `Nothing`");
    assert!(error.to_string().contains("field"), "the refusal says why, and it says {error}");

    let error = session
        .execute(
            "prose.merge.rules",
            &json!({ "document": document, "rules": [{ "field": "Name", "op": "sounds_like", "value": "Ann" }] }),
        )
        .expect_err("that operation is not one of the tree's");
    assert!(error.to_string().contains("operation"), "the refusal says why, and it says {error}");
}

/// A merge with **no recipients** is refused.
#[test]
fn a_merge_with_no_recipients_is_refused() {
    let mut session = session();
    let (document, _block) = a_document(&mut session);

    let error = session
        .execute("prose.merge.run", &json!({ "document": document }))
        .expect_err("there are no recipients to merge");
    assert!(error.to_string().contains("recipients"), "the refusal says why, and it says {error}");
}
