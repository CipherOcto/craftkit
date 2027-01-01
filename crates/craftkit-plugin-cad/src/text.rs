//! The **text** of a drawing: what it says, and the **paragraphs** it
//! says it in.
//!
//! A text is not one line: it is a **paragraphs**, and each paragraph
//! may be several lines. The lines are worked out at the newlines, and
//! they are not stored: the text carries what it says, and the drawing
//! of it is worked out every time.
//!
//! # The rules
//!
//! - **A text carries paragraphs.** A text that says one thing is a
//!   text with one paragraph, and the text is not a second way of
//!   saying it.
//! - **A text says its paragraphs or its text, and not both.** A
//!   command that says two things about the same text is refused.
//! - **A paragraph that says nothing is not a paragraph**, and is
//!   refused.
//! - **The lines step down by the text's own height.** The height is
//!   the **em** — the height of the capitals — and the leading is a
//!   part of it: the tree's own number, and not a fact of the text.
//! - **A paragraph is followed by a blank line.** A text that is two
//!   paragraphs is two blocks of lines and a line between them, and
//!   that is how a document reads.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Canvas, Colour, EngineError, NodeRef, Number, Outcome, Point, Session, Text};

/// The **leading** of a text: the part of the em that one line steps
/// down by.
const LEADING: f64 = 1.5;

/// The **paragraphs** of a text, as its geometry holds them.
///
/// A text made before this arc held one line of `text`, and it is
/// read as one paragraph: the tree reads what it wrote.
pub(crate) fn paragraphs_of(geometry: &Json) -> Vec<String> {
    if let Some(list) = geometry.get("paragraphs").and_then(|paragraphs| paragraphs.as_array()) {
        return list
            .iter()
            .map(|paragraph| paragraph.as_str().map(|text| text.to_string()).unwrap_or_default())
            .collect();
    }
    match geometry.get("text").and_then(|text| text.as_str()) {
        Some(text) => vec![text.to_string()],
        None => Vec::new(),
    }
}

/// The **lines** of a text: each paragraph's lines, and a blank line
/// after every paragraph but the last.
pub(crate) fn lines_of(paragraphs: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        for line in paragraph.split('\n') {
            lines.push(line.to_string());
        }
        if index + 1 < paragraphs.len() {
            lines.push(String::new());
        }
    }
    lines
}

/// Draw a **text**: its lines, one under the other.
pub(crate) fn draw_text(geometry: &Json, colour: Colour, canvas: &mut dyn Canvas) {
    let Some(at) = point_in(geometry, "at") else { return };
    let height = geometry.get("height").and_then(|height| height.as_f64()).unwrap_or(1.0);
    let paragraphs = paragraphs_of(geometry);
    let mut y = at.1;
    for line in lines_of(&paragraphs) {
        if !line.is_empty() {
            canvas.text(Point::new(at.0, y), &line, colour, height);
        }
        y -= height * LEADING;
    }
}

/// The **point** of a geometry, if it has one there.
fn point_in(geometry: &Json, key: &str) -> Option<(f64, f64)> {
    let value = geometry.get(key)?;
    let x = value.get("x")?.as_f64()?;
    let y = value.get("y")?.as_f64()?;
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// The **paragraphs** of a caller's JSON.
fn paragraphs_of_call(value: &Json, id: &str) -> Result<Vec<String>, EngineError> {
    let Some(list) = value.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "the paragraphs of a text are a list of paragraphs".to_string(),
        });
    };
    let mut paragraphs: Vec<String> = Vec::with_capacity(list.len());
    for one in list {
        let Some(text) = one.as_str() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a paragraph is text".to_string(),
            });
        };
        if text.trim().is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "a paragraph that says nothing is not a paragraph".to_string(),
            });
        }
        paragraphs.push(text.to_string());
    }
    if paragraphs.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a text says its paragraphs or its text, and not neither".to_string(),
        });
    }
    Ok(paragraphs)
}

/// A **failure** of a command, naming the command.
fn failed(id: &str, message: String) -> EngineError {
    EngineError::Failed { id: id.to_string(), message }
}

