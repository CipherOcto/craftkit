//! The **character** of a run.
//!
//! A run is an **interval** over the text of a block, and it says how
//! the text it covers is written: bold, italic, underlined, in what
//! colour and in what size.
//!
//! Here the character of a range of text is **set in one place**: the
//! command is given a block, a **start** and a **length** — counted in
//! characters, not in bytes — and the runs are **split** so that the
//! range lies in whole runs, and the character is put on those runs
//! and on no others.
//!
//! The rules that hold it together:
//!
//! - the range must be **inside the text**: a range that reaches past
//!   the end is **refused** and not cut short;
//! - the command must say **something to change**: a command that
//!   changes nothing is refused;
//! - a **colour** is the kit's colour, `#rrggbb`, and a text that is
//!   not one is refused;
//! - a **size** is a number that is finite and above zero, and one
//!   that is not is refused;
//! - a **tracked change** is not formatted: a run that carries a
//!   revision is left as it is, and the command is refused rather than
//!   quietly changing half of it.
//!
//! And the **facts that mark a run** are set here too, and they are
//! facts of the same kind: **strike**, the **vertical alignment** —
//! `superscript` or `subscript` — **capitals**, **small capitals**, the
//! **highlight** behind the text and whether the text is **hidden**. A
//! fact that is not said is **not set**: the run does not carry it at
//! all, and "not set" is not the same as "set to false".
//!
//! And the **facts that change the width of a run** are facts as well:
//! the **spacing** of the letters, in points, and the **scale** of
//! them, in per cent. And the **width** of a run is **derived** from
//! the words it covers and the facts that give them their width: it is
//! worked out every time it is asked for, and it is never stored.
//!
//! # What the port found
//!
//! - **The tree has a command for each of the characters.** The tree's
//!   `format.bold`, `format.italic`, `format.underline`,
//!   `format.color` and `format.size` are five commands over the
//!   **selection**. Here they are one command over a **range**, because
//!   the thing is the same thing: the character of a piece of text.
//! - **The tree's selection is a place in the text and this tree's is
//!   a number.** The tree's commands act on what is selected; here the
//!   selection of the session is the tree's own, and the range of this
//!   command is **two numbers**: where the text starts and how long it
//!   is.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// The kind of a **font** node: a font the document holds.
pub const FONT_KIND: &str = "prose.font";

/// The **size** of a run that says none: the tree's own default, in
/// points.
///
/// The size is the **cap height** of the letters, because that is the
/// tree's font: the em of the tree's typeface is its cap height.
pub const DEFAULT_SIZE: f64 = 11.0;

/// How much **character spacing** a run may have, in points, in either
/// direction.
pub const MAX_CHARACTER_SPACING: f64 = 100.0;

/// How much **character scale** a run may have, in per cent.
pub const MAX_CHARACTER_SCALE: f64 = 1000.0;

#[derive(Debug, Clone)]
/// A **piece** of the text: a stretch of it, and the run that covers
/// it, if there is one.
struct Piece {
    /// Where it begins.
    start: usize,
    /// Where it ends.
    end: usize,
    /// The run that covers it, if there is one.
    run: Option<Json>,
}

impl Piece {
    /// How long it is.
    fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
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

/// The **pieces**, split so that the range lies in whole pieces.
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

/// The **range** of a command: where the text begins and where it ends,
/// counted in characters.
///
/// The range must be **inside the text**: a range that reaches past the
/// end is refused and not cut short, and a range that is empty changes
/// nothing and is refused too.
pub(crate) fn range_of(text: &str, start: f64, length: f64, id: &str) -> Result<(usize, usize), EngineError> {
    let characters = text.chars().count();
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
    if end > characters {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "the range is {span} characters from {start}, and the text has {characters} characters"
            ),
        });
    }
    Ok((start, end))
}

/// A **tracked change** is not formatted.
///
/// A run that carries a revision is left as it is, and the command is
/// refused rather than quietly changing half of it.
pub(crate) fn no_revision_in(runs: &[Json], start: usize, end: usize, id: &str) -> Result<(), EngineError> {
    let mut at = 0usize;
    for run in runs {
        let run_length = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
        let run_end = at.saturating_add(run_length);
        if run.get("revision").is_some() && run_end > start && at < end {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "the text is a tracked change, and a tracked change is not formatted".to_string(),
            });
        }
        at = run_end;
    }
    Ok(())
}

