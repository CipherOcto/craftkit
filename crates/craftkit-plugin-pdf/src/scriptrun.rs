//! The **scripts** a document carries can be run, and what they write is
//! the document's own.
//!
//! A script of a document is a **list of the tree's own commands**. It
//! lives in the catalog's `/Names` dictionary, under `/JavaScript`, and
//! the runner reads it there — the rule that says where the scripts of
//! a file are is the rule of [`crate::javascript`], and it is written
//! once.
//!
//! # The rules
//!
//! - **A script is a list of commands.** The text of the script is
//!   JSON: a list of `{"id": …, "params": …}`, or an object with a
//!   `commands` list in it. Anything else is refused by name.
//! - **What a script writes is the document's own.** The commands run
//!   through the registry, on the session's document, and the document
//!   is changed as they change it.
//! - **A script may not run the runner.** A script that runs the runner
//!   runs itself, and a script that runs for ever is not a script.
//! - **A script that fails is a failure, and the document is left as it
//!   was.** The whole run is one step: a command that fails puts the
//!   document back, and the failure is reported.
//! - **A page is named by its number.** A parameter a command wants as
//!   a node may be written as the number of the page, and the runner
//!   finds the page.
//! - **A document with no script says so.** It is not a failure: there
//!   is nothing to run.
//!
//! # What the port found
//!
//! - **The upstream runs JavaScript**, in a script realm of the reader's
//!   own: the script asks for things — it shows an alert, it asks for a
//!   value, it opens a file — and the reader answers. Here a script is
//!   a list of the **tree's own commands**, and it writes to the
//!   document and to nothing else: a program in a file is a program and
//!   not a fact, and the tree does not run a program it cannot read.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.scripts.run";

/// The most **commands** a script may hold.
const MAX_COMMANDS: usize = 1000;

/// One **command** of a script: the id of it and its parameters.
struct Step {
    /// The id of the command.
    id: String,
    /// The parameters it is given.
    params: Json,
}

/// The **commands** a script holds.
///
/// The tree's own rule: the text of a script is JSON — a list of
/// commands, or an object with a `commands` list in it.
fn steps_of(text: &str) -> Result<Vec<Step>, String> {
    let value: Json = craftkit_sdk::serde_json::from_str(text)
        .map_err(|error| format!("the script is not JSON: {error}"))?;
    let list = match &value {
        Json::Array(list) => list.clone(),
        Json::Object(map) => match map.get("commands").and_then(|commands| commands.as_array()) {
            Some(list) => list.clone(),
            None => return Err("the script is not a list of commands".to_string()),
        },
        _ => return Err("the script is not a list of commands".to_string()),
    };
    if list.len() > MAX_COMMANDS {
        return Err(format!("the script holds {} commands, and the bound is {MAX_COMMANDS}", list.len()));
    }
    let mut out: Vec<Step> = Vec::with_capacity(list.len());
    for item in &list {
        let Json::Object(map) = item else {
            return Err("a command of the script is not an object".to_string());
        };
        let Some(id) = map.get("id").and_then(|id| id.as_str()) else {
            return Err("a command of the script has no id".to_string());
        };
        let params = match map.get("params") {
            Some(params) if params.is_object() => params.clone(),
            Some(_) => return Err(format!("the parameters of `{id}` are not an object")),
            None => Json::Object(Default::default()),
        };
        out.push(Step { id: id.to_string(), params });
    }
    Ok(out)
}

/// The **page** a number names: the node of the page with that number,
/// counted from one.
///
/// The tree's own rule: the number of a page is derived from the order
/// of the tree of pages, and it is not written down.
fn page_of(document: &Document, number: u64) -> Option<u64> {
    let (pages, truncated) = crate::pageorder::pages_in_order(document);
    if truncated {
        return None;
    }
    pages.get(number.checked_sub(1)? as usize).copied()
}

