//! `craftkit-plugin-maths` — the **maths engine**: the source of an equation,
//! laid out.
//!
//! # What this is
//!
//! An equation is **source** — a few letters, a power, a fraction — and
//! the engine lays that source out into **boxes**: where each piece
//! stands, how wide it is, and how high it stands above the baseline.
//! The drawing of a box is the front end's business; the engine says
//! where the box is and what it holds.
//!
//! The source is a small **TeX**: `x^2`, `x_1`, `\frac{a}{b}`,
//! `\sqrt{x}`, and `{…}` for a group. A command the engine does not
//! know is an error, and the error says where it is.
//!
//! # What this does not do
//!
//! - It does not **run** the equation: an equation is a picture of a
//!   calculation, and the calculation is the tree's own.
//! - It does not **draw**: it lays out, and the drawing is the front
//!   end's.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use craftkit_derive::{Command, Layer};
use craftkit_sdk::serde_json::{self, Value as Json, json};
use craftkit_sdk::{EngineError, Number, Outcome, Text};

/// The size of an equation, in points, when the caller does not say.
pub const DEFAULT_SIZE: f64 = 11.0;

/// The most **characters** the source of an equation may hold.
pub const MAX_SOURCE: usize = 8_192;

/// The maths layer.
#[derive(Layer)]
#[layer(id = "maths", name = "Maths", requires("core"))]
pub struct MathsLayer;

/// Why a source could not be laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// What is wrong.
    pub message: String,
    /// Where it is wrong, in characters from the start of the source.
    pub at: Option<usize>,
}

impl Error {
    /// The error, said the way the answer says it.
    pub fn describe(&self) -> String {
        match self.at {
            Some(at) => format!("equation error at character {at}: {}", self.message),
            None => format!("equation error: {}", self.message),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.describe())
    }
}

impl std::error::Error for Error {}

/// What a **box** of the layout holds.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    /// Ordinary **characters**, drawn with the typeface.
    Glyphs(String),
    /// A **rule**: the line of a fraction.
    Rule {
        /// How thick the rule is.
        thickness: f64,
    },
    /// The **root** of a radical: the sign, and the rule over the
    /// thing under it.
    Radical {
        /// How wide the sign is.
        sign: f64,
        /// How high the rule over the thing is.
        rule: f64,
    },
}

/// A **box** of the layout: what it holds and where it stands.
///
/// The **y** of a box is its baseline, and it grows **downwards**: a
/// box that stands above the baseline has a negative `y`.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What the box holds.
    pub kind: ItemKind,
    /// How far the box stands from the left of the equation.
    pub x: f64,
    /// Where the baseline of the box stands.
    pub y: f64,
    /// How wide the box is.
    pub width: f64,
    /// How high the box stands above its baseline.
    pub height: f64,
    /// How far the box goes below its baseline.
    pub depth: f64,
}

impl Item {
    /// The box, as the answer holds it.
    pub fn to_json(&self) -> Json {
        let mut one = serde_json::Map::new();
        one.insert("x".to_string(), json!(self.x));
        one.insert("y".to_string(), json!(self.y));
        one.insert("width".to_string(), json!(self.width));
        one.insert("height".to_string(), json!(self.height));
        one.insert("depth".to_string(), json!(self.depth));
        match &self.kind {
            ItemKind::Glyphs(text) => {
                one.insert("kind".to_string(), json!("glyphs"));
                one.insert("text".to_string(), json!(text));
            }
            ItemKind::Rule { thickness } => {
                one.insert("kind".to_string(), json!("rule"));
                one.insert("thickness".to_string(), json!(thickness));
            }
            ItemKind::Radical { sign, rule } => {
                one.insert("kind".to_string(), json!("radical"));
                one.insert("sign".to_string(), json!(sign));
                one.insert("rule".to_string(), json!(rule));
            }
        }
        Json::Object(one)
    }
}

/// A **source** of an equation, laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Math {
    /// The **boxes** of the layout, in the order they are drawn.
    pub items: Vec<Item>,
    /// How wide the equation is.
    pub width: f64,
    /// How high the equation stands above its baseline.
    pub height: f64,
    /// How far the equation goes below its baseline.
    pub depth: f64,
    /// The **size** it was laid out at, in points.
    pub size: f64,
}

