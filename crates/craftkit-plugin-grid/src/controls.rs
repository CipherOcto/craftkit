//! The **form controls**: the buttons, the sliders and the spin
//! buttons of a sheet.
//!
//! A control is a **node** of its own under the sheet it is on, and it
//! holds what it is: a button holds its caption and the command it
//! runs, and a slider or a spin button holds the whole number it
//! stands for, the bounds it holds it in, and the cell the number is
//! written to.
//!
//! **Pressing a button runs the command it carries.** That is the whole
//! of it: the button names a command of the tree and the parameters it
//! runs with, and pressing it runs that command and hands back what it
//! answered.
//!
//! A value that is **out of range is refused** and not clamped: a
//! number the user did not ask for is not a number the tree may
//! quietly choose.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session, Text};

/// The **kinds** of control the tree knows.
pub const KINDS: [&str; 3] = ["button", "slider", "spin"];

/// The **most** a control's number may be.
///
/// The number a slider or a spin button holds is a whole number, and it
/// is not bigger than this.
pub const MAX_CONTROL_VALUE: f64 = 30_000.0;

/// The **kind** of a control, as the tree names it.
fn kind_of(text: &str) -> Option<&'static str> {
    let lower = text.trim().to_lowercase();
    let name = match lower.as_str() {
        "spinbutton" | "spin_button" => "spin",
        other => other,
    };
    if !KINDS.contains(&name) {
        return None;
    }
    Some(match name {
        "button" => "button",
        "slider" => "slider",
        _ => "spin",
    })
}

/// The **sheet** a control is on.
fn sheet_of(session: &Session, control: u64) -> Option<u64> {
    session
        .document()
        .walk()
        .filter(|node| node.kind == "grid.sheet")
        .find(|node| node.children.iter().any(|child| child.id == control))
        .map(|node| node.id)
}

/// The **bounds** of a slider or a spin button: the least, the most, the
/// step and the value it holds.
///
/// A number that is not a whole number, a bound that is out of order
/// and a value that is not on the step are all refused, and the reason
/// says which of them it is.
fn bounds_of(
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    id: &str,
) -> Result<(f64, f64, f64, f64), EngineError> {
    let whole = |number: f64| number.fract() == 0.0 && number.is_finite();
    if !whole(min) || !whole(max) || !whole(step) || !whole(value) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a control holds whole numbers".to_string(),
        });
    }
    if min < 0.0 || max > MAX_CONTROL_VALUE {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("a control holds a number from 0 to {}", MAX_CONTROL_VALUE as u64),
        });
    }
    if min >= max {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the least value of a control is below its most".to_string(),
        });
    }
    if step < 1.0 || step > max - min {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the step of a control is between 1 and the span of its bounds".to_string(),
        });
    }
    if value < min || value > max {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the value of a control is between {min} and {max}"),
        });
    }
    if ((value - min) / step).fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the value of a control is on the step of {step}"),
        });
    }
    Ok((min, max, step, value))
}

/// The **data** of a control, as the node holds it.
fn data_of(node: &craftkit_sdk::Node) -> Json {
    node.data.clone()
}

