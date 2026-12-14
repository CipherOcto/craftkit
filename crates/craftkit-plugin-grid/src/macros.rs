//! The **macros**: the recorded behaviour of a workbook.
//!
//! A macro is a **list of steps**, and a step is a command and the
//! parameters it was given. The tree already keeps such a list — the
//! **journal** of the session is exactly that — and a recording is the
//! journal from the moment the recording began.
//!
//! A macro is a **node** of its own under the workbook it belongs to,
//! and it holds its name and its steps. Running a macro runs its steps,
//! one after the other, and the run is **one state**: the undo takes
//! the whole run back together.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Session, Text};

/// The most **steps** a macro may hold.
pub const MAX_MACRO_STEPS: usize = 1_000;

/// The most **characters** a macro's name may hold.
pub const MAX_MACRO_NAME: usize = 255;

/// Whether a workbook is **recording**.
fn is_recording(node: &craftkit_sdk::Node) -> bool {
    node.data.get("recording").is_some_and(|value| value.is_object())
}

/// The **workbook** a macro belongs to.
fn workbook_of(session: &Session, node: u64) -> Option<u64> {
    session
        .document()
        .walk()
        .filter(|book| book.kind == "grid.workbook")
        .find(|book| book.children.iter().any(|child| child.id == node))
        .map(|book| book.id)
}

/// The **steps** of a macro, as the node holds them.
fn steps_of(node: &craftkit_sdk::Node) -> Vec<Json> {
    node.data.get("steps").and_then(Json::as_array).cloned().unwrap_or_default()
}

/// The **name** of a macro: what the tree calls a name of a macro.
fn name_of(text: &str, id: &str) -> Result<String, EngineError> {
    let name = text.trim().to_string();
    if name.is_empty() {
        return Err(EngineError::Failed { id: id.to_string(), message: "a macro has a name".to_string() });
    }
    if name.chars().count() > MAX_MACRO_NAME {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the name of a macro is at most {MAX_MACRO_NAME} characters"),
        });
    }
    Ok(name)
}