/// The **text entities** of a block, in the order the block holds them.
fn text_entities(session: &Session, block: u64, id: &str) -> Result<Vec<(u64, Json)>, EngineError> {
    let Some(node) = session.document().node(block) else {
        return Err(failed(id, format!("there is no block `{block}`")));
    };
    if node.kind != "cad.block" {
        return Err(failed(id, format!("the node `{block}` is a `{}` and not a block", node.kind)));
    }
    Ok(node
        .children
        .iter()
        .filter(|child| child.kind == "cad.entity.text")
        .filter_map(|child| {
            let geometry = child.data.get("geometry")?.clone();
            Some((child.id, geometry))
        })
        .collect())
}

/// Write the **paragraphs** of a text back into its geometry.
fn set_paragraphs(
    session: &mut Session,
    entity: u64,
    paragraphs: &[String],
    id: &str,
) -> Result<(), EngineError> {
    let Some(node) = session.document_mut()?.node_mut(entity) else {
        return Err(failed(id, format!("there is no entity `{entity}`")));
    };
    let Some(geometry) = node.data.get_mut("geometry").and_then(Json::as_object_mut) else {
        return Err(failed(id, format!("the entity `{entity}` has no geometry")));
    };
    geometry.insert("paragraphs".to_string(), json!(paragraphs));
    geometry.remove("text");
    Ok(())
}

/// The **case** a name asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Sentence,
    Lower,
    Upper,
    Title,
    Toggle,
}

impl Case {
    /// The case a name names, or `None` when it is not one.
    fn of(name: &str) -> Option<Case> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "sentence" => Case::Sentence,
            "lower" => Case::Lower,
            "upper" => Case::Upper,
            "title" => Case::Title,
            "toggle" => Case::Toggle,
            _ => return None,
        })
    }
}

/// Whether a character has a case.
fn cased(character: char) -> bool {
    character.is_lowercase() || character.is_uppercase()
}

/// `text` with its letters in the case asked for.
fn change_case(text: &str, case: Case) -> String {
    let mut out = String::new();
    // In a word; at the start of a sentence; after the mark that ends one.
    let (mut word, mut start, mut ended) = (false, true, false);
    for character in text.chars() {
        let up = match case {
            Case::Upper => true,
            Case::Lower => false,
            Case::Title => !word,
            Case::Sentence => start,
            Case::Toggle => character.is_lowercase(),
        };
        if cased(character) {
            if up {
                out.extend(character.to_uppercase());
            } else {
                out.extend(character.to_lowercase());
            }
        } else {
            out.push(character);
        }
        match character {
            '\n' => (word, start, ended) = (false, true, false),
            c if c.is_alphanumeric() => (word, start, ended) = (true, false, false),
            '\'' | '\u{2019}' if word => {}
            '.' | '!' | '?' | '\u{2026}' => (word, ended) = (false, true),
            ')' | ']' | '"' | '\u{201D}' | '\u{00BB}' => word = false,
            c if c.is_whitespace() => (word, start, ended) = (false, start || ended, false),
            _ => (word, ended) = (false, false),
        }
    }
    out
}

/// A decimal number as typed: its value in units of its last place, its
/// decimals, and the zeros it is written with in front.
fn decimal(text: &str) -> Option<(i128, usize, usize)> {
    let text = text.trim();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let all = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if !all(whole) || !all(part) || (whole.is_empty() && part.is_empty()) {
        return None;
    }
    const DIGITS_BEFORE: usize = 15;
    const DIGITS_AFTER: usize = 10;
    if whole.len() > DIGITS_BEFORE || part.len() > DIGITS_AFTER {
        return None;
    }
    let n: i128 = format!("{whole}{part}").parse().ok()?;
    let width = if whole.len() > 1 && whole.starts_with('0') { whole.len() } else { 0 };
    Some((if text.starts_with('-') { -n } else { n }, part.len(), width))
}

/// The **numbers** a sequence gives out, in whole units of the last
/// decimal, so that `0.1` ten times is `1`.
#[derive(Clone, Debug, PartialEq)]
struct Series {
    start: i128,
    step: i128,
    decimals: usize,
    width: usize,
}

