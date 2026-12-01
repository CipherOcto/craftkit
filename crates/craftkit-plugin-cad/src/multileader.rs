//! The **leader**: the line that points at a thing, and the **heads**
//! it carries.
//!
//! A leader is one line and one head. A **multileader** carries more
//! than one head, and it joins them with **its own geometry**: every
//! head is joined to the same **landing**, and the landing is joined
//! to the place the leader points at.
//!
//! # The rules
//!
//! - **A multileader carries more than one head.** One head is a
//!   leader, and a leader is not a multileader.
//! - **A head has a place and a text.** A head that says nothing is
//!   not a head.
//! - **The landing is derived.** It is above the place the leader
//!   points at, by the tree's own rise, and it is not written down.
//! - **The geometry is the multileader's own.** The lines from the
//!   landing to the heads are worked out from the landing and the
//!   heads, and they are not stored.
//!
//! # What the port found
//!
//! - **The upstream's multileader has a style of its own** — a
//!   landing, a content, a leader line, a text and a block of its own
//!   — and its heads may be points, blocks or texts. Here a head is a
//!   **place and a text**, and the lines that join them are the
//!   multileader's own geometry.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The **rise** of the landing: how far above the place the leader
/// points at the landing is.
const RISE: f64 = 4.0;

/// A **head** of a multileader: where it is and what it says.
#[derive(Clone)]
pub(crate) struct Head {
    /// Where the head is.
    pub at: (f64, f64),
    /// What it says.
    pub text: String,
}

/// The **heads** of a multileader, as its geometry holds them.
pub(crate) fn heads_of(geometry: &Json) -> Vec<Head> {
    let Some(list) = geometry.get("heads").and_then(|heads| heads.as_array()) else {
        return Vec::new();
    };
    let mut heads: Vec<Head> = Vec::with_capacity(list.len());
    for one in list {
        let (Some(x), Some(y)) = (
            one.get("at").and_then(|at| at.get("x")).and_then(|x| x.as_f64()),
            one.get("at").and_then(|at| at.get("y")).and_then(|y| y.as_f64()),
        ) else {
            continue;
        };
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        let text = one.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string();
        heads.push(Head { at: (x, y), text });
    }
    heads
}

/// The **landing** of a multileader: above the place it points at, by
/// the tree's own rise.
pub(crate) fn landing_of(origin: (f64, f64)) -> (f64, f64) {
    (origin.0, origin.1 + RISE)
}

/// A **point**, read from the caller's JSON.
fn point_of(value: &Json, id: &str, what: &str) -> Result<(f64, f64), EngineError> {
    let x = value.get("x").and_then(|x| x.as_f64());
    let y = value.get("y").and_then(|y| y.as_f64());
    match (x, y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok((x, y)),
        _ => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a point in the world's units"),
        }),
    }
}

/// The **heads** of a caller's JSON.
fn heads_of_call(value: &Json, id: &str) -> Result<Vec<Head>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the heads of a multileader are a list of heads".to_string(),
        });
    };
    let mut heads: Vec<Head> = Vec::with_capacity(list.len());
    for one in list {
        let at = one.get("at").ok_or_else(|| EngineError::Failed {
            id: id.to_string(),
            message: "a head has a place".to_string(),
        })?;
        let at = point_of(at, id, "the place of a head")?;
        let text = one.get("text").and_then(|text| text.as_str()).unwrap_or_default();
        if text.trim().is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a head that says nothing is not a head".to_string(),
            });
        }
        heads.push(Head { at, text: text.to_string() });
    }
    if heads.len() < 2 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a multileader carries more than one head, and this one carries one".to_string(),
        });
    }
    Ok(heads)
}

commands! {
    /// **Add** a **multileader** to a block.
    ///
    /// The multileader points at **one** place and carries **more than
    /// one head**, and every head is joined to the same landing.
    cad.entity.multileader.add {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The block it goes in.
            block: NodeRef,
            /// What to call it.
            name: Text,
            /// The place it **points at**.
            at: Json,
            /// The **heads** it carries: `[ { "at": …, "text": … }, … ]`.
            heads: Json,
        },
        run: {
            let id = "cad.entity.multileader.add".to_string();
            let origin = point_of(&self.at, &id, "the place it points at")?;
            let heads = heads_of_call(&self.heads, &id)?;
            // The **landing** is above the place it points at, and it is
            // worked out: it is not written down.
            let landing = landing_of(origin);
            for head in &heads {
                if (head.at.0 - landing.0).abs() < f64::EPSILON && (head.at.1 - landing.1).abs() < f64::EPSILON {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a head at the landing has no line of its own".to_string(),
                    });
                }
            }
            let heads: Vec<Json> = heads
                .iter()
                .map(|head| json!({ "at": { "x": head.at.0, "y": head.at.1 }, "text": head.text }))
                .collect();
            let geometry = json!({
                "at": { "x": origin.0, "y": origin.1 },
                "heads": heads,
            });
            let entity = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.entity.multileader",
                geometry,
                "cad.entity.multileader.add",
            )?;
            Ok(Outcome::changed(format!("added the multileader `{}`", self.name.0))
                .with_data(json!({
                    "id": entity,
                    "name": self.name.0,
                    "heads": heads.len(),
                    "landing": { "x": landing.0, "y": landing.1 },
                })))

        }
    }
}