/// The **parameters** of a step, with the pages they name found.
///
/// The tree's own rule: a parameter a command wants as a node may be
/// written as the number of the page, and the number is the page's own
/// number — derived from the order of the tree of pages.
fn resolved(document: &Document, spec: &craftkit_sdk::CommandSpec, params: &Json) -> Result<Json, String> {
    let Json::Object(map) = params else {
        return Ok(params.clone());
    };
    let mut out = map.clone();
    for param in spec.params {
        if param.kind != craftkit_sdk::params::Doc::NodeRef {
            continue;
        }
        let Some(value) = out.get(param.name) else { continue };
        let Some(number) = value.as_f64() else { continue };
        if !number.is_finite() || number.fract() != 0.0 || number < 1.0 {
            return Err(format!("`{}` is not the number of a page", param.name));
        }
        let Some(page) = page_of(document, number as u64) else {
            return Err(format!("the document has no page {number}"));
        };
        out.insert(param.name.to_string(), json!(page));
    }
    Ok(Json::Object(out))
}

commands! {
    /// **Run** the scripts of a document.
    ///
    /// A script is a **list of the tree's own commands**: the text of
    /// the script is JSON, and every command in it runs on the
    /// document, through the registry.
    ///
    /// What a script writes is the document's own. A script that fails
    /// is a failure, and the document is left as it was.
    ///
    /// The **name** is the script that is run; every script of the
    /// document when it is not named.
    pdf.scripts.run {
        area: "pdf",
        layer: "pdf",
        icon: "play",
        mutates,
        undoable,
        params: {
            /// The script that is run; every script of the document
            /// when it is not named.
            name: Option<Text>,
        },
        run: {
            let id = COMMAND.to_string();
            let (all, skipped) = crate::javascript::scripts_of(session.document());
            let chosen: Vec<crate::javascript::Script> = match &self.name {
                None => all.clone(),
                Some(name) => {
                    let wanted = name.0.trim();
                    let one: Vec<crate::javascript::Script> =
                        all.iter().filter(|script| script.name == wanted).cloned().collect();
                    if one.is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the document has no script called `{wanted}`"),
                        });
                    }
                    one
                }
            };
            if chosen.is_empty() {
                return Ok(Outcome::new("the document holds no script").with_data(json!({
                    "scripts": [],
                    "commands": 0,
                    "skipped": skipped,
                })));
            }
            // The **scripts** run as one step: a command that fails puts
            // the document back, and the failure is reported.
            let mut ran: Vec<Json> = Vec::new();
            let mut count = 0usize;
            let result = session.batch(|session| {
                for script in &chosen {
                    let steps = steps_of(&script.text).map_err(|reason| EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the script `{}` is not a list of commands: {reason}",
                            script.name
                        ),
                    })?;
                    let mut list: Vec<Json> = Vec::with_capacity(steps.len());
                    for step in steps {
                        if step.id == COMMAND {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!(
                                    "the script `{}` runs the runner, and a script that runs for ever is not a script",
                                    script.name
                                ),
                            });
                        }
                        let Some(spec) = session.registry().get(&step.id) else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!(
                                    "the script `{}` runs `{}`, which is not a command",
                                    script.name, step.id
                                ),
                            });
                        };
                        let params =
                            resolved(session.document(), spec, &step.params).map_err(|reason| {
                                EngineError::Failed {
                                    id: id.clone(),
                                    message: format!(
                                        "the script `{}` runs `{}`: {reason}",
                                        script.name, step.id
                                    ),
                                }
                            })?;
                        let outcome = session.execute(&step.id, &params).map_err(|error| {
                            EngineError::Failed {
                                id: id.clone(),
                                message: format!("the script `{}` failed: {error}", script.name),
                            }
                        })?;
                        list.push(json!({
                            "id": step.id,
                            "message": outcome.message,
                        }));
                        count += 1;
                    }
                    ran.push(json!({ "name": script.name, "commands": list }));
                }
                Ok(())
            });
            result?;
            Ok(Outcome::changed(format!("ran {count} command(s) of {} script(s)", ran.len())).with_data(
                json!({
                    "scripts": ran,
                    "commands": count,
                    "skipped": skipped,
                }),
            ))
        }
    }
}
