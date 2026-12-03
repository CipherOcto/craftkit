//! The **proofing** of a document: the rules that say what is wrong
//! with a word.
//!
//! # The rules
//!
//! - A **spelling** issue is a word the **dictionary** holds as wrong.
//!   The dictionary is a dependency the tree **names** and does not
//!   carry, and the **caller gives it**: a word the dictionary does not
//!   hold is **not** reported, because a dictionary is not the whole of
//!   a language.
//! - A **grammar** issue is one of the tree's own rules:
//!   - a word **twice** in a row (`doubled_word`),
//!   - a sentence that **starts with a lower-case letter**
//!     (`lower_case_start`),
//!   - a **space before** a full stop, a comma or a semicolon
//!     (`space_before_punctuation`),
//!   - a full stop, a comma or a semicolon with **no space after** it
//!     (`no_space_after`).
//! - Every issue says **where** it is: the **start** and the **end** of
//!   the characters it covers, counted from the beginning of the text.
//! - A word the dictionary holds as wrong is reported with the
//!   **correction** the dictionary gives for it.
//!
//! The tree carries the **rules** and not the **words**, and it does not
//! fetch them from the network. The thesaurus is the same: the corpus
//! is the caller's.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The **most** words a dictionary may hold.
pub const MAX_DICTIONARY_WORDS: usize = 50_000;

/// The **most** issues a check may report.
pub const MAX_PROOF_ISSUES: usize = 1_000;

/// The **punctuation** the grammar rules speak of.
const PUNCTUATION: [char; 3] = ['.', ',', ';'];

/// A **word** of a text: where it stands and what it says.
struct Word {
    /// The first character of the word, counted from the beginning of
    /// the text.
    start: usize,
    /// The character after the last one of the word.
    end: usize,
    /// The word itself, as it is written.
    text: String,
}

/// The **words** of a text, in order.
///
/// The offsets are **characters**, counted from the beginning of the
/// text, and the word is gathered character by character: a byte offset
/// would be a different place in a text that is not ASCII.
fn words_of(text: &str) -> Vec<Word> {
    let characters: Vec<char> = text.chars().collect();
    let mut words: Vec<Word> = Vec::new();
    let mut start: Option<usize> = None;
    let mut current = String::new();
    for (index, character) in characters.iter().enumerate() {
        let is_word = character.is_alphanumeric() || *character == '\'' || *character == '\u{2019}';
        if is_word {
            if start.is_none() {
                start = Some(index);
            }
            current.push(*character);
            continue;
        }
        if let Some(begin) = start {
            words.push(Word { start: begin, end: index, text: current.clone() });
            start = None;
            current.clear();
        }
    }
    if let Some(begin) = start {
        words.push(Word { start: begin, end: characters.len(), text: current });
    }
    words
}

/// The **grammar issues** of a text: the tree's own rules.
fn grammar_issues(text: &str) -> Vec<Json> {
    let mut issues: Vec<Json> = Vec::new();
    let characters: Vec<char> = text.chars().collect();
    let words = words_of(text);

    // A word **twice** in a row.
    for pair in words.windows(2) {
        let (one, other) = (&pair[0], &pair[1]);
        if !one.text.eq_ignore_ascii_case(&other.text) {
            continue;
        }
        // Only a **space** between them: "the the" is a mistake, and
        // "the-the" is not.
        let between: String = characters[one.end..other.start].iter().collect();
        if between.trim().is_empty() && between.chars().count() > 0 {
            issues.push(json!({
                "kind": "grammar",
                "rule": "doubled_word",
                "word": other.text,
                "start": other.start,
                "end": other.end,
                "message": format!("the word `{}` is twice in a row", other.text),
            }));
        }
    }

    // A sentence that **starts with a lower-case letter**.
    let mut at_sentence = true;
    for (index, character) in characters.iter().enumerate() {
        if character.is_whitespace() {
            continue;
        }
        if *character == '.' {
            at_sentence = true;
            continue;
        }
        if at_sentence {
            at_sentence = false;
            if character.is_lowercase() {
                issues.push(json!({
                    "kind": "grammar",
                    "rule": "lower_case_start",
                    "word": character.to_string(),
                    "start": index,
                    "end": index + 1,
                    "message": format!("a sentence starts with the lower-case letter `{}`", character),
                }));
            }
        }
    }

    // A **space before** the punctuation, and **no space after** it.
    for (index, character) in characters.iter().enumerate() {
        if !PUNCTUATION.contains(character) {
            continue;
        }
        if index > 0 && characters[index - 1].is_whitespace() {
            issues.push(json!({
                "kind": "grammar",
                "rule": "space_before_punctuation",
                "word": character.to_string(),
                "start": index - 1,
                "end": index + 1,
                "message": format!("there is a space before the `{}`", character),
            }));
        }
        let after = characters.get(index + 1);
        if let Some(after) = after
            && !after.is_whitespace()
        {
            issues.push(json!({
                "kind": "grammar",
                "rule": "no_space_after",
                "word": character.to_string(),
                "start": index,
                "end": index + 1,
                "message": format!("there is no space after the `{}`", character),
            }));
        }
    }
    issues
}

