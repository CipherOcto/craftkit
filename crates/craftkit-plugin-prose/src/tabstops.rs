//! The **tab stops** of a paragraph, and the **leaders** they carry.
//!
//! A paragraph has **tab stops**: places where a tab takes the text to.
//! A stop may carry a **leader** — a line drawn between the text and
//! the stop, so that the eye may follow it: a row of dots, a row of
//! dashes, an underscore, or a row of middle dots.
//!
//! # The rules
//!
//! - A stop is at a **position** in points, counted from the
//!   paragraph's own **left indent** — the edge the text stands on.
//! - A stop has an **alignment**: `left`, `centre`, `right`, `decimal`
//!   or `bar`. `decimal` stands the text on the decimal point of the
//!   number, and `bar` draws a vertical line at the stop.
//! - A stop has a **leader**: `none`, `dots`, `dashes`, `underscore` or
//!   `middle_dot`. A stop without a leader reports `none`, and
//!   nothing is drawn for it.
//! - A stop **past the measure** of the paragraph is **refused**. The
//!   measure is the width of the page's text, less the indents the
//!   paragraph has, and it is **derived**: it is never stored.
//! - Two stops **closer than half a point** are the same stop: the
//!   second one replaces the first.
//!
//! # What the tree does not do
//!
//! The tree **draws nothing**. A leader is a **fact** — the name of
//! the line that is to be drawn — and the front end that draws the
//! page is the one that draws it. This battery says what the leader
//! is and where the stop stands, and nothing more.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Session, Text};

use crate::page::Page;

/// The **most** tab stops a paragraph may carry.
pub const MAX_TAB_STOPS: usize = 64;

/// The **alignments** a tab stop may have.
pub const TAB_ALIGNMENTS: [&str; 5] = ["left", "centre", "right", "decimal", "bar"];

/// The **leaders** a tab stop may carry.
pub const TAB_LEADERS: [&str; 5] = ["none", "dots", "dashes", "underscore", "middle_dot"];

/// Two stops closer than this, in points, are the **same** stop.
const STOP_EPSILON: f64 = 0.5;

/// The **tab stops** of a block, as they are kept.
pub fn stops_of(node: &Node) -> Vec<Json> {
    node.data.get("tab_stops").and_then(|stops| stops.as_array()).cloned().unwrap_or_default()
}

/// The **position** of a stop, in points.
fn position_of(stop: &Json) -> f64 {
    stop.get("position").and_then(|position| position.as_f64()).unwrap_or(0.0)
}

/// The **alignment** a name says, if it is one of the tree's.
fn alignment_of(text: &str) -> Option<&'static str> {
    match text.trim().to_ascii_lowercase().as_str() {
        "left" => Some("left"),
        "centre" | "center" => Some("centre"),
        "right" => Some("right"),
        "decimal" => Some("decimal"),
        "bar" => Some("bar"),
        _ => None,
    }
}

/// The **leader** a name says, if it is one of the tree's.
fn leader_of(text: &str) -> Option<&'static str> {
    match text.trim().to_ascii_lowercase().as_str() {
        "none" => Some("none"),
        "dots" | "dot" => Some("dots"),
        "dashes" | "dash" | "hyphen" => Some("dashes"),
        "underscore" | "underscores" => Some("underscore"),
        "middle_dot" | "middledot" => Some("middle_dot"),
        _ => None,
    }
}

/// The **indents** of a paragraph: its own, or the ones its style gives.
fn indents_of(session: &Session, block: u64) -> (f64, f64) {
    let document = session.document();
    let own = |name: &str| -> Option<f64> { document.node(block)?.data.get(name)?.as_f64() };
    let left = own("indent_left");
    let right = own("indent_right");
    if left.is_some() && right.is_some() {
        return (left.unwrap_or(0.0), right.unwrap_or(0.0));
    }
    let inherited = crate::styles::style_of_block(document, block)
        .map(|style| crate::paragraph::effective_paragraph(document, style.id))
        .unwrap_or_default();
    let from_style = |name: &str| -> Option<f64> { inherited.get(name)?.as_f64() };
    (
        left.or_else(|| from_style("indent_left")).unwrap_or(0.0),
        right.or_else(|| from_style("indent_right")).unwrap_or(0.0),
    )
}