/// The **runs** of a block, with the character put on the pieces that
/// are inside the range.
pub(crate) fn formatted(
    runs: &[Json],
    text_length: usize,
    start: usize,
    end: usize,
    character: &Json,
) -> Vec<Json> {
    let mut pieces = pieces_of(text_length, runs);
    pieces = split_at(pieces, start);
    pieces = split_at(pieces, end);
    let mut out: Vec<Json> = Vec::new();
    for piece in pieces {
        let inside = piece.start >= start && piece.end <= end;
        let mut run = match piece.run.clone() {
            Some(run) => run,
            None => Json::Object(craftkit_sdk::serde_json::Map::new()),
        };
        if let Some(map) = run.as_object_mut() {
            map.insert("len".to_string(), Json::from(piece.len() as u64));
            if inside && let Some(character) = character.as_object() {
                for (key, value) in character {
                    if value.is_null() {
                        map.remove(key);
                        continue;
                    }
                    map.insert(key.clone(), value.clone());
                }
            }
        }
        out.push(run);
    }
    out
}

/// The **character** of a piece of text: the facts a command puts on a
/// range of it.
///
/// Every fact is a **flag** or a **value**, and a fact that is not said
/// is **not set**: the run does not carry it at all, and "not set" is
/// not the same as "set to false".
struct Character {
    /// Whether the text is **bold**.
    bold: Option<bool>,
    /// Whether the text is **italic**.
    italic: Option<bool>,
    /// Whether the text is **underlined**.
    underline: Option<bool>,
    /// The **colour** of the text, as `#rrggbb`.
    colour: Option<String>,
    /// The **size** of the text.
    size: Option<f64>,
    /// Whether the text is **struck through**.
    strike: Option<bool>,
    /// Whether the text is **raised** or **lowered**.
    vert_align: Option<String>,
    /// Whether the text is in **capitals**.
    caps: Option<bool>,
    /// Whether the text is in **small capitals**.
    small_caps: Option<bool>,
    /// The **highlight** behind the text, as `#rrggbb`.
    highlight: Option<String>,
    /// Whether the text is **hidden**.
    hidden: Option<bool>,
    /// The **spacing** of the letters, in points.
    spacing: Option<f64>,
    /// The **scale** of the letters, in per cent.
    scale: Option<f64>,
}

impl Character {
    /// The **facts**, as they are put on a run.
    ///
    /// - a **colour** is the kit's colour, `#rrggbb`, and a text that is
    ///   not one is refused;
    /// - a **size** is a number that is finite and above zero, and one
    ///   that is not is refused;
    /// - the **vertical alignment** is one of the tree's two —
    ///   `superscript` or `subscript` — and anything else is refused
    ///   **by name**.
    fn into_map(self, id: &str) -> Result<Json, EngineError> {
        let mut map = craftkit_sdk::serde_json::Map::new();
        if let Some(bold) = self.bold {
            map.insert("bold".to_string(), Json::Bool(bold));
        }
        if let Some(italic) = self.italic {
            map.insert("italic".to_string(), Json::Bool(italic));
        }
        if let Some(underline) = self.underline {
            map.insert("underline".to_string(), Json::Bool(underline));
        }
        if let Some(strike) = self.strike {
            map.insert("strike".to_string(), Json::Bool(strike));
        }
        if let Some(caps) = self.caps {
            map.insert("caps".to_string(), Json::Bool(caps));
        }
        if let Some(small_caps) = self.small_caps {
            map.insert("small_caps".to_string(), Json::Bool(small_caps));
        }
        if let Some(hidden) = self.hidden {
            map.insert("hidden".to_string(), Json::Bool(hidden));
        }
        // A **colour** is the kit's colour.
        for (key, value) in [("colour", self.colour), ("highlight", self.highlight)] {
            let Some(text) = value else { continue };
            let text = text.trim().to_string();
            if let Err(why) = craftkit_sdk::Colour::from_hex(&text) {
                return Err(EngineError::Failed { id: id.to_string(), message: why });
            }
            map.insert(key.to_string(), Json::String(text));
        }
        // A **size** is a number above zero.
        if let Some(size) = self.size {
            if !size.is_finite() || size <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!("{size} is not a size: a size is a number above zero"),
                });
            }
            map.insert("size".to_string(), Json::from(size));
        }
        // The **vertical alignment** is one of the tree's two.
        if let Some(align) = self.vert_align {
            let align = align.trim().to_string();
            if align != "superscript" && align != "subscript" {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!(
                        "`{align}` is not a vertical alignment: it is `superscript` or `subscript`"
                    ),
                });
            }
            map.insert("vert_align".to_string(), Json::String(align));
        }
        // The **spacing** is a number of points, and it may be negative:
        // letters that are closer together are condensed.
        if let Some(spacing) = self.spacing {
            if !spacing.is_finite() || spacing.abs() > MAX_CHARACTER_SPACING {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!(
                        "{spacing} is not a spacing: a spacing is a number of points at most {MAX_CHARACTER_SPACING}"
                    ),
                });
            }
            map.insert("spacing".to_string(), Json::from(spacing));
        }
        // The **scale** is a percentage of the width the words have.
        if let Some(scale) = self.scale {
            if !scale.is_finite() || scale <= 0.0 || scale > MAX_CHARACTER_SCALE {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!(
                        "{scale} is not a scale: a scale is a percentage above zero and at most {MAX_CHARACTER_SCALE}"
                    ),
                });
            }
            map.insert("scale".to_string(), Json::from(scale));
        }
        Ok(Json::Object(map))
    }
}