/// The **spelling issues** of a text, by the dictionary.
///
/// The dictionary is a map from a word the dictionary holds as wrong to
/// the correction it gives for it. A word the dictionary does not hold
/// is not reported.
fn spelling_issues(text: &str, dictionary: &Json) -> Vec<Json> {
    let mut issues: Vec<Json> = Vec::new();
    for word in words_of(text) {
        let Some(held) = dictionary.as_object() else { continue };
        let Some(correction) = held
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&word.text))
            .map(|(_, correction)| correction)
        else {
            continue;
        };
        issues.push(json!({
            "kind": "spelling",
            "rule": "misspelled",
            "word": word.text,
            "correction": correction,
            "start": word.start,
            "end": word.end,
            "message": format!("`{}` is not the spelling; the dictionary holds `{}`", word.text, correction),
        }));
    }
    issues
}

/// The **dictionary** a caller gives: the words it holds as wrong.
fn dictionary_of(given: &Json, id: &str) -> Result<Vec<(String, String)>, EngineError> {
    let Some(map) = given.as_object() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a dictionary is a list of the words it holds as wrong, and their corrections"
                .to_string(),
        });
    };
    if map.len() > MAX_DICTIONARY_WORDS {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("a dictionary holds at most {MAX_DICTIONARY_WORDS} words"),
        });
    }
    let mut words: Vec<(String, String)> = Vec::with_capacity(map.len());
    for (word, correction) in map {
        let correction = correction.as_str().map(str::to_string).unwrap_or_default();
        words.push((word.clone(), correction));
    }
    Ok(words)
}

commands! {
    /// **Check** the **proofing** of a block.
    ///
    /// The **grammar** issues are the tree's own rules, and they are
    /// always checked. The **spelling** issues are the words the
    /// **dictionary** holds as wrong — and the dictionary is the
    /// **caller's**: the tree carries the rules and not the words, and a
    /// word the dictionary does not hold is not reported.
    prose.proof.check {
        area: "prose",
        layer: "prose",
        icon: "check",
        params: {
            /// The block.
            block: NodeRef,
            /// The **dictionary** the check uses: the words it holds as
            /// wrong, and the correction for each of them.
            ///
            /// Without it only the grammar is checked.
            dictionary: Option<Json>,
        },
        run: {
            let id = "prose.proof.check".to_string();
            let block = self.block.0;
            let Some(node) = session.document().node(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{block}`"),
                });
            };
            let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string();
            // The **dictionary**, when the caller gives one.
            let mut issues: Vec<Json> = Vec::new();
            if let Some(dictionary) = &self.dictionary {
                let words = dictionary_of(dictionary, &id)?;
                let held = Json::Object(
                    words.into_iter().map(|(word, correction)| (word, Json::String(correction))).collect(),
                );
                issues.extend(spelling_issues(&text, &held));
            }
            issues.extend(grammar_issues(&text));
            if issues.len() > MAX_PROOF_ISSUES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a check reports at most {MAX_PROOF_ISSUES} issues, and there are more"),
                });
            }
            let spelling = issues.iter().filter(|issue| issue["kind"] == "spelling").count();
            let grammar = issues.len() - spelling;
            Ok(Outcome::new(format!("the block `{block}` has {spelling} spelling and {grammar} grammar issue(s)"))
                .with_data(json!({
                    "block": block,
                    "issues": issues,
                    "spelling": spelling,
                    "grammar": grammar,
                })))

        }
    }

    /// **Look** a word up in a **thesaurus**.
    ///
    /// The answer names the words the thesaurus holds for it, and a
    /// word the thesaurus does not hold is **refused**: there is no
    /// answer to give.
    ///
    /// The thesaurus is the **caller's**: the tree carries the rule and
    /// not the corpus.
    prose.thesaurus.lookup {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The word.
            word: Text,
            /// The **thesaurus** the lookup uses: the words it holds
            /// for each word.
            thesaurus: Json,
        },
        run: {
            let id = "prose.thesaurus.lookup".to_string();
            let word = self.word.0.trim().to_string();
            if word.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a word is a word".to_string(),
                });
            }
            let Some(map) = self.thesaurus.as_object() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a thesaurus is a list of the words it holds, and their answers".to_string(),
                });
            };
            if map.len() > MAX_DICTIONARY_WORDS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a thesaurus holds at most {MAX_DICTIONARY_WORDS} words"),
                });
            }
            let Some(answer) = map
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&word))
                .map(|(_, answer)| answer)
            else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the thesaurus holds no word `{word}`"),
                });
            };
            let Some(words) = answer.as_array() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the thesaurus holds a list of words for `{word}`"),
                });
            };
            let words: Vec<String> = words.iter().filter_map(|word| word.as_str().map(str::to_string)).collect();
            Ok(Outcome::new(format!("the thesaurus holds {words:?} for `{word}`"))
                .with_data(json!({ "word": word, "words": words })))

        }
    }
}