/// The **measure** of a paragraph: the room its tab stops may stand in.
///
/// It is the width of the page's text — the page less its margins —
/// less the indents the paragraph has. It is derived, and it is never
/// stored.
fn measure_of(session: &Session, block: u64, id: &str) -> Result<f64, EngineError> {
    let Some(document) = crate::sources::document_of(session, block) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the block `{block}` is in no document"),
        });
    };
    let Some(node) = session.document().node(document) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no document `{document}`"),
        });
    };
    let page = Page::of(node);
    let (left, right) = indents_of(session, block);
    let measure = page.width - page.left - page.right - left - right;
    if measure <= 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the paragraph `{block}` has no room for a tab stop"),
        });
    }
    Ok(measure)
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
    /// **Set** a **tab stop** of a paragraph.
    ///
    /// The stop stands at the **position**, in points, counted from the
    /// paragraph's own left indent, and it carries the **alignment** and
    /// the **leader** that are named. A stop that is not named keeps the
    /// alignment and the leader it had.
    ///
    /// A stop **past the measure** of the paragraph is refused, and so
    /// is a stop that is before the paragraph's own edge.
    prose.block.tabs.set {
        area: "prose",
        layer: "prose",
        icon: "lines",
        mutates,
        undoable,
        params: {
            /// The paragraph.
            block: NodeRef,
            /// Where the stop stands, in points from the paragraph's
            /// left indent.
            position: Number,
            /// How the text stands at the stop: `left`, `centre`,
            /// `right`, `decimal` or `bar`.
            align: Option<Text>,
            /// The **leader** drawn between the text and the stop:
            /// `none`, `dots`, `dashes`, `underscore` or `middle_dot`.
            leader: Option<Text>,
        },
        run: {
            let id = "prose.block.tabs.set".to_string();
            let block = self.block.0;
            let node = the_paragraph(session, block, &id)?;
            // The **position**: a number of points, and not before the
            // paragraph's own edge.
            let position = self.position.0;
            if !position.is_finite() || position < 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "{position} is not a position of a tab stop: it is a number of points from zero"
                    ),
                });
            }
            // The **measure**: the room the paragraph has.
            let measure = measure_of(session, block, &id)?;
            if position > measure {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the stop at {position} is past the measure of the paragraph, which is {measure} points"
                    ),
                });
            }
            // The **alignment** and the **leader**.
            let align = match &self.align {
                Some(align) => match alignment_of(&align.0) {
                    Some(align) => align,
                    None => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{}` is not an alignment of a tab stop: they are {}",
                                align.0.trim(),
                                TAB_ALIGNMENTS.join(", ")
                            ),
                        });
                    }
                },
                None => "left",
            };
            let leader = match &self.leader {
                Some(leader) => match leader_of(&leader.0) {
                    Some(leader) => leader,
                    None => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "`{}` is not a leader of a tab stop: they are {}",
                                leader.0.trim(),
                                TAB_LEADERS.join(", ")
                            ),
                        });
                    }
                },
                None => "none",
            };
            // The **stops** of the paragraph: a stop at the same place
            // is replaced by this one.
            let mut stops = stops_of(&node);
            stops.retain(|stop| (position_of(stop) - position).abs() >= STOP_EPSILON);
            if stops.len() >= MAX_TAB_STOPS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a paragraph carries at most {MAX_TAB_STOPS} tab stops"),
                });
            }
            stops.push(json!({ "position": position, "align": align, "leader": leader }));
            stops.sort_by(|one, other| position_of(one).total_cmp(&position_of(other)));
            let Some(node) = session.document_mut()?.node_mut(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{block}`"),
                });
            };
            node.data["tab_stops"] = Json::Array(stops);
            Ok(Outcome::changed(format!(
                "the paragraph `{block}` has a tab stop at {position} points"
            ))
            .with_data(json!({
                "block": block,
                "position": position,
                "align": align,
                "leader": leader,
                "measure": measure,
            })))

        }
    }

    /// **Take away** a **tab stop** of a paragraph.
    ///
    /// The stop that stands at the **position** is taken away. A stop
    /// that is not there is refused: there is nothing to take away.
    prose.block.tabs.clear {
        area: "prose",
        layer: "prose",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The paragraph.
            block: NodeRef,
            /// Where the stop stands, in points from the paragraph's
            /// left indent.
            position: Number,
        },
        run: {
            let id = "prose.block.tabs.clear".to_string();
            let block = self.block.0;
            let node = the_paragraph(session, block, &id)?;
            let position = self.position.0;
            if !position.is_finite() || position < 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "{position} is not a position of a tab stop: it is a number of points from zero"
                    ),
                });
            }
            let mut stops = stops_of(&node);
            let before = stops.len();
            stops.retain(|stop| (position_of(stop) - position).abs() >= STOP_EPSILON);
            if stops.len() == before {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the paragraph `{block}` has no tab stop at {position} points"),
                });
            }
            let Some(node) = session.document_mut()?.node_mut(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{block}`"),
                });
            };
            node.data["tab_stops"] = Json::Array(stops);
            Ok(Outcome::changed(format!(
                "the paragraph `{block}` has no tab stop at {position} points"
            ))
            .with_data(json!({ "block": block, "position": position })))

        }
    }

    /// **Read** the **tab stops** of a paragraph.
    ///
    /// Every stop is read back as it was set — where it stands, how the
    /// text stands at it, and the **leader** it carries. A stop
    /// without a leader reports `none`.
    ///
    /// The **measure** of the paragraph is read back too: it is the
    /// room the stops stand in, and it is derived.
    prose.block.tabs.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The paragraph.
            block: NodeRef,
        },
        run: {
            let id = "prose.block.tabs.read".to_string();
            let block = self.block.0;
            let node = the_paragraph(session, block, &id)?;
            let measure = measure_of(session, block, &id)?;
            let stops = stops_of(&node);
            Ok(Outcome::new(format!("the paragraph `{block}` has {} tab stop(s)", stops.len()))
                .with_data(json!({
                    "block": block,
                    "measure": measure,
                    "stops": stops,
                })))

        }
    }
}
