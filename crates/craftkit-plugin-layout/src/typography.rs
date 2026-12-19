//! The **typography** of a story: the kerning, the OpenType features and
//! the vertical writing of a run, and the direction of the story's columns.
//!
//! A story's text is cut into **runs** — the runs are a fact of the story,
//! `story.data["runs"]`, each with the length of the characters it covers
//! and the facts that are set on it. A story that has no runs written is
//! one run of its whole text, and a piece of text that no run covers is a
//! run of its own: the runs read back always cover the whole text.
//!
//! The rules:
//!
//! - a **range** is counted in characters, must be inside the text, and is
//!   split so the range lies in whole runs;
//! - a **kerning** is a number of points, from minus a thousand to a
//!   thousand, and giving no kerning takes the fact away;
//! - a **feature** must be one the tree's font has; a feature the font
//!   does not have is refused by name, and turning a feature off takes it
//!   off the run;
//! - **vertical** writing is a flag of the run: setting it false takes the
//!   fact away rather than writing it down as false;
//! - a story's **direction** is one of `left_to_right` or `right_to_left`,
//!   and a direction the tree does not know is refused by name;
//! - every command is refused when the node is not a story or the range is
//!   not in the text, and nothing is written before every check.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// The **most** a run may be kerned, in points.
const MAX_KERNING: f64 = 1000.0;

/// The **features** the tree's font has: each an OpenType tag and its name.
pub const FEATURES: [(&str, &str); 9] = [
    ("calt", "contextual alternates"),
    ("dlig", "discretionary ligatures"),
    ("frac", "fractions"),
    ("liga", "standard ligatures"),
    ("onum", "oldstyle figures"),
    ("ordn", "ordinals"),
    ("smcp", "small capitals"),
    ("tnum", "tabular figures"),
    ("zero", "slashed zero"),
];

/// The **directions** a story's columns may run in.
pub const DIRECTIONS: [&str; 2] = ["left_to_right", "right_to_left"];

/// The **piece** of a text: a stretch of characters and the run that
/// covers it, if one does.
#[derive(Clone)]
struct Piece {
    start: usize,
    end: usize,
    run: Option<Json>,
}

impl Piece {
    /// How long it is.
    fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
}

