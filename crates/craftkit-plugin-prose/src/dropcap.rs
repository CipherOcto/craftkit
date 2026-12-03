//! The **drop cap** of a paragraph.
//!
//! A paragraph may open with a **cap**: a big letter, dropped into the
//! text or hung in the margin, that stands for the lines beside it.
//!
//! # The rules
//!
//! - A cap has **lines**: how many lines of the paragraph it stands
//!   in. It is from **one** to **ten**, and a number outside that is
//!   **refused** — the tree clamps it and says nothing.
//! - A cap has a **position**: `dropped`, which stands the letter in
//!   the text, or `margin`, which hangs it in the margin. The tree's
//!   own is `dropped`.
//! - A cap has a **distance**: how far the letter stands from the
//!   text, in points, from **zero** to a yard and a half. A distance
//!   outside that is refused.
//! - A cap may have a **font** of its own, and a cap without one
//!   stands in the font of the text it caps.
//! - **A cap with no lines is no cap.** The lines are what make the
//!   cap, and a paragraph that has no cap says so: the cap is
//!   **absent**, and not a cap of no lines.
//!
//! The tree **draws nothing**: a cap is a fact, and the front end that
//! draws the page draws the letter.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// The **most** lines a cap may stand in.
pub const MAX_DROP_CAP_LINES: f64 = 10.0;

/// The **most** a cap may stand from the text, in points.
pub const MAX_DROP_CAP_DISTANCE: f64 = 1584.0;

/// The **positions** a cap may have: the tree's own.
pub const POSITIONS: [&str; 2] = ["dropped", "margin"];

/// The **cap** of a block, if it has one.
pub fn drop_cap_of(node: &Node) -> Option<Json> {
    let cap = node.data.get("drop_cap")?;
    let lines = cap.get("lines").and_then(|lines| lines.as_f64())?;
    if lines <= 0.0 {
        return None;
    }
    Some(cap.clone())
}

/// The **position** a name says, if it is one of the tree's.
fn position_of(name: &str, id: &str) -> Result<&'static str, EngineError> {
    POSITIONS.iter().find(|position| position.eq_ignore_ascii_case(name.trim())).copied().ok_or_else(|| {
        EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no position `{name}`: the positions are {}", POSITIONS.join(", ")),
        }
    })
}

/// The **paragraph** a command is about, and its node.
fn the_paragraph(session: &Session, block: u64, id: &str) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(block) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no node `{block}`"),
        });
    };
    if node.kind != "prose.block.paragraph" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{block}` is a `{}` and not a paragraph", node.kind),
        });
    }
    Ok(node.clone())
}

commands! {
    /// **Set** the **drop cap** of a paragraph.
    ///
    /// The cap stands in the **lines** that are named — from one to ten
    /// — and it is `dropped` into the text unless a **position** says
    /// otherwise, and it stands **distance** points from the text unless
    /// a distance is named, and it stands in the font of the text unless
    /// a **font** is named.
    ///
    /// **A cap with no lines is no cap**: when the lines are not named
    /// the cap is taken away, and naming a position, a distance or a
    /// font with no lines is refused.
    prose.block.paragraph.dropcap {
        area: "prose",
        layer: "prose",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The paragraph.
            block: NodeRef,
            /// The **lines** the cap stands in, from one to ten.
            ///
            /// Without them the cap is taken away.
            lines: Option<Number>,
            /// Where the cap stands: `dropped` or `margin`.
            position: Option<Text>,
            /// How far the cap stands from the text, in points.
            distance: Option<Number>,
            /// The **font** the cap stands in.
            ///
            /// An empty font takes the font of the cap away, and the cap
            /// stands in the font of the text.
            font: Option<Text>,
        },
        run: {
            let id = "prose.block.paragraph.dropcap".to_string();
            let block = self.block.0;
            the_paragraph(session, block, &id)?;
            // The **lines**: the cap stands in them, and without them
            // there is no cap.
            let lines = match &self.lines {
                Some(lines) => {
                    let lines = lines.0;
                    if !lines.is_finite() || lines < 1.0 || lines > MAX_DROP_CAP_LINES {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "{lines} is not the lines of a cap: it is a whole number from one to {MAX_DROP_CAP_LINES}"
                            ),
                        });
                    }
                    if lines.fract() != 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("{lines} is not the lines of a cap: it is a whole number"),
                        });
                    }
                    Some(lines)
                }
                None => None,
            };
            if lines.is_none() && (self.position.is_some() || self.distance.is_some() || self.font.is_some()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a cap with no lines is no cap: the lines are what make it".to_string(),
                });
            }
            // The **position**, the **distance** and the **font**.
            let position = match &self.position {
                Some(position) => position_of(&position.0, &id)?,
                None => "dropped",
            };
            let distance = match &self.distance {
                Some(distance) => {
                    let distance = distance.0;
                    if !distance.is_finite() || !(0.0..=MAX_DROP_CAP_DISTANCE).contains(&distance) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "{distance} is not the distance of a cap: it is a number of points from zero to {MAX_DROP_CAP_DISTANCE}"
                            ),
                        });
                    }
                    Some(distance)
                }
                None => None,
            };
            let font = match &self.font {
                Some(font) => {
                    let font = font.0.trim().to_string();
                    if font.is_empty() { None } else { Some(font) }
                }
                None => None,
            };
            let Some(node) = session.document_mut()?.node_mut(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{block}`"),
                });
            };
            let Some(lines) = lines else {
                node.data.as_object_mut().map(|map| map.remove("drop_cap"));
                return Ok(Outcome::changed(format!("the paragraph `{block}` has no drop cap"))
                    .with_data(json!({ "block": block, "drop_cap": Json::Null })));
            };
            let mut cap = json!({ "lines": lines, "position": position });
            if let Some(distance) = distance {
                cap["distance"] = json!(distance);
            }
            if let Some(font) = font {
                cap["font"] = json!(font);
            }
            node.data["drop_cap"] = cap.clone();
            Ok(Outcome::changed(format!("the paragraph `{block}` has a drop cap in {lines} lines"))
                .with_data(json!({ "block": block, "drop_cap": cap })))

        }
    }

    /// **Read** the **drop cap** of a paragraph.
    ///
    /// The cap is read back as it was written: the lines it stands in,
    /// where it stands, how far it stands from the text and the font it
    /// stands in — and nothing at all when the paragraph has no cap.
    prose.block.paragraph.dropcap.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The paragraph.
            block: NodeRef,
        },
        run: {
            let id = "prose.block.paragraph.dropcap.read".to_string();
            let block = self.block.0;
            let node = the_paragraph(session, block, &id)?;
            let cap = drop_cap_of(&node);
            Ok(Outcome::new(match &cap {
                Some(cap) => {
                    let lines = cap.get("lines").and_then(|lines| lines.as_f64()).unwrap_or(0.0);
                    format!("the paragraph `{block}` has a drop cap in {lines} lines")
                }
                None => format!("the paragraph `{block}` has no drop cap"),
            })
            .with_data(json!({ "block": block, "drop_cap": cap })))

        }
    }
}
