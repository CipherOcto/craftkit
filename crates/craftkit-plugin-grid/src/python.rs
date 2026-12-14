//! The **Python cell**: a cell whose code is written in another
//! language.
//!
//! The tree **does not run Python**, and neither does the tree this
//! was ported from: a cell that holds Python code keeps the **code**
//! and the **result the file cached**, and a cell whose code is new or
//! changed shows **`#BLOCKED!`** until something runs it.
//!
//! What the cell holds is a fact of the cell: the code it holds, and
//! whether it gives back a **value** or an **object**.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The most **characters** the code of a Python cell may hold.
///
/// The code of a Python cell is written in the file as a formula, and a
/// formula of a spreadsheet is not longer than this.
pub const MAX_PYTHON_CHARS: usize = 8_192;

/// What a Python cell **gives back**: a value of the sheet, or an
/// object of the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// A **value**: what the sheet can hold.
    Value,
    /// An **object**: what the language holds and the sheet cannot.
    Object,
}

impl Output {
    /// The **name** of the way the cell gives back.
    pub fn name(self) -> &'static str {
        match self {
            Output::Value => "value",
            Output::Object => "object",
        }
    }

    /// The other way the cell gives back.
    pub fn other(self) -> Output {
        match self {
            Output::Value => Output::Object,
            Output::Object => Output::Value,
        }
    }

    /// The way the cell gives back, from the name of it.
    pub fn of_name(name: &str) -> Option<Output> {
        match name.trim().to_lowercase().as_str() {
            "value" => Some(Output::Value),
            "object" => Some(Output::Object),
            _ => None,
        }
    }
}

/// The **Python code** of a cell, and the way it gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Python {
    /// The **code** of the cell.
    pub code: String,
    /// The way the cell **gives back**.
    pub output: Output,
}

impl Python {
    /// The code of the cell, as the answer holds it.
    pub fn to_json(&self) -> Json {
        json!({ "code": self.code, "output": self.output.name() })
    }

    /// The code of the cell, from the answer.
    pub fn from_json(value: &Json) -> Option<Python> {
        let code = value.get("code")?.as_str()?.to_string();
        let output =
            value.get("output").and_then(Json::as_str).and_then(Output::of_name).unwrap_or(Output::Value);
        Some(Python { code, output })
    }
}

commands! {
    /// **Make** a cell a **Python cell**: it holds code, and it says
    /// whether it gives back a value or an object.
    ///
    /// The tree does not run Python, and neither does the tree this
    /// was ported from: the cell holds the code and the result the file
    /// cached, and a cell whose code is new shows **`#BLOCKED!`** until
    /// something runs it.
    ///
    /// The code must fit in the **formula limit** of a spreadsheet, and
    /// a way of giving back that is not one of the two is refused by
    /// name.
    grid.python.set {
        area: "grid",
        layer: "grid",
        icon: "code",
        mutates,
        undoable,
        params: {
            /// The sheet the cell is on.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The code the cell holds.
            code: Text,
            /// Whether the cell gives back a `value` or an `object`.
            output: Option<Text>,
        },
        run: {
            let id = "grid.python.set".to_string();
            let sheet = self.sheet.0;
            let cell = crate::cell_at(&self.cell.0, &id)?;
            let code = self.code.0.clone();
            if code.chars().count() > MAX_PYTHON_CHARS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the code of a Python cell is at most {MAX_PYTHON_CHARS} characters"),
                });
            }
            // The **way** the cell gives back: what the caller says, or
            // the way of a value.
            let output = match &self.output {
                Some(output) if !output.0.trim().is_empty() => {
                    let Some(output) = Output::of_name(&output.0) else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{}` is not the way a Python cell gives back: it gives back a value or an object",
                                output.0.trim()
                            ),
                        });
                    };
                    output
                }
                _ => Output::Value,
            };
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            let mut cells = crate::sheet_cells_mut(node);
            let mut entry = cells.get(cell).cloned().unwrap_or_default();
            entry.python = Some(Python { code, output });
            // The tree does not run Python: the cell waits.
            entry.value = Some(crate::formula::Value::Error("#BLOCKED!".to_string()));
            entry.formula = None;
            cells.set_entry(cell, entry);
            node.data["cells"] = crate::cells_into(&cells);
            Ok(Outcome::changed(format!("the cell {} holds Python", cell.to_text()))
                .with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "output": output.name(),
                })))

        }
    }

    /// The **way** a **Python cell** gives back: a value or an object.
    ///
    /// Without a way given, the cell switches to the other one. The
    /// cell keeps its **code**, and a result of the old way goes: the
    /// cell shows `#BLOCKED!` until something runs it again.
    grid.python.output {
        area: "grid",
        layer: "grid",
        icon: "code",
        mutates,
        undoable,
        params: {
            /// The sheet the cell is on.
            sheet: NodeRef,
            /// The cell's address.
            cell: Text,
            /// The way the cell gives back: `value` or `object`.
            mode: Option<Text>,
        },
        run: {
            let id = "grid.python.output".to_string();
            let sheet = self.sheet.0;
            let cell = crate::cell_at(&self.cell.0, &id)?;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            let cells = crate::cells_of(node);
            let entry = cells.get(cell).cloned();
            let Some(python) = entry.and_then(|entry| entry.python.clone()) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the cell {} holds no Python", cell.to_text()),
                });
            };
            // The **way**: what the caller says, or the other one.
            let output = match &self.mode {
                Some(mode) if !mode.0.trim().is_empty() => {
                    let Some(output) = Output::of_name(&mode.0) else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{}` is not the way a Python cell gives back: it gives back a value or an object",
                                mode.0.trim()
                            ),
                        });
                    };
                    output
                }
                _ => python.output.other(),
            };
            let Some(node) = session.document_mut()?.node_mut(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            let mut cells = crate::sheet_cells_mut(node);
            let mut entry = cells.get(cell).cloned().unwrap_or_default();
            entry.python = Some(Python { code: python.code, output });
            // A result of the old way goes: the cell waits.
            entry.value = Some(crate::formula::Value::Error("#BLOCKED!".to_string()));
            cells.set_entry(cell, entry);
            node.data["cells"] = crate::cells_into(&cells);
            Ok(Outcome::changed(format!("the cell {} gives back an {}", cell.to_text(), output.name()))
                .with_data(json!({
                    "sheet": sheet,
                    "cell": cell.to_text(),
                    "output": output.name(),
                })))

        }
    }
}