impl Math {
    /// The layout, as the answer holds it.
    pub fn to_json(&self) -> Json {
        json!({
            "size": self.size,
            "width": self.width,
            "height": self.height,
            "depth": self.depth,
            "items": self.items.iter().map(Item::to_json).collect::<Vec<Json>>(),
        })
    }
}

/// The **pieces** of a source.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    /// Ordinary characters.
    Text(String),
    /// A **group**: `{…}`.
    Group(Vec<Piece>),
    /// A **power**: `…^…`.
    Power(Box<Piece>),
    /// An **index**: `…_…`.
    Index(Box<Piece>),
    /// A **fraction**: `\frac{…}{…}`.
    Fraction(Box<Piece>, Box<Piece>),
    /// A **root**: `\sqrt{…}`.
    Root(Box<Piece>),
}

/// Lay a source out.
///
/// The source is a small TeX, and a command the engine does not know is
/// an error that says where it is.
pub fn layout(source: &str, size: f64) -> Result<Math, Error> {
    if source.chars().count() > MAX_SOURCE {
        return Err(Error {
            message: format!("the source of an equation is at most {MAX_SOURCE} characters"),
            at: None,
        });
    }
    let Some(metrics) = craftkit_font::Metrics::new(size) else {
        return Err(Error { message: format!("{size} is not a size"), at: None });
    };
    let pieces = parse(source)?;
    let mut laid = Lay::new(&metrics);
    let boxes = laid.row(&pieces, 0.0);
    let width = boxes.iter().map(|item| item.x + item.width).fold(0.0_f64, f64::max);
    let height = boxes.iter().map(|item| item.y.abs() + item.height).fold(0.0_f64, f64::max);
    let depth = boxes.iter().map(|item| item.depth + item.y.max(0.0)).fold(0.0_f64, f64::max);
    Ok(Math { items: boxes, width, height, depth, size })
}

/// The **source**, read into its pieces.
fn parse(source: &str) -> Result<Vec<Piece>, Error> {
    let characters: Vec<char> = source.chars().collect();
    let mut at = 0usize;
    let pieces = read_row(&characters, &mut at, None)?;
    if at < characters.len() {
        return Err(Error { message: format!("`{}` is not closed", characters[at]), at: Some(at) });
    }
    Ok(pieces)
}

/// Read the **pieces** of a row, until the end or until the closer.
fn read_row(characters: &[char], at: &mut usize, closer: Option<char>) -> Result<Vec<Piece>, Error> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut text = String::new();
    while *at < characters.len() {
        let character = characters[*at];
        if Some(character) == closer {
            break;
        }
        match character {
            '{' => {
                flush(&mut pieces, &mut text);
                *at += 1;
                let group = read_row(characters, at, Some('}'))?;
                if *at >= characters.len() || characters[*at] != '}' {
                    return Err(Error { message: "a group is not closed".to_string(), at: Some(*at) });
                }
                *at += 1;
                pieces.push(Piece::Group(group));
            }
            '}' => {
                return Err(Error { message: "a group is not closed".to_string(), at: Some(*at) });
            }
            '^' | '_' => {
                flush(&mut pieces, &mut text);
                *at += 1;
                let piece = read_atom(characters, at)?;
                if character == '^' {
                    pieces.push(Piece::Power(Box::new(piece)));
                } else {
                    pieces.push(Piece::Index(Box::new(piece)));
                }
            }
            '\\' => {
                flush(&mut pieces, &mut text);
                let start = *at;
                *at += 1;
                // The **name** of the command: the letters after the
                // backslash.
                let mut name = String::new();
                while let Some(letter) = characters.get(*at).copied() {
                    if letter.is_ascii_alphabetic() {
                        name.push(letter);
                        *at += 1;
                    } else {
                        break;
                    }
                }
                match name.as_str() {
                    "frac" => {
                        let top = read_group(characters, at)?;
                        let bottom = read_group(characters, at)?;
                        pieces.push(Piece::Fraction(Box::new(top), Box::new(bottom)));
                    }
                    "sqrt" => {
                        let inside = read_group(characters, at)?;
                        pieces.push(Piece::Root(Box::new(inside)));
                    }
                    _ => {
                        return Err(Error {
                            message: format!("undefined control sequence: \\{name}"),
                            at: Some(start),
                        });
                    }
                }
            }
            other => {
                text.push(other);
                *at += 1;
            }
        }
    }
    flush(&mut pieces, &mut text);
    Ok(pieces)
}