/// The **story** a command is about.
fn story_of(session: &Session, command: &str, story: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(story) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no story `{story}`"),
        });
    };
    if node.kind != "layout.story" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{story}` is a `{}` and not a story", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **text** of a story.
fn text_of(node: &Node) -> String {
    node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string()
}

/// The **runs** a story carries, as they are stored.
fn stored_runs(node: &Node) -> Vec<Json> {
    node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default()
}

/// The **pieces** of a text: the runs it has, and the text that no run
/// covers.
fn pieces_of(text_length: usize, runs: &[Json]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut at = 0usize;
    for run in runs {
        let length = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
        let end = at.saturating_add(length).min(text_length);
        if end > at {
            pieces.push(Piece { start: at, end, run: Some(run.clone()) });
        }
        at = end;
    }
    if at < text_length {
        pieces.push(Piece { start: at, end: text_length, run: None });
    }
    pieces
}

/// The **pieces**, split so that a place lies between whole pieces.
fn split_at(pieces: Vec<Piece>, at: usize) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for piece in pieces {
        if at > piece.start && at < piece.end {
            let mut first = piece.clone();
            first.end = at;
            let mut second = piece;
            second.start = at;
            out.push(first);
            out.push(second);
            continue;
        }
        out.push(piece);
    }
    out
}

/// The **range** of a command: where the text begins and how long it is,
/// counted in characters.
///
/// The range must be inside the text: a range that reaches past the end
/// is refused and not cut short, and an empty range changes nothing and
/// is refused too.
fn range_of(text_length: usize, start: f64, length: f64, id: &str) -> Result<(usize, usize), EngineError> {
    if !start.is_finite() || start < 0.0 || start.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{start} is not a place in the text: a place is a whole number of characters"),
        });
    }
    let start = start as usize;
    if !length.is_finite() || length < 0.0 || length.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{length} is not a length of text: a length is a whole number of characters"),
        });
    }
    let span = length as usize;
    if span == 0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the range is empty, and an empty range changes nothing".to_string(),
        });
    }
    let end = start.saturating_add(span);
    if end > text_length {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "the range is {span} characters from {start}, and the text has {text_length} characters"
            ),
        });
    }
    Ok((start, end))
}

/// The **runs** of a story after a change: the range lies in whole runs,
/// the change is put on the runs inside it, and the other runs are kept.
fn edited(
    runs: &[Json],
    text_length: usize,
    start: usize,
    end: usize,
    change: &dyn Fn(&mut Map<String, Json>),
) -> Vec<Json> {
    let mut pieces = pieces_of(text_length, runs);
    pieces = split_at(pieces, start);
    pieces = split_at(pieces, end);
    let mut out: Vec<Json> = Vec::new();
    for piece in pieces {
        let inside = piece.start >= start && piece.end <= end;
        let mut run = piece.run.clone().unwrap_or_else(|| Json::Object(Map::new()));
        if let Some(map) = run.as_object_mut() {
            map.insert("len".to_string(), Json::from(piece.len() as u64));
            if inside {
                change(map);
            }
        }
        out.push(run);
    }
    out
}

/// The **runs** of a story, as they are reported: every piece of the text,
/// with its fact of length and the facts set on it.
pub fn runs_json(node: &Node) -> Json {
    let text = text_of(node);
    let characters = text.chars().count();
    if characters == 0 {
        return json!([]);
    }
    let stored = stored_runs(node);
    let mut runs: Vec<Json> = Vec::new();
    for piece in pieces_of(characters, &stored) {
        let mut run = piece.run.clone().unwrap_or_else(|| Json::Object(Map::new()));
        if let Some(map) = run.as_object_mut() {
            map.insert("len".to_string(), Json::from(piece.len() as u64));
        }
        runs.push(run);
    }
    json!(runs)
}

/// The **direction** of a story's columns, as it is reported.
pub fn direction_of(node: &Node) -> Json {
    match node.data.get("direction").and_then(|direction| direction.as_str()) {
        Some(direction) if DIRECTIONS.contains(&direction) => json!(direction),
        _ => Json::Null,
    }
}

commands! {
    /// **Kern** the text of a range.
    ///
    /// The kerning is a number of points from minus a thousand to a
    /// thousand, and giving no kerning takes the fact away.
    layout.text.kerning.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The story the text is in.
            story: NodeRef,
            /// Where the text begins, counted in characters.
            start: Number,
            /// How long the text is, counted in characters.
            length: Number,
            /// The kerning in points, from minus a thousand to a thousand;
            /// no kerning takes the fact away.
            kerning: Option<Number>,
        },
        run: {
            let id = "layout.text.kerning.set".to_string();
            let story = self.story.0;
            let node = story_of(session, &id, story)?;
            let text_length = text_of(&node).chars().count();
            let (start, end) = range_of(text_length, self.start.0, self.length.0, &id)?;
            let kerning = match &self.kerning {
                Some(value) => {
                    let kerning = value.0;
                    if !kerning.is_finite() || kerning.abs() > MAX_KERNING {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "{kerning} is not a kerning: a kerning is a number of points from minus {MAX_KERNING} to {MAX_KERNING}"
                            ),
                        });
                    }
                    Some(kerning)
                }
                None => None,
            };
            let runs = edited(&stored_runs(&node), text_length, start, end, &|map| match kerning {
                Some(kerning) => {
                    map.insert("kerning".to_string(), json!(kerning));
                }
                None => {
                    map.remove("kerning");
                }
            });
            if let Some(node) = session.document_mut()?.node_mut(story) {
                node.data["runs"] = Json::Array(runs);
            }
            let said = match kerning {
                Some(kerning) => format!("the text from {start} is kerned {kerning} points"),
                None => format!("the text from {start} is not kerned"),
            };
            Ok(Outcome::changed(said).with_data(json!({
                "story": story,
                "start": start,
                "length": end - start,
                "kerning": match kerning {
                    Some(kerning) => json!(kerning),
                    None => Json::Null,
                },
            })))

        }
    }

    /// **Turn** an OpenType feature of the tree's font on or off for a range
    /// of text.
    ///
    /// A feature the font does not have is refused by name.
    layout.text.feature.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The story the text is in.
            story: NodeRef,
            /// Where the text begins, counted in characters.
            start: Number,
            /// How long the text is, counted in characters.
            length: Number,
            /// The feature's tag, one of the tags the font has.
            feature: Text,
            /// Whether the feature is on; it is on when not said.
            on: Option<Bool>,
        },
        run: {
            let id = "layout.text.feature.set".to_string();
            let story = self.story.0;
            let node = story_of(session, &id, story)?;
            let text_length = text_of(&node).chars().count();
            let (start, end) = range_of(text_length, self.start.0, self.length.0, &id)?;
            let tag = self.feature.0.trim().to_ascii_lowercase();
            if !FEATURES.iter().any(|(known, _)| *known == tag) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("`{tag}` is not a feature the font has"),
                });
            }
            let on = self.on.as_ref().map(|on| on.0).unwrap_or(true);
            let runs = edited(&stored_runs(&node), text_length, start, end, &|map| {
                let mut tags: Vec<Json> = map
                    .get("features")
                    .and_then(|features| features.as_array())
                    .cloned()
                    .unwrap_or_default();
                let present = tags.iter().any(|known| known.as_str() == Some(tag.as_str()));
                if on && !present {
                    tags.push(json!(tag));
                } else if !on && present {
                    tags.retain(|known| known.as_str() != Some(tag.as_str()));
                }
                if tags.is_empty() {
                    map.remove("features");
                } else {
                    map.insert("features".to_string(), Json::Array(tags));
                }
            });
            if let Some(node) = session.document_mut()?.node_mut(story) {
                node.data["runs"] = Json::Array(runs);
            }
            let said = if on {
                format!("the feature `{tag}` is on for the text from {start}")
            } else {
                format!("the feature `{tag}` is off for the text from {start}")
            };
            Ok(Outcome::changed(said).with_data(json!({
                "story": story,
                "start": start,
                "length": end - start,
                "feature": tag,
                "on": on,
            })))

        }
    }

    /// **Write** a range of text vertically, or turn the vertical writing
    /// off.
    ///
    /// Vertical writing is a flag of the run: setting it false takes the
    /// fact away rather than writing it down as false.
    layout.text.vertical.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The story the text is in.
            story: NodeRef,
            /// Where the text begins, counted in characters.
            start: Number,
            /// How long the text is, counted in characters.
            length: Number,
            /// Whether the text is written vertically.
            vertical: Bool,
        },
        run: {
            let id = "layout.text.vertical.set".to_string();
            let story = self.story.0;
            let node = story_of(session, &id, story)?;
            let text_length = text_of(&node).chars().count();
            let (start, end) = range_of(text_length, self.start.0, self.length.0, &id)?;
            let vertical = self.vertical.0;
            let runs = edited(&stored_runs(&node), text_length, start, end, &|map| {
                if vertical {
                    map.insert("vertical".to_string(), json!(true));
                } else {
                    map.remove("vertical");
                }
            });
            if let Some(node) = session.document_mut()?.node_mut(story) {
                node.data["runs"] = Json::Array(runs);
            }
            let said = if vertical {
                format!("the text from {start} is written vertically")
            } else {
                format!("the text from {start} is not written vertically")
            };
            Ok(Outcome::changed(said).with_data(json!({
                "story": story,
                "start": start,
                "length": end - start,
                "vertical": vertical,
            })))

        }
    }

    /// **Set** the direction a story's columns run in.
    ///
    /// The direction is `left_to_right` or `right_to_left`, and a
    /// direction the tree does not know is refused by name.
    layout.text.direction.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The story.
            story: NodeRef,
            /// The direction: `left_to_right` or `right_to_left`.
            direction: Text,
        },
        run: {
            let id = "layout.text.direction.set".to_string();
            let story = self.story.0;
            story_of(session, &id, story)?;
            let direction = self.direction.0.trim().to_ascii_lowercase();
            if !DIRECTIONS.contains(&direction.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{}` is not a direction: it is `left_to_right` or `right_to_left`",
                        self.direction.0
                    ),
                });
            }
            if let Some(node) = session.document_mut()?.node_mut(story) {
                node.data["direction"] = json!(direction);
            }
            Ok(Outcome::changed(format!("the story `{story}` runs {direction}"))
                .with_data(json!({ "story": story, "direction": direction })))

        }
    }
}