/// The **character** of a run: its own facts over the style's.
///
/// The facts of the run are the ones that are said, and the style says
/// the rest: the character of a piece of text is what it says of itself
/// and what its style says of it.
fn character_of_run(
    document: &craftkit_sdk::Document,
    block: u64,
    run: &Json,
) -> craftkit_sdk::serde_json::Map<String, Json> {
    let mut character = character_of_style(document, block);
    if let Some(map) = run.as_object() {
        for (key, value) in map {
            if key == "len" {
                continue;
            }
            character.insert(key.clone(), value.clone());
        }
    }
    character
}

/// The **character** of the text of a block: what its style says.
///
/// The text that no run covers is written as the style says it is.
fn character_of_style(
    document: &craftkit_sdk::Document,
    block: u64,
) -> craftkit_sdk::serde_json::Map<String, Json> {
    match crate::styles::style_of_block(document, block) {
        Some(style) => {
            crate::styles::effective_character(document, style.id).as_object().cloned().unwrap_or_default()
        }
        None => craftkit_sdk::serde_json::Map::new(),
    }
}

/// The **width** of a piece of text, in points: what its character
/// gives.
///
/// The width is the width of the **words**, at the size the piece is
/// written at, and then the two facts that change a width are applied:
///
/// - the **scale** is a percentage: a piece at two hundred is twice as
///   wide;
/// - the **spacing** is in points, and it is added **after every
///   character**, so it makes the piece wider by that much per
///   character.
///
/// And a piece whose size is not a number above zero has **no width**:
/// that is not a width of zero, and it is said so rather than shown.
pub fn width_of(
    document: &craftkit_sdk::Document,
    block: u64,
    run: Option<&Json>,
    text: &str,
) -> Option<f64> {
    let character = match run {
        Some(run) => character_of_run(document, block, run),
        None => character_of_style(document, block),
    };
    let size = character.get("size").and_then(|size| size.as_f64()).unwrap_or(DEFAULT_SIZE);
    let metrics = craftkit_font::Metrics::new(size)?;
    let font = craftkit_font::Font::builtin();
    let base = craftkit_font::width(text, font, &metrics);
    let scale = character.get("scale").and_then(|scale| scale.as_f64()).unwrap_or(100.0);
    let spacing = character.get("spacing").and_then(|spacing| spacing.as_f64()).unwrap_or(0.0);
    let characters = text.chars().count() as f64;
    Some(base * scale / 100.0 + spacing * characters)
}