commands! {
    /// **Record**: begin or end the recording of a workbook.
    ///
    /// While a workbook records, the **journal** of the session grows
    /// with the commands that run, and the recording is the journal
    /// from the moment the recording began. The command that began the
    /// recording is not one of its steps.
    ///
    /// A workbook that already records is not asked to record again.
    grid.macro.record {
        area: "grid",
        layer: "grid",
        icon: "record",
        mutates,
        undoable,
        params: {
            /// The workbook that records.
            workbook: NodeRef,
            /// Whether the recording begins or ends.
            recording: craftkit_sdk::Bool,
        },
        run: {
            let id = "grid.macro.record".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is not a workbook"),
                });
            }
            let recording = self.recording.0;
            let was = is_recording(node);
            if was == recording {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: if recording {
                        "the workbook is already recording".to_string()
                    } else {
                        "the workbook is not recording".to_string()
                    },
                });
            }
            // The **journal** at the moment the recording begins: the
            // command that begins it is journaled after it runs, and it
            // is not one of the steps.
            let from = session.journal().len() + 1;
            let Some(node) = session.document_mut()?.node_mut(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if recording {
                node.data["recording"] = json!({ "from": from });
            } else {
                node.data["recording"] = Json::Null;
            }
            Ok(Outcome::changed(if recording {
                "the workbook records from now on".to_string()
            } else {
                "the recording is over".to_string()
            })
            .with_data(json!({ "workbook": workbook, "recording": recording, "from": from })))

        }
    }

    /// **Save** the recording of a workbook as a **macro**.
    ///
    /// The steps of the macro are the commands that ran while the
    /// workbook was recording. A name that is already taken is refused
    /// by name.
    grid.macro.save {
        area: "grid",
        layer: "grid",
        icon: "save",
        mutates,
        undoable,
        params: {
            /// The workbook that recorded.
            workbook: NodeRef,
            /// The name of the macro.
            name: Text,
        },
        run: {
            let id = "grid.macro.save".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is not a workbook"),
                });
            }
            let Some(recording) = node.data.get("recording").and_then(|value| value.get("from")).and_then(Json::as_u64)
            else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the workbook is not recording".to_string(),
                });
            };
            let name = name_of(&self.name.0, &id)?;
            if node.children.iter().any(|child| {
                child.kind == "grid.macro" && child.name == name
            }) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the workbook already has a macro named `{name}`"),
                });
            }
            // The **steps**: the commands that ran while the workbook
            // was recording.
            let journal = session.journal();
            let steps: Vec<Json> = journal
                .iter()
                .skip(recording as usize)
                .map(|entry| entry.to_json())
                .collect();
            if steps.len() > MAX_MACRO_STEPS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "a macro holds at most {MAX_MACRO_STEPS} steps, and the recording holds {}",
                        steps.len()
                    ),
                });
            }
            let macro_id = session.document_mut()?.add_node_with_under(
                Some(workbook),
                name.clone(),
                "grid.macro",
                None,
                json!({ "steps": steps.clone() }),
            );
            // The recording is over when the macro is saved.
            let Some(node) = session.document_mut()?.node_mut(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            node.data["recording"] = Json::Null;
            Ok(Outcome::changed(format!("saved the macro `{name}`")).with_data(json!({
                "id": macro_id,
                "workbook": workbook,
                "name": name,
                "steps": steps.len(),
            })))

        }
    }

    /// The **macros** of a workbook.
    grid.macro.list {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The workbook whose macros are read.
            workbook: NodeRef,
        },
        run: {
            let id = "grid.macro.list".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is not a workbook"),
                });
            }
            let macros: Vec<Json> = node
                .children
                .iter()
                .filter(|child| child.kind == "grid.macro")
                .map(|child| {
                    json!({
                        "id": child.id,
                        "name": child.name,
                        "steps": steps_of(child).len(),
                    })
                })
                .collect();
            let recording = is_recording(node);
            Ok(Outcome::new(format!("{} macro(s)", macros.len())).with_data(json!({
                "workbook": workbook,
                "recording": recording,
                "macros": macros,
            })))

        }
    }

    /// **Rename** a **macro**.
    ///
    /// A name that is already taken is refused by name.
    grid.macro.rename {
        area: "grid",
        layer: "grid",
        icon: "edit",
        mutates,
        undoable,
        params: {
            /// The macro that is renamed.
            macro_id: NodeRef,
            /// The name it gets.
            name: Text,
        },
        run: {
            let id = "grid.macro.rename".to_string();
            let macro_id = self.macro_id.0;
            let Some(node) = session.document().node(macro_id) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no macro `{macro_id}`"),
                });
            };
            if node.kind != "grid.macro" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{macro_id}` is not a macro"),
                });
            }
            let name = name_of(&self.name.0, &id)?;
            let Some(workbook) = workbook_of(session, macro_id) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the macro is in no workbook".to_string(),
                });
            };
            let taken = session
                .document()
                .node(workbook)
                .map(|book| {
                    book.children.iter().any(|child| {
                        child.kind == "grid.macro" && child.name == name && child.id != macro_id
                    })
                })
                .unwrap_or(false);
            if taken {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the workbook already has a macro named `{name}`"),
                });
            }
            let Some(node) = session.document_mut()?.node_mut(macro_id) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no macro `{macro_id}`"),
                });
            };
            node.name = name.clone();
            Ok(Outcome::changed(format!("renamed the macro `{name}`"))
                .with_data(json!({ "id": macro_id, "name": name })))

        }
    }

    /// **Run** a **macro**: run its steps, one after the other.
    ///
    /// The run is **one state**: the undo takes the whole run back
    /// together. A step that fails stops the run, and the answer says
    /// which step it was.
    grid.macro.run {
        area: "grid",
        layer: "grid",
        icon: "play",
        mutates,
        undoable,
        params: {
            /// The macro that runs.
            macro_id: NodeRef,
        },
        run: {
            let id = "grid.macro.run".to_string();
            let macro_id = self.macro_id.0;
            let Some(node) = session.document().node(macro_id) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no macro `{macro_id}`"),
                });
            };
            if node.kind != "grid.macro" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{macro_id}` is not a macro"),
                });
            }
            let steps = steps_of(node);
            if steps.len() > MAX_MACRO_STEPS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a macro holds at most {MAX_MACRO_STEPS} steps"),
                });
            }
            let mut ran = 0u64;
            let mut answers = Vec::new();
            session
                .batch(|session| {
                    for step in &steps {
                        let Some(command) = step.get("id").and_then(Json::as_str) else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "a step of a macro names no command".to_string(),
                            });
                        };
                        let params = step.get("params").cloned().unwrap_or_else(|| json!({}));
                        let command = command.to_string();
                        let outcome = session.execute(&command, &params).map_err(|error| {
                            EngineError::Failed {
                                id: id.clone(),
                                message: format!("the step `{command}` failed: {error}"),
                            }
                        })?;
                        answers.push(json!({ "id": command, "message": outcome.message }));
                        ran += 1;
                    }
                    Ok(())
                })
                .map_err(|error| {
                    EngineError::Failed {
                        id: id.clone(),
                        message: format!("the macro cannot run: {error}"),
                    }
                })?;
            Ok(Outcome::changed(format!("the macro ran {ran} step(s)")).with_data(json!({
                "id": macro_id,
                "steps": ran,
                "answers": answers,
            })))

        }
    }
}
