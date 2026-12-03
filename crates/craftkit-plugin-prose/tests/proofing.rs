//! The **proofing** of a block: the spelling by a dictionary, and the
//! grammar by the tree's own rules.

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

/// A **document**.
fn a_document(session: &mut Session) -> u64 {
    let outcome = session
        .execute("prose.document.add", &json!({ "name": "the document" }))
        .expect("the document is added");
    outcome.data["id"].as_u64().expect("the document has an id")
}

/// A **paragraph** of a document, with its text.
fn a_paragraph(session: &mut Session, document: u64, text: &str) -> u64 {
    let outcome = session
        .execute("prose.block.paragraph.add", &json!({ "document": document, "text": text }))
        .expect("the paragraph is added");
    outcome.data["id"].as_u64().expect("the paragraph has an id")
}

/// The **issues** of a block, by the dictionary.
fn issues_of(session: &mut Session, block: u64, dictionary: Option<Json>) -> Vec<Json> {
    let mut params = json!({ "block": block });
    if let Some(dictionary) = dictionary {
        params["dictionary"] = dictionary;
    }
    let outcome = session.execute("prose.proof.check", &params).expect("the block is checked");
    outcome.data["issues"].as_array().expect("the issues are a list").clone()
}

/// The **issues** of a rule.
fn issues_of_rule(session: &mut Session, block: u64, dictionary: Option<Json>, rule: &str) -> Vec<Json> {
    issues_of(session, block, dictionary)
        .into_iter()
        .filter(|issue| issue["rule"] == Json::String(rule.to_string()))
        .collect()
}

/// A **misspelled word** is reported as misspelled, and the dictionary
/// gives the correction.
#[test]
fn a_misspelled_word_is_reported_as_misspelled() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "I did recieve the letter.");

    let issues = issues_of(&mut session, paragraph, Some(json!({ "recieve": "receive" })));
    assert_eq!(issues.len(), 1, "there is one issue: {issues:?}");
    assert_eq!(issues[0]["kind"], Json::String("spelling".to_string()), "it is a spelling issue");
    assert_eq!(issues[0]["word"], Json::String("recieve".to_string()), "and it names the word");
    assert_eq!(issues[0]["correction"], Json::String("receive".to_string()), "and the correction");
    assert_eq!(issues[0]["start"], Json::from(6), "and where it stands");
    assert_eq!(issues[0]["end"], Json::from(13), "and where it ends");
}

/// A word the dictionary does **not** hold is not reported as wrong.
#[test]
fn a_word_the_dictionary_does_not_hold_is_not_reported() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "I did recieve the letter.");

    let issues = issues_of(&mut session, paragraph, Some(json!({ "seperate": "separate" })));
    assert!(issues.is_empty(), "the dictionary does not hold `recieve`: {issues:?}");
}

/// A block with **no dictionary** is checked for its grammar only.
#[test]
fn a_block_with_no_dictionary_is_checked_for_its_grammar_only() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "I did recieve the letter.");

    let issues = issues_of(&mut session, paragraph, None);
    assert!(
        issues.iter().all(|issue| issue["kind"] == Json::String("grammar".to_string())),
        "the grammar only: {issues:?}"
    );
}

/// A word **twice** in a row is a grammar issue.
#[test]
fn a_word_twice_in_a_row_is_a_grammar_issue() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "the the letter is here");

    let issues = issues_of_rule(&mut session, paragraph, None, "doubled_word");
    assert_eq!(issues.len(), 1, "there is one issue: {issues:?}");
    assert_eq!(issues[0]["word"], Json::String("the".to_string()), "it names the word");
}

/// A sentence that **starts with a lower-case letter** is a grammar
/// issue.
#[test]
fn a_sentence_that_starts_lower_case_is_a_grammar_issue() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "The letter is here. and here it is.");

    let issues = issues_of_rule(&mut session, paragraph, None, "lower_case_start");
    assert_eq!(issues.len(), 1, "there is one issue: {issues:?}");
    assert_eq!(issues[0]["word"], Json::String("a".to_string()), "it names the letter");
}

/// A **space before** the punctuation is a grammar issue, and so is
/// **no space after** it.
#[test]
fn the_punctuation_is_checked() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "The letter is here ,and here it is.");

    let issues = issues_of_rule(&mut session, paragraph, None, "space_before_punctuation");
    assert_eq!(issues.len(), 1, "there is one issue: {issues:?}");

    let paragraph = a_paragraph(&mut session, document, "The letter is here,and here it is.");
    let issues = issues_of_rule(&mut session, paragraph, None, "no_space_after");
    assert_eq!(issues.len(), 1, "there is one issue: {issues:?}");
}

/// A block with **no issue** says so.
#[test]
fn a_block_with_no_issue_says_so() {
    let mut session = session();
    let document = a_document(&mut session);
    let paragraph = a_paragraph(&mut session, document, "The letter is here.");

    let issues = issues_of(&mut session, paragraph, Some(json!({ "recieve": "receive" })));
    assert!(issues.is_empty(), "there is no issue: {issues:?}");
}

/// A **thesaurus** answer names the words it holds.
#[test]
fn a_thesaurus_answer_names_the_words_it_holds() {
    let mut session = session();
    let thesaurus = json!({ "quick": ["fast", "swift"], "slow": ["lazy"] });

    let outcome = session
        .execute("prose.thesaurus.lookup", &json!({ "word": "quick", "thesaurus": thesaurus }))
        .expect("the word is looked up");
    assert_eq!(outcome.data["words"], json!(["fast", "swift"]), "the words are named");
}

/// A word the thesaurus does **not** hold is refused.
#[test]
fn a_word_the_thesaurus_does_not_hold_is_refused() {
    let mut session = session();
    let thesaurus = json!({ "quick": ["fast", "swift"] });

    let error = session
        .execute("prose.thesaurus.lookup", &json!({ "word": "nothing", "thesaurus": thesaurus }))
        .expect_err("the thesaurus holds no such word");
    assert!(error.to_string().contains("thesaurus"), "the refusal says why, and it says {error}");
}