/// The **width** of a block's text, in points: the width of its
/// **pieces**.
///
/// The pieces are the runs and the text that no run covers, and each of
/// them is as wide as its character says it is.
pub fn width_of_block(
    document: &craftkit_sdk::Document,
    block: u64,
    text: &str,
    runs: &[Json],
) -> Option<f64> {
    let characters: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    let mut total = 0.0;
    for run in runs {
        let length = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
        let end = at.saturating_add(length).min(characters.len());
        let covered: String = characters[at.min(characters.len())..end].iter().collect();
        at = end;
        total += width_of(document, block, Some(run), &covered)?;
    }
    if at < characters.len() {
        let covered: String = characters[at..].iter().collect();
        total += width_of(document, block, None, &covered)?;
    }
    Some(total)
}

/// The **fonts** a document holds, as they are reported: each one's id,
/// name and family, in the order they were added.
pub fn fonts_of(document: &Node) -> Json {
    let fonts: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == FONT_KIND)
        .map(|child| {
            json!({
                "id": child.id,
                "name": child.name,
                "family": child.data.get("family").cloned().unwrap_or(Json::Null),
            })
        })
        .collect();
    json!(fonts)
}

/// The **facts** of a font: its name and the family it draws in.
pub fn font_facts(node: &Node) -> Json {
    json!({
        "name": node.name,
        "family": node.data.get("family").cloned().unwrap_or(Json::Null),
    })
}

/// A **font** a run names is one the document holds: a font the document
/// does not hold is refused **by name**.
pub(crate) fn check_font(session: &Session, block: u64, font: &str, id: &str) -> Result<(), EngineError> {
    let Some(document) = crate::sources::document_of(session, block) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the block `{block}` is in no document"),
        });
    };
    let held = session
        .document()
        .node(document)
        .map(|node| node.children.iter().any(|child| child.kind == FONT_KIND && child.name == font))
        .unwrap_or(false);
    if !held {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no font named `{font}` in the document"),
        });
    }
    Ok(())
}

