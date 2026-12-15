//! **Per-model generation parameters**, and the **cost estimate**.
//!
//! A generation names a model, and a model takes parameters: what the
//! upstream calls the model's generation parameters — the number of
//! images, the seconds of video — and those parameters decide what the
//! generation **costs**. The price is a **table the kit carries**, in the
//! SDK's [`craftkit_sdk::prices`] module, and the estimate is read from
//! it before anything is asked for.
//!
//! # What the port found
//!
//! - **The estimate is read from data, not asked for over the network.**
//!   The upstream asks a service for the cost of a request; the tree makes
//!   no outbound call and holds no credential, so the price is a table of
//!   rows and the estimate is arithmetic over a row.
//! - **A model the table has no price for is refused by name.** There is
//!   no default price and no zero.
//! - **A parameter is the model's unit, and the other kind is refused by
//!   name.** An image model is counted in images and a video or audio
//!   model in seconds; sending the count of a second model is refused
//!   rather than ignored.
//! - **The parameters a generation carries are kept in the document's own
//!   data**, keyed by the generation's task, the way the clipboard is
//!   kept. A generation that is not there is refused by name.
//!
//! # What it does not do
//!
//! - **There is no outbound call and no credential.** The estimate is a
//!   rule over the table.
//! - **The upstream's parameters that do not change the cost are not
//!   carried**: the aspect ratio, the resolution and the quality of a
//!   request are not parameters of the estimate here.

use craftkit_derive::Command;

use craftkit_sdk::prices::ModelPrice;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Number, Outcome, Session, Text};

/// The key the generations' parameters are kept under in the document's
/// own data.
const GENERATIONS_KEY: &str = "art.generations";

/// The row of the price table for a model, and a refusal by name when the
/// table has no price for it.
fn priced(model: &str, command: &str) -> Result<&'static ModelPrice, EngineError> {
    ModelPrice::lookup(model).ok_or_else(|| EngineError::Failed {
        id: command.to_string(),
        message: format!("the price table has no price for the model `{model}`"),
    })
}

/// A whole number of units above zero, or a refusal.
fn units(value: Number, unit: &str, command: &str) -> Result<u64, EngineError> {
    let number = value.0;
    if !number.is_finite() || number <= 0.0 || number.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("a generation of {unit}s is a whole number above zero, and this is {number}"),
        });
    }
    Ok(number as u64)
}

/// **Set** the per-model parameters of a generation.
#[derive(Command)]
#[command(
    id = "art.generate.parameters",
    label = "Generation parameters",
    area = "art",
    layer = "art",
    icon = "sliders",
    mutates,
    undoable
)]
pub struct GenerateParameters {
    /// The generation: the task its `art.generate` opened.
    pub task: Number,
    /// The model the generation is for.
    pub model: Text,
    /// The number of units: images for an image model, generations for a
    /// splat. Not for a model counted in seconds.
    pub count: Option<Number>,
    /// How many seconds a video or audio model runs for. Not for a model
    /// counted in images or generations.
    pub seconds: Option<Number>,
}

impl GenerateParameters {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.generate.parameters";
        let task = crate::whole(self.task, ID, "a task number")?;
        let Some(found) = session.tasks().task(task) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no generation `{task}`"),
            });
        };
        if found.kind != "artcraft.generate" {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("the task `{task}` is not a generation"),
            });
        }
        let model = self.model.0.trim().to_string();
        let row = priced(&model, ID)?;
        let (units, parameter) = match (row.counted_in_seconds(), &self.count, &self.seconds) {
            (true, None, Some(seconds)) => (units(*seconds, row.unit, ID)?, "seconds"),
            (true, Some(_), _) => {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!(
                        "the model `{model}` is counted in seconds, and a count of images is not one of its parameters"
                    ),
                });
            }
            (true, None, None) => (1, "seconds"),
            (false, Some(count), None) => (units(*count, row.unit, ID)?, "count"),
            (false, _, Some(_)) => {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!(
                        "the model `{model}` is counted in {}s, and a number of seconds is not one of its parameters",
                        row.unit
                    ),
                });
            }
            (false, None, None) => (1, "count"),
        };
        let cents =
            row.estimate(units).map_err(|message| EngineError::Failed { id: ID.to_string(), message })?;
        let parameters = json!({ parameter: units });
        let record = json!({ "model": model, "kind": row.kind, "unit": row.unit, "parameters": parameters });
        {
            let document = session.document_mut()?;
            if !document.data[GENERATIONS_KEY].is_object() {
                document.data[GENERATIONS_KEY] = json!({});
            }
            if let Some(map) = document.data[GENERATIONS_KEY].as_object_mut() {
                map.insert(task.to_string(), record.clone());
            }
        }
        Ok(Outcome::changed(format!(
            "the generation {task} is for the model `{model}` and is estimated at {cents} cents"
        ))
        .with_data(json!({
            "task": task,
            "model": model,
            "kind": row.kind,
            "unit": row.unit,
            "parameters": record["parameters"],
            "cents": cents,
        })))
    }
}

/// **Estimate** what a generation costs, from the price table.
#[derive(Command)]
#[command(
    id = "art.generate.estimate",
    label = "Estimate generation",
    area = "art",
    layer = "art",
    icon = "list"
)]
pub struct GenerateEstimate {
    /// The model asked for.
    pub model: Text,
    /// The number of units: images for an image model, generations for a
    /// splat. Not for a model counted in seconds.
    pub count: Option<Number>,
    /// How many seconds a video or audio model runs for. Not for a model
    /// counted in images or generations.
    pub seconds: Option<Number>,
}

impl GenerateEstimate {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.generate.estimate";
        let _ = session;
        let model = self.model.0.trim().to_string();
        let row = priced(&model, ID)?;
        let units = match (row.counted_in_seconds(), &self.count, &self.seconds) {
            (true, None, Some(seconds)) => units(*seconds, row.unit, ID)?,
            (true, Some(_), _) => {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!(
                        "the model `{model}` is counted in seconds, and a count of images is not one of its parameters"
                    ),
                });
            }
            (true, None, None) => 1,
            (false, Some(count), None) => units(*count, row.unit, ID)?,
            (false, _, Some(_)) => {
                return Err(EngineError::Failed {
                    id: ID.to_string(),
                    message: format!(
                        "the model `{model}` is counted in {}s, and a number of seconds is not one of its parameters",
                        row.unit
                    ),
                });
            }
            (false, None, None) => 1,
        };
        let cents =
            row.estimate(units).map_err(|message| EngineError::Failed { id: ID.to_string(), message })?;
        Ok(Outcome::new(format!(
            "a `{model}` generation of {units} {}(s) is estimated at {cents} cents",
            row.unit
        ))
        .with_data(json!({
            "model": model,
            "kind": row.kind,
            "unit": row.unit,
            "units": units,
            "cents": cents,
        })))
    }
}