/// Read the **group** a command takes: `{…}`, or a single piece.
fn read_group(characters: &[char], at: &mut usize) -> Result<Piece, Error> {
    match characters.get(*at).copied() {
        Some('{') => {
            *at += 1;
            let group = read_row(characters, at, Some('}'))?;
            if *at >= characters.len() || characters[*at] != '}' {
                return Err(Error { message: "a group is not closed".to_string(), at: Some(*at) });
            }
            *at += 1;
            Ok(Piece::Group(group))
        }
        Some('\\') | Some('^') | Some('_') => {
            let piece = read_atom(characters, at)?;
            Ok(piece)
        }
        Some(other) => {
            *at += 1;
            Ok(Piece::Text(other.to_string()))
        }
        None => Err(Error { message: "a group is missing".to_string(), at: Some(*at) }),
    }
}

/// Read the **piece** a power or an index takes.
fn read_atom(characters: &[char], at: &mut usize) -> Result<Piece, Error> {
    match characters.get(*at).copied() {
        Some('{') => {
            *at += 1;
            let group = read_row(characters, at, Some('}'))?;
            if *at >= characters.len() || characters[*at] != '}' {
                return Err(Error { message: "a group is not closed".to_string(), at: Some(*at) });
            }
            *at += 1;
            Ok(Piece::Group(group))
        }
        Some('\\') => {
            read_row(characters, at, Some('}'))?;
            Err(Error { message: "a command is not finished".to_string(), at: Some(*at) })
        }
        Some(other) => {
            *at += 1;
            Ok(Piece::Text(other.to_string()))
        }
        None => Err(Error { message: "a power or an index has nothing under it".to_string(), at: Some(*at) }),
    }
}

/// Put the **text** gathered into a piece.
fn flush(pieces: &mut Vec<Piece>, text: &mut String) {
    if text.is_empty() {
        return;
    }
    pieces.push(Piece::Text(std::mem::take(text)));
}

/// The **layouter**: the metrics the boxes are measured with.
struct Lay<'a> {
    metrics: &'a craftkit_font::Metrics,
    font: &'a craftkit_font::Font,
}

impl<'a> Lay<'a> {
    /// The layouter, with the typeface it measures with.
    fn new(metrics: &'a craftkit_font::Metrics) -> Self {
        Self { metrics, font: craftkit_font::Font::builtin() }
    }

    /// The **width** of some characters.
    fn width_of(&self, text: &str) -> f64 {
        let unit = self.metrics.unit();
        text.chars().map(|character| self.font.advance(character).unwrap_or(0.0) * unit).sum()
    }