commands! {
    /// **Add** a font to a document: a resource the runs refer to by name.
    ///
    /// The font is a node under the document, and the document's evaluated
    /// facts report it. A font of the same name is refused, and an empty
    /// name and an empty family are refused.
    prose.font.add {
        area: "prose",
        layer: "prose",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document it goes in.
            document: NodeRef,
            /// What the font is called.
            name: Text,
            /// The family it draws in.
            family: Text,
        },
        run: {
            let id = "prose.font.add".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "prose.document" {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a font has a name".to_string() });
            }
            if node.children.iter().any(|child| child.kind == FONT_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a font named `{name}`"),
                });
            }
            let family = self.family.0.trim().to_string();
            if family.is_empty() {
                return Err(EngineError::Failed { id, message: "a font has a family".to_string() });
            }
            let font = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                FONT_KIND,
                None,
                json!({ "name": name, "family": family }),
            );
            Ok(Outcome::changed(format!("added the font `{name}`")).with_data(json!({
                "document": document,
                "id": font,
                "name": name,
                "family": family,
            })))

        }
    }

    /// **Set** the font of a range of text: the font a run is written in.
    ///
    /// The range is counted in characters and must be inside the text. The
    /// font must be one the document holds, by name: a font the document
    /// does not hold is refused by name.
    prose.run.font.set {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The block the text is in.
            block: NodeRef,
            /// Where the text begins, counted in characters.
            start: Number,
            /// How long the text is, counted in characters.
            length: Number,
            /// The font, by the name the document holds it under.
            font: Text,
        },
        run: {
            let id = "prose.run.font.set".to_string();
            let block = self.block.0;
            let Some(node) = session.document().node(block) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no block `{block}`"),
                });
            };
            if !node.kind.starts_with("prose.block.") {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{block}` is a `{}` and not a block", node.kind),
                });
            }
            let font = self.font.0.trim().to_string();
            if font.is_empty() {
                return Err(EngineError::Failed { id, message: "a font has a name".to_string() });
            }
            check_font(session, block, &font, &id)?;
            // The **range**: inside the text, and not empty.
            let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string();
            let length = text.chars().count();
            let (start, end) = range_of(&text, self.start.0, self.length.0, &id)?;
            let span = end - start;
            let runs: Vec<Json> =
                node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default();
            no_revision_in(&runs, start, end, &id)?;
            let new_runs = formatted(&runs, length, start, end, &json!({ "font": font }));
            if let Some(node) = session.document_mut()?.node_mut(block) {
                node.data["runs"] = Json::Array(new_runs);
            }
            Ok(Outcome::changed(format!("the font of {span} characters is set")).with_data(json!({
                "block": block,
                "start": start,
                "length": span,
                "font": font,
            })))

        }
    }

    /// The **character** of a piece of text.
    ///
    /// The facts that **mark** a run are set here too: **strike**, the
    /// **vertical alignment**, **capitals**, **small capitals**, the
    /// **highlight** behind the text and whether the text is **hidden**.
    /// A fact that is not said is not set: the run does not carry it at
    /// all.
    prose.run.format {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The block the text is in.
            block: NodeRef,
            /// Where the text begins, counted in characters.
            start: Number,
            /// How long the text is, counted in characters.
            length: Number,
            /// Whether the text is **bold**.
            bold: Option<Bool>,
            /// Whether the text is **italic**.
            italic: Option<Bool>,
            /// Whether the text is **underlined**.
            underline: Option<Bool>,
            /// The **colour** of the text, as `#rrggbb`.
            colour: Option<Text>,
            /// The **size** of the text.
            size: Option<Number>,
            /// Whether the text is **struck through**.
            strike: Option<Bool>,
            /// Whether the text is **raised** — `superscript` — or
            /// **lowered** — `subscript`.
            vert_align: Option<Text>,
            /// Whether the text is in **capitals**.
            caps: Option<Bool>,
            /// Whether the text is in **small capitals**.
            small_caps: Option<Bool>,
            /// The **highlight** behind the text, as `#rrggbb`.
            highlight: Option<Text>,
            /// Whether the text is **hidden**.
            hidden: Option<Bool>,
            /// The **spacing** of the letters, in points.
            spacing: Option<Number>,
            /// The **scale** of the letters, in per cent.
            scale: Option<Number>,
        },
        run: {
            let id = "prose.run.format".to_string();
            let block = self.block.0;
            let Some(node) = session.document().node(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no block `{block}`"),
                });
            };
            if !node.kind.starts_with("prose.block.") {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{block}` is a `{}` and not a block", node.kind),
                });
            }
            // The **character** that is being put on: what the command says,
            // and nothing else.
            let character = Character {
                bold: self.bold.map(|bold| bold.0),
                italic: self.italic.map(|italic| italic.0),
                underline: self.underline.map(|underline| underline.0),
                colour: self.colour.as_ref().map(|colour| colour.0.clone()),
                size: self.size.map(|size| size.0),
                strike: self.strike.map(|strike| strike.0),
                vert_align: self.vert_align.as_ref().map(|align| align.0.clone()),
                caps: self.caps.map(|caps| caps.0),
                small_caps: self.small_caps.map(|caps| caps.0),
                highlight: self.highlight.as_ref().map(|highlight| highlight.0.clone()),
                hidden: self.hidden.map(|hidden| hidden.0),
                spacing: self.spacing.map(|spacing| spacing.0),
                scale: self.scale.map(|scale| scale.0),
            }
            .into_map(&id)?;
            if character.as_object().map(|character| character.is_empty()).unwrap_or(true) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the command says nothing to change".to_string(),
                });
            }
            // The **range**: inside the text, and not empty.
            let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default().to_string();
            let length = text.chars().count();
            let (start, end) = range_of(&text, self.start.0, self.length.0, &id)?;
            let span = end - start;
            // The **runs** of the block.
            let runs: Vec<Json> =
                node.data.get("runs").and_then(|runs| runs.as_array()).cloned().unwrap_or_default();
            // A **tracked change** is not formatted.
            no_revision_in(&runs, start, end, &id)?;
            let new_runs = formatted(&runs, length, start, end, &character);
            if let Some(node) = session.document_mut()?.node_mut(block) {
                node.data["runs"] = Json::Array(new_runs);
            }
            Ok(Outcome::changed(format!("the character of {span} characters is set")).with_data(json!({
                "block": block,
                "start": start,
                "length": span,
                "character": character,
            })))

        }
    }
}