impl Series {
    /// A series from a start and an increment, as typed.
    fn new(start: &str, step: &str) -> Option<Series> {
        let ((a, da, width), (b, db, _)) = (decimal(start)?, decimal(step)?);
        let decimals = da.max(db);
        let scaled = |n: i128, d: usize| -> Option<i128> {
            let power = u32::try_from(decimals - d).ok()?;
            let factor = 10i128.checked_pow(power)?;
            n.checked_mul(factor)
        };
        Some(Series { start: scaled(a, da)?, step: scaled(b, db)?, decimals, width })
    }

    /// The `i`-th number of the series.
    fn number(&self, i: usize) -> String {
        let n = i128::try_from(i).unwrap_or(i128::MAX).saturating_mul(self.step).saturating_add(self.start);
        let digits = format!("{:0>w$}", n.unsigned_abs(), w = self.decimals + 1);
        let tail = self.decimals.min(digits.len());
        let (whole, part) = digits.split_at(digits.len() - tail);
        let sign = if n < 0 { "-" } else { "" };
        let point = if part.is_empty() { "" } else { "." };
        format!("{sign}{whole:0>w$}{point}{part}", w = self.width)
    }
}

/// Where the number goes in a text.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    Prefix(String),
    Suffix(String),
    Overwrite,
    Find(String),
}

/// Read the **place** a caller asked for.
fn place_of(
    place: Option<&Text>,
    find: Option<&Text>,
    separator: Option<&Text>,
    id: &str,
) -> Result<Place, EngineError> {
    let name = place.map(|place| place.0.trim().to_ascii_lowercase()).unwrap_or_else(|| "prefix".to_string());
    let separator = separator.map(|separator| separator.0.clone()).unwrap_or_else(|| " ".to_string());
    match name.as_str() {
        "prefix" => Ok(Place::Prefix(separator)),
        "suffix" => Ok(Place::Suffix(separator)),
        "overwrite" => Ok(Place::Overwrite),
        "find" => {
            let Some(find) = find.map(|find| find.0.clone()).filter(|find| !find.is_empty()) else {
                return Err(failed(
                    id,
                    "`find` is the text the number takes the place of, and it says something".to_string(),
                ));
            };
            Ok(Place::Find(find))
        }
        other => Err(failed(
            id,
            format!(
                "`{other}` is not a place for the number: the places are prefix, suffix, overwrite and find"
            ),
        )),
    }
}

/// The paragraphs with `number` put in the place asked for, or `None`
/// when the text to find is not there.
fn with_number(paragraphs: &[String], place: &Place, number: &str) -> Option<Vec<String>> {
    let mut out = paragraphs.to_vec();
    match place {
        Place::Overwrite => Some(vec![number.to_string()]),
        Place::Prefix(separator) => {
            if let Some(first) = out.first_mut() {
                *first = format!("{number}{separator}{first}");
            }
            Some(out)
        }
        Place::Suffix(separator) => {
            if let Some(last) = out.last_mut() {
                *last = format!("{last}{separator}{number}");
            }
            Some(out)
        }
        Place::Find(find) => {
            let mut found = false;
            for paragraph in out.iter_mut() {
                if !paragraph.contains(find.as_str()) {
                    continue;
                }
                let mut result = String::new();
                let mut rest = paragraph.as_str();
                while let Some(at) = rest.find(find.as_str()) {
                    result.push_str(&rest[..at]);
                    result.push_str(number);
                    rest = &rest[at + find.len()..];
                    found = true;
                }
                result.push_str(rest);
                *paragraph = result;
            }
            found.then_some(out)
        }
    }
}

/// The axis a geometry's write point stands on.
fn at_of(geometry: &Json, axis: &str) -> f64 {
    geometry
        .get("at")
        .and_then(|at| at.get(axis))
        .and_then(Json::as_f64)
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
}