    /// Lay a **row** of pieces out, from the left.
    fn row(&mut self, pieces: &[Piece], at: f64) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        let mut x = at;
        for piece in pieces {
            let box_ = self.piece(piece, x);
            x += box_.width;
            items.extend(box_.items);
        }
        items
    }

    /// Lay one **piece** out, at the given place.
    fn piece(&mut self, piece: &Piece, at: f64) -> Boxed {
        match piece {
            Piece::Text(text) => {
                let width = self.width_of(text);
                Boxed {
                    width,
                    items: vec![Item {
                        kind: ItemKind::Glyphs(text.clone()),
                        x: at,
                        y: 0.0,
                        width,
                        height: self.metrics.em,
                        depth: -self.metrics.descent,
                    }],
                }
            }
            Piece::Group(pieces) => {
                let items = self.row(pieces, at);
                let width = items.iter().map(|item| item.x + item.width - at).fold(0.0_f64, f64::max);
                Boxed { width, items }
            }
            Piece::Power(inner) => self.script(inner, at, true),
            Piece::Index(inner) => self.script(inner, at, false),
            Piece::Fraction(top, bottom) => self.fraction(top, bottom, at),
            Piece::Root(inner) => self.root(inner, at),
        }
    }

    /// Lay a **power** or an **index** out: the piece, smaller and
    /// raised or lowered.
    fn script(&mut self, inner: &Piece, at: f64, up: bool) -> Boxed {
        let scale = 0.7_f64;
        let box_ = self.piece(inner, at);
        let shift = if up { -0.4 * self.metrics.em } else { 0.15 * self.metrics.em };
        let items = box_
            .items
            .into_iter()
            .map(|item| Item {
                kind: item.kind,
                x: at + (item.x - at) * scale,
                y: item.y * scale + shift,
                width: item.width * scale,
                height: item.height * scale,
                depth: item.depth * scale,
            })
            .collect();
        Boxed { width: box_.width * scale, items }
    }

    /// Lay a **fraction** out: the top, the rule and the bottom.
    fn fraction(&mut self, top: &Piece, bottom: &Piece, at: f64) -> Boxed {
        let scale = 0.85_f64;
        let thickness = 0.04 * self.metrics.em;
        let gap = 0.15 * self.metrics.em;
        let pad = 0.12 * self.metrics.em;
        let top_box = self.piece(top, at);
        let bottom_box = self.piece(bottom, at);
        let width = top_box.width.max(bottom_box.width);
        let top_depth = top_box.depth_of();
        let bottom_height = bottom_box.height_of();
        let mut items: Vec<Item> = Vec::new();
        // The **top** of the fraction stands above the rule.
        let top_y = -(thickness / 2.0 + gap) - top_depth;
        for item in top_box.items {
            items.push(Item {
                kind: item.kind,
                x: at + (item.x - at) * scale + (width - top_box.width * scale) / 2.0,
                y: top_y + (item.y + top_depth) * scale,
                width: item.width * scale,
                height: item.height * scale,
                depth: item.depth * scale,
            });
        }
        // The **bottom** of the fraction stands below the rule.
        let bottom_y = thickness / 2.0 + gap + bottom_height;
        for item in bottom_box.items {
            items.push(Item {
                kind: item.kind,
                x: at + (item.x - at) * scale + (width - bottom_box.width * scale) / 2.0,
                y: bottom_y + (item.y + bottom_height) * scale,
                width: item.width * scale,
                height: item.height * scale,
                depth: item.depth * scale,
            });
        }
        // The **rule** between them.
        items.push(Item {
            kind: ItemKind::Rule { thickness },
            x: at - pad,
            y: -thickness / 2.0,
            width: width + 2.0 * pad,
            height: thickness,
            depth: thickness,
        });
        Boxed { width: width + 2.0 * pad, items }
    }

    /// Lay a **root** out: the sign, and the thing under it.
    fn root(&mut self, inner: &Piece, at: f64) -> Boxed {
        let sign = 0.55 * self.metrics.em;
        let rule = 0.08 * self.metrics.em;
        let box_ = self.piece(inner, at + sign);
        let height = box_.height_of();
        let depth = box_.depth_of();
        let width = box_.width;
        let mut items: Vec<Item> = vec![Item {
            kind: ItemKind::Radical { sign, rule },
            x: at,
            y: 0.0,
            width: sign + width,
            height: height + rule,
            depth,
        }];
        items.extend(box_.items);
        Boxed { width: sign + width, items }
    }
}

/// A **box**: the items of a piece, and how wide it is.
struct Boxed {
    width: f64,
    items: Vec<Item>,
}

impl Boxed {
    /// How high the box stands above its baseline.
    fn height_of(&self) -> f64 {
        self.items.iter().map(|item| item.height - item.y).fold(0.0_f64, f64::max)
    }

    /// How far the box goes below its baseline.
    fn depth_of(&self) -> f64 {
        self.items.iter().map(|item| item.depth + item.y.max(0.0)).fold(0.0_f64, f64::max)
    }
}

/// **Lay out** the source of an equation.
#[derive(Command)]
#[command(id = "maths.equation.layout", area = "maths", layer = "maths", icon = "code")]
pub struct LayoutEquation {
    /// The source of the equation.
    pub source: Text,
    /// The size of it, in points. Without it, 11.
    pub size: Option<Number>,
}

impl LayoutEquation {
    /// Lay the source out, and say what it holds.
    fn run(&self, _session: &mut craftkit_sdk::Session) -> Result<Outcome, EngineError> {
        // The **command** is named here, so a reader that reads the
        // battery knows what the engine answers to.
        let size = self.size.as_ref().map(|size| size.0).unwrap_or(DEFAULT_SIZE);
        let source = self.source.0.as_str();
        let math = layout(source, size).map_err(|error| EngineError::Failed {
            id: "maths.equation.layout".to_string(),
            message: error.describe(),
        })?;
        Ok(Outcome::new("the equation is laid out").with_data(math.to_json()))
    }
}

// The whole of the battery, on every target.
//
// One name that keeps the command in the program, on every target —
// including `wasm32-unknown-unknown`, whose linker drops a crate that
// nothing names. See the SDK's `anchor` module.
craftkit_sdk::plugin_anchor!(MathsLayer, LayoutEquation);