commands! {
    /// **Add** a **form control** to a sheet.
    ///
    /// A **button** holds a caption and, at most, the command it runs.
    /// A **slider** or a **spin button** holds a whole number between
    /// its bounds, on its step, and the cell that number is written to.
    ///
    /// A kind that the tree does not know is refused by name, and so is
    /// a number that is out of its bounds: the tree refuses what it
    /// cannot make sense of, and it does not clamp it.
    grid.control.add {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The sheet it goes on.
            sheet: NodeRef,
            /// The kind of control: `button`, `slider` or `spin`.
            kind: Text,
            /// The cell it stands at. Without it, it stands nowhere.
            at: Option<Text>,
            /// What to call it. Without it, the kind and the number of
            /// the controls of the sheet.
            name: Option<Text>,
            /// The caption of a button.
            text: Option<Text>,
            /// The value of a slider or a spin button.
            value: Option<Number>,
            /// The least value it may hold. Without it, 0.
            min: Option<Number>,
            /// The most value it may hold. Without it, 100.
            max: Option<Number>,
            /// The step it holds its value on. Without it, 1.
            step: Option<Number>,
            /// The cell its value is written to.
            link: Option<Text>,
            /// The command a button runs.
            command: Option<Text>,
            /// The parameters of that command.
            action_params: Option<Json>,
        },
        run: {
            let id = "grid.control.add".to_string();
            let sheet = self.sheet.0;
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
            let Some(kind) = kind_of(&self.kind.0) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "`{}` is not a kind of control: a control is a button, a slider or a spin button",
                        self.kind.0.trim()
                    ),
                });
            };
            // The **place** of the control: the cell it stands at, if it
            // stands at one.
            let at = match &self.at {
                Some(at) if !at.0.trim().is_empty() => {
                    crate::cell_at(&at.0, &id)?;
                    Some(at.0.trim().to_string())
                }
                _ => None,
            };
            // The **numbers** of a slider or a spin button.
            let mut numbers = json!({});
            if kind == "button" {
                let given = self.value.is_some()
                    || self.min.is_some()
                    || self.max.is_some()
                    || self.step.is_some();
                if given {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a button holds no number".to_string(),
                    });
                }
            } else {
                let min = self.min.as_ref().map(|number| number.0).unwrap_or(0.0);
                let max = self.max.as_ref().map(|number| number.0).unwrap_or(100.0);
                let step = self.step.as_ref().map(|number| number.0).unwrap_or(1.0);
                let value = self.value.as_ref().map(|number| number.0).unwrap_or(min);
                let (min, max, step, value) = bounds_of(min, max, step, value, &id)?;
                numbers = json!({
                    "min": min,
                    "max": max,
                    "step": step,
                    "value": value,
                });
            }
            // The **cell** the value is written to.
            let link = match &self.link {
                Some(link) if !link.0.trim().is_empty() => {
                    crate::cell_at(&link.0, &id)?;
                    Some(link.0.trim().to_string())
                }
                _ => None,
            };
            // The **action** of a button: the command it runs, and the
            // parameters it runs it with.
            let mut action = Json::Null;
            if let Some(command) = &self.command {
                let command = command.0.trim().to_string();
                if !command.is_empty() {
                    if session.registry().get(&command).is_none() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`{command}` is not a command"),
                        });
                    }
                    let params = self.action_params.clone().unwrap_or_else(|| json!({}));
                    if !params.is_object() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the parameters of a command are an object".to_string(),
                        });
                    }
                    action = json!({ "command": command, "params": params });
                }
            }
            // The **name** of the control: what the caller names it, or
            // the kind and the number of the controls of the sheet.
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => {
                    let count = node.children.iter().filter(|child| child.kind == "grid.control").count();
                    format!("{kind} {}", count + 1)
                }
            };
            let mut data = json!({
                "kind": kind,
                "name": name,
                "text": self.text.as_ref().map(|text| text.0.trim().to_string()).unwrap_or_default(),
                "at": at,
                "link": link,
                "action": action,
            });
            if let Some(map) = numbers.as_object() {
                for (key, value) in map {
                    data[key] = value.clone();
                }
            }
            let control = session.document_mut()?.add_node_with_under(
                Some(sheet),
                name.clone(),
                "grid.control",
                None,
                data,
            );
            Ok(Outcome::changed(format!("added the control `{name}`"))
                .with_data(json!({ "id": control, "sheet": sheet, "kind": kind })))

        }
    }

    /// The **controls** of a sheet.
    grid.control.list {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The sheet whose controls are read.
            sheet: NodeRef,
        },
        run: {
            let id = "grid.control.list".to_string();
            let sheet = self.sheet.0;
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
            let controls: Vec<Json> = node
                .children
                .iter()
                .filter(|child| child.kind == "grid.control")
                .map(|child| {
                    json!({
                        "id": child.id,
                        "kind": child.data.get("kind").cloned().unwrap_or(Json::Null),
                        "name": child.name,
                        "text": child.data.get("text").cloned().unwrap_or(Json::Null),
                        "at": child.data.get("at").cloned().unwrap_or(Json::Null),
                        "link": child.data.get("link").cloned().unwrap_or(Json::Null),
                        "value": child.data.get("value").cloned().unwrap_or(Json::Null),
                        "min": child.data.get("min").cloned().unwrap_or(Json::Null),
                        "max": child.data.get("max").cloned().unwrap_or(Json::Null),
                        "step": child.data.get("step").cloned().unwrap_or(Json::Null),
                        "action": child.data.get("action").cloned().unwrap_or(Json::Null),
                    })
                })
                .collect();
            Ok(Outcome::new(format!("{} control(s)", controls.len()))
                .with_data(json!({ "sheet": sheet, "controls": controls })))

        }
    }

    /// **Change** a **form control**.
    ///
    /// The **value** of a slider or a spin button is written to the cell
    /// it is linked to, if it is linked to one.
    ///
    /// A value that is out of its bounds is refused and not clamped, and
    /// a command that is not a command is refused by name.
    grid.control.set {
        area: "grid",
        layer: "grid",
        icon: "edit",
        mutates,
        undoable,
        params: {
            /// The control that changes.
            control: NodeRef,
            /// The value of a slider or a spin button.
            value: Option<Number>,
            /// The caption of a button.
            text: Option<Text>,
            /// The least value it may hold.
            min: Option<Number>,
            /// The most value it may hold.
            max: Option<Number>,
            /// The step it holds its value on.
            step: Option<Number>,
            /// The cell its value is written to.
            link: Option<Text>,
            /// The command a button runs.
            command: Option<Text>,
            /// The parameters of that command.
            action_params: Option<Json>,
            /// What to call it.
            name: Option<Text>,
        },
        run: {
            let id = "grid.control.set".to_string();
            let control = self.control.0;
            let Some(node) = session.document().node(control) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no control `{control}`"),
                });
            };
            if node.kind != "grid.control" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{control}` is not a control"),
                });
            }
            let data = data_of(node);
            let kind = data.get("kind").and_then(Json::as_str).unwrap_or("button").to_string();
            let number = |name: &str| data.get(name).and_then(Json::as_f64);
            // The **numbers** of a slider or a spin button.
            let mut numbers = json!({});
            if kind == "button" {
                if self.value.is_some() || self.min.is_some() || self.max.is_some() || self.step.is_some()
                {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a button holds no number".to_string(),
                    });
                }
            } else {
                let min = self.min.as_ref().map(|value| value.0).or(number("min")).unwrap_or(0.0);
                let max = self.max.as_ref().map(|value| value.0).or(number("max")).unwrap_or(100.0);
                let step = self.step.as_ref().map(|value| value.0).or(number("step")).unwrap_or(1.0);
                let value =
                    self.value.as_ref().map(|value| value.0).or(number("value")).unwrap_or(min);
                let (min, max, step, value) = bounds_of(min, max, step, value, &id)?;
                numbers = json!({ "min": min, "max": max, "step": step, "value": value });
            }
            // The **cell** the value is written to.
            let link = match &self.link {
                Some(link) if !link.0.trim().is_empty() => {
                    crate::cell_at(&link.0, &id)?;
                    Some(link.0.trim().to_string())
                }
                _ => data
                    .get("link")
                    .and_then(Json::as_str)
                    .map(|link| link.to_string()),
            };
            // The **action** of a button.
            let mut action = data.get("action").cloned().unwrap_or(Json::Null);
            if let Some(command) = &self.command {
                let command = command.0.trim().to_string();
                if command.is_empty() {
                    action = Json::Null;
                } else {
                    if session.registry().get(&command).is_none() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("`{command}` is not a command"),
                        });
                    }
                    let params = self.action_params.clone().unwrap_or_else(|| json!({}));
                    if !params.is_object() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the parameters of a command are an object".to_string(),
                        });
                    }
                    action = json!({ "command": command, "params": params });
                }
            }
            // The **caption** and the **name**.
            let text = match &self.text {
                Some(text) => text.0.trim().to_string(),
                _ => data.get("text").and_then(Json::as_str).unwrap_or("").to_string(),
            };
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => node.name.clone(),
            };
            let mut new_data = data;
            if let Some(map) = new_data.as_object_mut() {
                map.insert("kind".to_string(), json!(kind));
                map.insert("text".to_string(), json!(text));
                map.insert(
                    "link".to_string(),
                    link.clone().map(Json::String).unwrap_or(Json::Null),
                );
                map.insert("action".to_string(), action.clone());
                if let Some(numbers) = numbers.as_object() {
                    for (key, value) in numbers {
                        map.insert(key.clone(), value.clone());
                    }
                }
            }
            // The **control** and the **linked cell** are one state: the
            // undo takes both back together.
            let written = link
                .as_deref()
                .and_then(|link| numbers.get("value").and_then(Json::as_f64).map(|value| (link, value)));
            session
                .batch(|session| {
                    let Some(node) = session.document_mut()?.node_mut(control) else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("there is no control `{control}`"),
                        });
                    };
                    node.data = new_data.clone();
                    node.name = name.clone();
                    // The **value** is written to the linked cell.
                    if kind != "button"
                        && let Some((link, value)) = written
                    {
                        let Some(sheet) = sheet_of(session, control) else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "the control is on no sheet".to_string(),
                            });
                        };
                        session.execute(
                            "grid.cell.set",
                            &json!({ "sheet": sheet, "cell": link, "value": value }),
                        )?;
                    }
                    Ok(())
                })
                .map_err(|error| {
                    EngineError::Failed {
                        id: id.clone(),
                        message: format!("the control cannot be changed: {error}"),
                    }
                })?;
            Ok(Outcome::changed(format!("changed the control `{name}`"))
                .with_data(json!({ "id": control, "name": name, "action": action })))

        }
    }

    /// **Press** a **button**: run the command it carries.
    ///
    /// The command the button names is run with the parameters it
    /// carries, and what it answered is what the press answers. The
    /// press and the command it runs are **one state**: the undo takes
    /// both back together.
    ///
    /// A control that is not a button is not pressed, and a button that
    /// carries no command is refused by name.
    grid.control.press {
        area: "grid",
        layer: "grid",
        icon: "play",
        mutates,
        undoable,
        params: {
            /// The button that is pressed.
            control: NodeRef,
        },
        run: {
            let id = "grid.control.press".to_string();
            let control = self.control.0;
            let Some(node) = session.document().node(control) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no control `{control}`"),
                });
            };
            if node.kind != "grid.control" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{control}` is not a control"),
                });
            }
            let data = data_of(node);
            let kind = data.get("kind").and_then(Json::as_str).unwrap_or("");
            if kind != "button" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a `{kind}` is not pressed: only a button is"),
                });
            }
            let action = data.get("action").cloned().unwrap_or(Json::Null);
            let Some(command) = action.get("command").and_then(Json::as_str) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the button carries no command".to_string(),
                });
            };
            let command = command.to_string();
            let params = action.get("params").cloned().unwrap_or_else(|| json!({}));
            let outcome = session.batch(|session| session.execute(&command, &params)).map_err(|error| {
                EngineError::Failed {
                    id: id.clone(),
                    message: format!("the button runs `{command}`, and it failed: {error}"),
                }
            })?;
            Ok(Outcome::changed(format!("the button ran `{command}`")).with_data(json!({
                "id": control,
                "command": command,
                "message": outcome.message,
                "answer": outcome.data,
            })))

        }
    }
}