/// The **number or text** a start or an increment is written as.
fn number_text(value: &Json, id: &str, name: &str) -> Result<String, EngineError> {
    match value {
        Json::Number(number) => number
            .as_f64()
            .filter(|number| number.is_finite())
            .map(|number| format!("{number}"))
            .ok_or_else(|| failed(id, format!("`{name}` is a number"))),
        Json::String(text) => Ok(text.clone()),
        _ => Err(failed(id, format!("`{name}` is a number or a text like \"01\""))),
    }
}

commands! {
    /// **Add** a **text** to a block.
    ///
    /// The text says **paragraphs**: a list of paragraphs, and each
    /// paragraph may be several lines. A text that says one thing is a
    /// text with one paragraph, and it is said with `text`.
    cad.entity.text.add {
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
            /// What it says, when it is one paragraph.
            text: Option<Text>,
            /// The **paragraphs** it says: a list of paragraphs, and
            /// each one may be several lines.
            paragraphs: Option<Json>,
            /// Where it is written.
            at: Json,
            /// How big it is.
            height: Option<Number>,
        },
        run: {
            let id = "cad.entity.text.add".to_string();
            let (x, y) = point_of(&self.at, &id, "the insertion point")?;
            let height = match &self.height {
                Some(height) if height.0.is_finite() && height.0 > 0.0 => height.0,
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a height is a number above zero".to_string(),
                    });
                }
                None => 1.0,
            };
            // The **paragraphs**: the text says them or it says its
            // text, and not both.
            let paragraphs = match (&self.text, &self.paragraphs) {
                (Some(_), Some(_)) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a text says its paragraphs or its text, and not both".to_string(),
                    });
                }
                (None, Some(paragraphs)) => paragraphs_of_call(paragraphs, &id)?,
                (Some(text), None) => {
                    if text.0.trim().is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a text that says nothing is not a text".to_string(),
                        });
                    }
                    vec![text.0.clone()]
                }
                (None, None) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a text says its paragraphs or its text".to_string(),
                    });
                }
            };
            let geometry = json!({
                "at": { "x": x, "y": y },
                "height": height,
                "paragraphs": paragraphs,
            });
            let entity = crate::add_entity(
                session,
                self.block.0,
                &self.name.0,
                "cad.entity.text",
                geometry,
                "cad.entity.text.add",
            )?;
            Ok(Outcome::changed(format!("added the text `{}`", self.name.0))
                .with_data(json!({
                    "id": entity,
                    "name": self.name.0,
                    "paragraphs": paragraphs.len(),
                })))

        }
    }

    /// **Change** the **case** of the texts of a block.
    ///
    /// Every text entity of the block is re-cased in the case asked for:
    /// `sentence`, `lower`, `upper`, `title` or `toggle`; a case that is
    /// not one of them is refused by name.
    cad.text.case {
        area: "cad",
        layer: "cad",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The block whose texts are re-cased.
            block: NodeRef,
            /// The case: `sentence`, `lower`, `upper`, `title` or `toggle`.
            case: Text,
        },
        run: {
            let id = "cad.text.case".to_string();
            let block = self.block.0;
            let Some(case) = Case::of(&self.case.0) else {
                return Err(failed(
                    &id,
                    format!(
                        "`{}` is not a case: the cases are sentence, lower, upper, title and toggle",
                        self.case.0.trim()
                    ),
                ));
            };
            let texts = text_entities(session, block, &id)?;
            if texts.is_empty() {
                return Err(failed(&id, format!("the block `{block}` has no text to re-case")));
            }
            let mut planned: Vec<(u64, Vec<String>, bool)> = Vec::new();
            let mut changed = 0usize;
            for (entity, geometry) in &texts {
                crate::editable::may_edit(session.document(), *entity, &id)?;
                let paragraphs = paragraphs_of(geometry);
                let recased: Vec<String> = paragraphs.iter().map(|text| change_case(text, case)).collect();
                let changed_here = recased != paragraphs;
                if changed_here {
                    changed += 1;
                }
                planned.push((*entity, recased, changed_here));
            }
            for (entity, paragraphs, changed_here) in &planned {
                if *changed_here {
                    set_paragraphs(session, *entity, paragraphs, &id)?;
                }
            }
            let report: Vec<Json> = planned
                .iter()
                .map(|(entity, paragraphs, _)| json!({ "entity": entity, "paragraphs": paragraphs }))
                .collect();
            Ok(Outcome::changed(format!("{changed} text(s) re-cased")).with_data(json!({
                "block": block,
                "case": self.case.0.trim().to_ascii_lowercase(),
                "changed": changed,
                "texts": report,
            })))

        }
    }

    /// **Number** the texts of a block in a sequence.
    ///
    /// The texts are numbered in the order asked for: the block's own
    /// order (`select`, the default), left to right (`x`) or top to
    /// bottom (`y`). The number is put before the text, after it, in its
    /// place or where a text is found; a text without the text to find
    /// is passed over and takes no number.
    cad.text.number {
        area: "cad",
        layer: "cad",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The block whose texts are numbered.
            block: NodeRef,
            /// The order: `select` (the block's order, the default), `x`
            /// (left to right) or `y` (top to bottom).
            sort: Option<Text>,
            /// The first number: a number, or a text to keep its zeros (`"01"`).
            start: Option<Json>,
            /// The step between numbers: a number, or a text.
            increment: Option<Json>,
            /// Where the number goes: `prefix` (the default), `suffix`,
            /// `overwrite` or `find`.
            place: Option<Text>,
            /// The text the number takes the place of, for `find`.
            find: Option<Text>,
            /// What stands between the number and the text, for `prefix`
            /// and `suffix`: a space by default.
            separator: Option<Text>,
        },
        run: {
            let id = "cad.text.number".to_string();
            let block = self.block.0;
            let sort = self.sort.as_ref().map(|sort| sort.0.trim().to_ascii_lowercase()).unwrap_or_else(|| "select".to_string());
            if !matches!(sort.as_str(), "select" | "x" | "y") {
                return Err(failed(
                    &id,
                    format!("`{sort}` is not a sort: the sorts are select, x and y"),
                ));
            }
            let start = match &self.start {
                Some(value) => number_text(value, &id, "start")?,
                None => "1".to_string(),
            };
            let increment = match &self.increment {
                Some(value) => number_text(value, &id, "increment")?,
                None => "1".to_string(),
            };
            let Some(series) = Series::new(&start, &increment) else {
                return Err(failed(&id, "`start` and `increment` are decimal numbers".to_string()));
            };
            let place = place_of(self.place.as_ref(), self.find.as_ref(), self.separator.as_ref(), &id)?;
            let mut texts = text_entities(session, block, &id)?;
            if texts.is_empty() {
                return Err(failed(&id, format!("the block `{block}` has no text to number")));
            }
            match sort.as_str() {
                "x" => texts.sort_by(|a, b| at_of(&a.1, "x").total_cmp(&at_of(&b.1, "x"))),
                "y" => texts.sort_by(|a, b| at_of(&b.1, "y").total_cmp(&at_of(&a.1, "y"))),
                _ => {}
            }
            let mut planned: Vec<(u64, Vec<String>, bool)> = Vec::new();
            let mut numbers: Vec<Json> = Vec::new();
            let mut skipped: Vec<u64> = Vec::new();
            let mut index = 0usize;
            for (entity, geometry) in &texts {
                crate::editable::may_edit(session.document(), *entity, &id)?;
                let paragraphs = paragraphs_of(geometry);
                let number = series.number(index);
                match with_number(&paragraphs, &place, &number) {
                    Some(next) => {
                        let changed_here = next != paragraphs;
                        numbers.push(json!({ "entity": entity, "number": number }));
                        planned.push((*entity, next, changed_here));
                        index += 1;
                    }
                    None => skipped.push(*entity),
                }
            }
            let changed = planned.iter().filter(|(_, _, changed_here)| *changed_here).count();
            for (entity, paragraphs, changed_here) in &planned {
                if *changed_here {
                    set_paragraphs(session, *entity, paragraphs, &id)?;
                }
            }
            Ok(Outcome::changed(format!("{changed} text(s) numbered")).with_data(json!({
                "block": block,
                "sort": sort,
                "numbers": numbers,
                "skipped": skipped,
                "changed": changed,
            })))

        }
    }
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
