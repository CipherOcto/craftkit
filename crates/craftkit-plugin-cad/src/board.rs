//! The **board**: a printed-circuit board read from KiCad's s-expression file.
//!
//! # What this is
//!
//! A **board** is a node of the cad battery that holds what a KiCad PCB file
//! says: its thickness, its layer table, its nets, its **outline** (the closed
//! contours on `Edge.Cuts`), its **footprints** with their pads, its **tracks**
//! (segments and arcs), its **vias** and its **zones** (the filled polygons).
//!
//! The file is read as KiCad writes it: a single s-expression rooted at
//! `kicad_pcb`. Coordinates are kept in the file's own frame — X right, Y down
//! — and the facts say `"frame": "kicad"` so that nobody mistakes them for a
//! Y-up drawing's. The board is stored on the node as it was read; the counts
//! and the bounds are **derived** every time the board is evaluated and are
//! never stored.
//!
//! # The rules
//!
//! - the file is **untrusted input**: its bytes, its tokens, its list nesting,
//!   its numbers, its strings and every item it holds are capped, and passing
//!   a cap is refused by name;
//! - the root is `kicad_pcb`, and a file that is not a board is refused by
//!   name;
//! - a malformed item — a missing position, a size that is not above zero, a
//!   number that is not finite or past its bound — is refused by name, and a
//!   refused import writes no node;
//! - an `Edge.Cuts` contour that does not close is dropped with a warning, and
//!   ends within 0.01 mm of each other are joined as one corner, the way
//!   KiCad's own STEP export joins them;
//! - a board has a name that is not empty and no second board of the same
//!   name is put beside it.

use std::collections::HashMap;

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Canvas, Document, EngineError, Node, Outcome, Point, Text};

/// The most bytes of a board file that are read.
///
/// A board of a hundred megabytes is past any board a person draws, and the
/// file is refused before it is read.
const MAX_BOARD_BYTES: u64 = 64 * 1024 * 1024;

/// The most tokens one board file may hold.
const MAX_BOARD_TOKENS: usize = 2_000_000;

/// The deepest list nesting one board file may hold.
const MAX_BOARD_DEPTH: usize = 64;

/// The largest magnitude of a number in a board file, in millimetres or degrees.
const MAX_BOARD_NUMBER: f64 = 1e9;

/// The most characters a quoted string in a board file may hold.
const MAX_BOARD_STRING: usize = 16_384;

/// The most footprints one board may hold.
const MAX_BOARD_FOOTPRINTS: usize = 10_000;

/// The most pads one board may hold.
const MAX_BOARD_PADS: usize = 100_000;

/// The most tracks one board may hold.
const MAX_BOARD_TRACKS: usize = 100_000;

/// The most vias one board may hold.
const MAX_BOARD_VIAS: usize = 50_000;

/// The most zones one board may hold.
const MAX_BOARD_ZONES: usize = 10_000;

/// The most points one board's geometry may hold.
const MAX_BOARD_POINTS: usize = 500_000;

/// The most fields one footprint may hold.
const MAX_BOARD_FIELDS: usize = 64;

/// The most warnings one board reports.
const MAX_BOARD_WARNINGS: usize = 64;

/// The thickness a board has when its file says none, in millimetres.
const DEFAULT_THICKNESS: f64 = 1.6;

/// The thinnest board a file may ask for, in millimetres.
const MIN_THICKNESS: f64 = 0.01;

/// The thickest board a file may ask for, in millimetres.
const MAX_THICKNESS: f64 = 1000.0;

/// How finely an arc or a circle is drawn as a polyline, in millimetres.
const CURVE_TOLERANCE: f64 = 0.02;

/// The most segments one arc or circle is drawn with.
const MAX_CURVE_SEGMENTS: usize = 4_096;

/// How far apart two `Edge.Cuts` ends may be and still be one corner, in
/// millimetres — the join KiCad's own STEP export makes by default.
const OUTLINE_JOIN: f64 = 0.01;

/// One **item** of an s-expression: an atom (quoted or not) or a list.
enum Expr {
    /// A word or a string.
    Atom(String),
    /// A parenthesised list.
    List(Vec<Expr>),
}

impl Expr {
    /// The first atom of a list: what the list **is**.
    fn head(&self) -> Option<&str> {
        match self {
            Expr::List(items) => items.first().and_then(Expr::atom),
            Expr::Atom(_) => None,
        }
    }

    /// The atom a node is, if it is an atom.
    fn atom(&self) -> Option<&str> {
        match self {
            Expr::Atom(text) => Some(text),
            Expr::List(_) => None,
        }
    }

    /// The children of a list, or nothing for an atom.
    fn children(&self) -> &[Expr] {
        match self {
            Expr::List(items) => items,
            Expr::Atom(_) => &[],
        }
    }

    /// The first child of a list whose head is `name`.
    fn field(&self, name: &str) -> Option<&Expr> {
        self.children().iter().skip(1).find(|item| item.head() == Some(name))
    }
}

/// One **token** of an s-expression.
enum Token {
    /// An opening bracket.
    Open,
    /// A closing bracket.
    Close,
    /// A word or a string.
    Atom(String),
}

/// **Tokenise** the board's s-expression text.
///
/// Parentheses outside strings are the structure; a quoted string keeps its
/// spaces and its escapes; anything else is an atom up to the next space or
/// bracket. A token count past the cap and a string past its cap are refused
/// by name.
fn tokens(source: &str) -> Result<Vec<Token>, String> {
    let mut out: Vec<Token> = Vec::new();
    let mut at = 0usize;
    while at < source.len() {
        let Some(current) = source[at..].chars().next() else { break };
        if current.is_whitespace() {
            at += current.len_utf8();
            continue;
        }
        match current {
            '(' => {
                out.push(Token::Open);
                at += 1;
            }
            ')' => {
                out.push(Token::Close);
                at += 1;
            }
            '"' => {
                at += 1;
                let mut text = String::new();
                let mut closed = false;
                while at < source.len() {
                    let Some(glyph) = source[at..].chars().next() else { break };
                    if glyph == '\\' {
                        at += 1;
                        let Some(escaped) = source[at..].chars().next() else {
                            return Err("a quoted string of the board ends in a backslash".to_string());
                        };
                        match escaped {
                            'n' => text.push('\n'),
                            't' => text.push('\t'),
                            'r' => text.push('\r'),
                            '"' => text.push('"'),
                            '\\' => text.push('\\'),
                            other => {
                                text.push('\\');
                                text.push(other);
                            }
                        }
                        at += escaped.len_utf8();
                    } else if glyph == '"' {
                        at += 1;
                        closed = true;
                        break;
                    } else {
                        text.push(glyph);
                        at += glyph.len_utf8();
                    }
                    if text.len() > MAX_BOARD_STRING {
                        return Err(format!(
                            "a string of the board is longer than {MAX_BOARD_STRING} characters"
                        ));
                    }
                }
                if !closed {
                    return Err("a quoted string of the board is not closed".to_string());
                }
                out.push(Token::Atom(text));
            }
            _ => {
                let start = at;
                while at < source.len() {
                    let Some(glyph) = source[at..].chars().next() else { break };
                    if glyph.is_whitespace() || glyph == '(' || glyph == ')' || glyph == '"' {
                        break;
                    }
                    at += glyph.len_utf8();
                }
                if at == start {
                    return Err(format!("a character of the board cannot be read: `{current}`"));
                }
                out.push(Token::Atom(source[start..at].to_string()));
            }
        }
        if out.len() > MAX_BOARD_TOKENS {
            return Err(format!("the board has more than {MAX_BOARD_TOKENS} tokens"));
        }
    }
    Ok(out)
}

/// **Parse** one expression from the token stream.
///
/// The nesting is bounded: a file that nests deeper than the cap is refused
/// by name rather than overflowing the stack.
fn parse_expr(tokens: &[Token], at: &mut usize, depth: usize) -> Result<Expr, String> {
    if depth > MAX_BOARD_DEPTH {
        return Err(format!("the board nests more than {MAX_BOARD_DEPTH} lists deep"));
    }
    let Some(token) = tokens.get(*at) else {
        return Err("the board ends in the middle of a list".to_string());
    };
    *at += 1;
    match token {
        Token::Atom(text) => Ok(Expr::Atom(text.clone())),
        Token::Close => Err("the board has a closing bracket with no opening bracket".to_string()),
        Token::Open => {
            let mut items = Vec::new();
            loop {
                match tokens.get(*at) {
                    None => return Err("the board ends in the middle of a list".to_string()),
                    Some(Token::Close) => {
                        *at += 1;
                        return Ok(Expr::List(items));
                    }
                    Some(_) => items.push(parse_expr(tokens, at, depth + 1)?),
                }
            }
        }
    }
}

/// The **numbers** of a list field, each finite and within its bound.
fn numbers_of(field: &Expr, what: &str) -> Result<Vec<f64>, String> {
    let Expr::List(items) = field else {
        return Err(format!("{what} is a list of numbers"));
    };
    let mut out = Vec::with_capacity(items.len().saturating_sub(1));
    for item in items.iter().skip(1) {
        let Some(atom) = item.atom() else {
            return Err(format!("{what} is a list of numbers, and one of its values is a list"));
        };
        let Ok(number) = atom.parse::<f64>() else {
            return Err(format!("{what} is a list of numbers, and `{atom}` is not one"));
        };
        if !number.is_finite() || number.abs() > MAX_BOARD_NUMBER {
            return Err(format!("{what} holds a number out of range: {number}"));
        }
        out.push(number);
    }
    Ok(out)
}

/// A **point** field of two numbers.
fn required_point(expr: &Expr, name: &str, what: &str) -> Result<[f64; 2], String> {
    let Some(field) = expr.field(name) else {
        return Err(format!("{what} has no `{name}`"));
    };
    let numbers = numbers_of(field, &format!("the `{name}` of {what}"))?;
    if numbers.len() < 2 {
        return Err(format!("the `{name}` of {what} is a point of two numbers"));
    }
    Ok([numbers[0], numbers[1]])
}

/// The **position** of an item: `at` with two numbers and an optional turn.
fn at_of(expr: &Expr, what: &str) -> Result<[f64; 3], String> {
    let Some(field) = expr.field("at") else {
        return Err(format!("{what} has no position"));
    };
    let numbers = numbers_of(field, &format!("the position of {what}"))?;
    if numbers.len() < 2 || numbers.len() > 3 {
        return Err(format!("the position of {what} is two numbers and an optional turn"));
    }
    Ok([numbers[0], numbers[1], numbers.get(2).copied().unwrap_or(0.0)])
}

/// The **layer** of an item, when it names one.
fn layer_of(expr: &Expr) -> Option<String> {
    let field = expr.field("layer")?;
    field.children().iter().skip(1).find_map(|item| item.atom().map(str::to_string))
}

/// The **strings** of a list field, such as `(layers "F.Cu" "B.Cu")`.
fn strings_of(expr: &Expr, name: &str) -> Vec<String> {
    let Some(field) = expr.field(name) else {
        return Vec::new();
    };
    field.children().iter().skip(1).filter_map(|item| item.atom().map(str::to_string)).collect()
}

/// A **warning** is kept, up to the cap; past the cap the warnings stop.
fn note(warnings: &mut Vec<String>, message: String) {
    if warnings.len() < MAX_BOARD_WARNINGS {
        warnings.push(message);
    }
}

/// A **stroke** of geometry: the points that draw it and whether it closes.
struct Stroke {
    /// The points, in order.
    points: Vec<[f64; 2]>,
    /// Whether the last point joins the first.
    closed: bool,
}

/// The **distance** between two points of the board.
fn length_between(one: [f64; 2], other: [f64; 2]) -> f64 {
    ((one[0] - other[0]).powi(2) + (one[1] - other[1]).powi(2)).sqrt()
}

/// A **circle** drawn as a polyline within the curve tolerance.
fn circle_points(center: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
    if !(radius.is_finite() && radius > 1e-6) {
        return Vec::new();
    }
    let count =
        ((std::f64::consts::TAU * radius / CURVE_TOLERANCE).ceil() as usize).clamp(8, MAX_CURVE_SEGMENTS);
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let angle = std::f64::consts::TAU * index as f64 / count as f64;
        out.push([center[0] + radius * angle.cos(), center[1] + radius * angle.sin()]);
    }
    out
}

/// A **circular arc** through its start, its middle and its end, drawn as a
/// polyline within the curve tolerance.
fn arc_points(start: [f64; 2], middle: [f64; 2], end: [f64; 2]) -> Vec<[f64; 2]> {
    let (a, b, c) = (start, middle, end);
    let determinant = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if determinant.abs() < 1e-12 {
        return vec![a, c];
    }
    let centre_x = ((a[0] * a[0] + a[1] * a[1]) * (b[1] - c[1])
        + (b[0] * b[0] + b[1] * b[1]) * (c[1] - a[1])
        + (c[0] * c[0] + c[1] * c[1]) * (a[1] - b[1]))
        / determinant;
    let centre_y = ((a[0] * a[0] + a[1] * a[1]) * (c[0] - b[0])
        + (b[0] * b[0] + b[1] * b[1]) * (a[0] - c[0])
        + (c[0] * c[0] + c[1] * c[1]) * (b[0] - a[0]))
        / determinant;
    let centre = [centre_x, centre_y];
    let radius = length_between(centre, a);
    if !(radius.is_finite() && radius > 1e-9) {
        return vec![a, c];
    }
    let angle = |point: [f64; 2]| (point[1] - centre[1]).atan2(point[0] - centre[0]);
    let (first, middle_angle, last) = (angle(a), angle(b), angle(c));
    let normalized = |value: f64| value.rem_euclid(std::f64::consts::TAU);
    let counterclockwise = normalized(middle_angle - first) <= normalized(last - first);
    let sweep = if counterclockwise { normalized(last - first) } else { -normalized(first - last) };
    let count = ((sweep.abs() * radius / CURVE_TOLERANCE).ceil() as usize).clamp(2, MAX_CURVE_SEGMENTS);
    let mut out = Vec::with_capacity(count + 1);
    for index in 0..=count {
        let turn = first + sweep * index as f64 / count as f64;
        out.push([centre[0] + radius * turn.cos(), centre[1] + radius * turn.sin()]);
    }
    out
}

/// A **Bézier curve** through its four control points, drawn as a polyline
/// within the curve tolerance.
fn bezier_points(points: [[f64; 2]; 4]) -> Vec<[f64; 2]> {
    let rough = length_between(points[0], points[1])
        + length_between(points[1], points[2])
        + length_between(points[2], points[3]);
    let count = ((rough / CURVE_TOLERANCE).ceil() as usize).clamp(4, MAX_CURVE_SEGMENTS);
    let mut out = Vec::with_capacity(count + 1);
    for index in 0..=count {
        let turn = index as f64 / count as f64;
        let left = 1.0 - turn;
        let x = left * left * left * points[0][0]
            + 3.0 * left * left * turn * points[1][0]
            + 3.0 * left * turn * turn * points[2][0]
            + turn * turn * turn * points[3][0];
        let y = left * left * left * points[0][1]
            + 3.0 * left * left * turn * points[1][1]
            + 3.0 * left * turn * turn * points[2][1]
            + turn * turn * turn * points[3][1];
        out.push([x, y]);
    }
    out
}

/// The **points** of a list of `(xy x y)` items.
fn xy_points(expr: &Expr, what: &str) -> Result<Vec<[f64; 2]>, String> {
    let Some(field) = expr.field("pts") else {
        return Err(format!("{what} has no `pts`"));
    };
    let mut out = Vec::new();
    for item in field.children().iter().skip(1) {
        if item.head() != Some("xy") {
            continue;
        }
        let numbers = numbers_of(item, &format!("a point of {what}"))?;
        if numbers.len() < 2 {
            return Err(format!("a point of {what} is two numbers"));
        }
        out.push([numbers[0], numbers[1]]);
    }
    if out.is_empty() {
        return Err(format!("{what} has no points"));
    }
    Ok(out)
}

/// The **stroke** a board graphic draws, for the kinds the reader knows.
fn graphic_stroke(kind: &str, item: &Expr, what: &str, budget: &mut usize) -> Result<Option<Stroke>, String> {
    let stroke = match kind {
        "gr_line" | "fp_line" => {
            let start = required_point(item, "start", what)?;
            let end = required_point(item, "end", what)?;
            Stroke { points: vec![start, end], closed: false }
        }
        "gr_rect" | "fp_rect" => {
            let start = required_point(item, "start", what)?;
            let end = required_point(item, "end", what)?;
            Stroke { points: vec![start, [end[0], start[1]], end, [start[0], end[1]]], closed: true }
        }
        "gr_arc" | "fp_arc" => {
            let start = required_point(item, "start", what)?;
            let middle = required_point(item, "mid", what)?;
            let end = required_point(item, "end", what)?;
            Stroke { points: arc_points(start, middle, end), closed: false }
        }
        "gr_circle" | "fp_circle" => {
            let centre = required_point(item, "center", what)?;
            let rim = required_point(item, "end", what)?;
            Stroke { points: circle_points(centre, length_between(centre, rim)), closed: true }
        }
        "gr_poly" | "fp_poly" => {
            let points = xy_points(item, what)?;
            Stroke { points, closed: true }
        }
        "gr_curve" | "fp_curve" | "bezier" => {
            let points = xy_points(item, what)?;
            if points.len() != 4 {
                return Err(format!("{what} is a curve of four control points and holds {}", points.len()));
            }
            Stroke { points: bezier_points([points[0], points[1], points[2], points[3]]), closed: false }
        }
        _ => return Ok(None),
    };
    if stroke.points.len() < 2 {
        return Ok(None);
    }
    budget_add(budget, stroke.points.len(), what)?;
    Ok(Some(stroke))
}

/// Charge `count` points against the board's point budget.
fn budget_add(budget: &mut usize, count: usize, what: &str) -> Result<(), String> {
    *budget = budget.saturating_add(count);
    if *budget > MAX_BOARD_POINTS {
        return Err(format!("{what} takes the board past {MAX_BOARD_POINTS} points"));
    }
    Ok(())
}

/// **Join** the `Edge.Cuts` segments into closed contours.
///
/// A contour closes when its last end comes within [`OUTLINE_JOIN`] of its
/// first start; an open contour is dropped with a warning. An endpoint map by
/// cell keeps the search linear in the number of segments.
fn join_outline(segments: Vec<([f64; 2], [f64; 2])>, warnings: &mut Vec<String>) -> Vec<Vec<[f64; 2]>> {
    let key = |point: [f64; 2]| -> (i64, i64) {
        ((point[0] / OUTLINE_JOIN).round() as i64, (point[1] / OUTLINE_JOIN).round() as i64)
    };
    let near = |one: [f64; 2], other: [f64; 2]| length_between(one, other) <= OUTLINE_JOIN;
    let mut used = vec![false; segments.len()];
    let mut ends: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, (start, end)) in segments.iter().enumerate() {
        ends.entry(key(*start)).or_default().push(index);
        ends.entry(key(*end)).or_default().push(index);
    }
    let mut contours: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut dropped = false;
    for start_index in 0..segments.len() {
        if used[start_index] {
            continue;
        }
        used[start_index] = true;
        let (first, mut tip) = segments[start_index];
        if near(first, tip) {
            continue;
        }
        let mut chain = vec![first, tip];
        let mut closed = false;
        for _ in 0..segments.len() {
            let cell = key(tip);
            let mut next: Option<[f64; 2]> = None;
            'search: for across in -1..=1 {
                for down in -1..=1 {
                    let Some(candidates) = ends.get(&(cell.0 + across, cell.1 + down)) else {
                        continue;
                    };
                    for &index in candidates {
                        if used[index] {
                            continue;
                        }
                        let (a, b) = segments[index];
                        if near(a, tip) {
                            used[index] = true;
                            next = Some(b);
                            break 'search;
                        }
                        if near(b, tip) {
                            used[index] = true;
                            next = Some(a);
                            break 'search;
                        }
                    }
                }
            }
            let Some(next) = next else { break };
            if near(next, first) {
                closed = chain.len() >= 3;
                break;
            }
            chain.push(next);
            tip = next;
        }
        if closed && chain.len() >= 3 {
            contours.push(chain);
        } else {
            dropped = true;
        }
    }
    if dropped {
        note(warnings, "an open Edge.Cuts contour was dropped".to_string());
    }
    contours
}

/// The **drill** of a pad: one size or two, skipping a word such as `oval`.
fn drill_of(expr: &Expr, what: &str) -> Result<Option<[f64; 2]>, String> {
    let Some(field) = expr.field("drill") else {
        return Ok(None);
    };
    let mut sizes: Vec<f64> = Vec::new();
    for item in field.children().iter().skip(1) {
        let Some(atom) = item.atom() else {
            continue;
        };
        let Ok(number) = atom.parse::<f64>() else {
            continue;
        };
        if !number.is_finite() || number <= 0.0 || number > MAX_BOARD_NUMBER {
            return Err(format!("the drill of {what} is not a length above zero: {number}"));
        }
        sizes.push(number);
    }
    match sizes.len() {
        0 => Ok(None),
        1 => Ok(Some([sizes[0], sizes[0]])),
        _ => {
            let size = [sizes[0], sizes[1]];
            if size[0] <= 0.0 || size[1] <= 0.0 {
                return Err(format!("the drill of {what} is not a length above zero"));
            }
            Ok(Some(size))
        }
    }
}

/// A **pad** of a footprint.
fn parse_pad(expr: &Expr, what: &str, pads: &mut usize, budget: &mut usize) -> Result<Json, String> {
    *pads = pads.saturating_add(1);
    if *pads > MAX_BOARD_PADS {
        return Err(format!("the board has more than {MAX_BOARD_PADS} pads"));
    }
    let children = expr.children();
    let number = children.get(1).and_then(Expr::atom).unwrap_or("").to_string();
    let kind = children.get(2).and_then(Expr::atom).unwrap_or("").to_string();
    if kind.is_empty() {
        return Err(format!("{what} has no pad kind"));
    }
    let shape = children.get(3).and_then(Expr::atom).unwrap_or("rect").to_string();
    let at = at_of(expr, what)?;
    let Some(size_field) = expr.field("size") else {
        return Err(format!("the pad `{number}` of {what} has no size"));
    };
    let size = numbers_of(size_field, &format!("the size of the pad `{number}` of {what}"))?;
    if size.len() < 2 || size[0] <= 0.0 || size[1] <= 0.0 {
        return Err(format!("the pad `{number}` of {what} has a size that is not above zero"));
    }
    let layers = strings_of(expr, "layers");
    let drill = drill_of(expr, &format!("the pad `{number}` of {what}"))?;
    budget_add(budget, 1, "a pad")?;
    Ok(json!({
        "number": number,
        "kind": kind,
        "shape": shape,
        "at": { "x": at[0], "y": at[1], "rot": at[2] },
        "size": { "w": size[0], "h": size[1] },
        "layers": layers,
        "drill": match drill {
            Some(size) => json!({ "w": size[0], "h": size[1] }),
            None => Json::Null,
        },
    }))
}

/// A **footprint**: its name, its reference and value, its place, its pads
/// and its fields.
fn parse_footprint(
    expr: &Expr,
    footprints: &mut usize,
    pads: &mut usize,
    budget: &mut usize,
) -> Result<Json, String> {
    *footprints = budget_check(*footprints + 1, MAX_BOARD_FOOTPRINTS, "footprints")?;
    let name = expr.children().get(1).and_then(Expr::atom).unwrap_or("").to_string();
    let what = if name.is_empty() { "a footprint".to_string() } else { format!("the footprint `{name}`") };
    let at = at_of(expr, &what)?;
    let layer = layer_of(expr).unwrap_or_default();
    let mut fields: Map<String, Json> = Map::new();
    for child in expr.children().iter().skip(1) {
        match child.head() {
            Some("property") => {
                let key = child.children().get(1).and_then(Expr::atom).unwrap_or("");
                let value = child.children().get(2).and_then(Expr::atom).unwrap_or("");
                if key.is_empty() {
                    continue;
                }
                if fields.len() >= MAX_BOARD_FIELDS && !fields.contains_key(key) {
                    return Err(format!("{what} has more than {MAX_BOARD_FIELDS} fields"));
                }
                fields.insert(key.to_string(), json!(value));
            }
            Some("fp_text") => {
                let kind = child.children().get(1).and_then(Expr::atom).unwrap_or("");
                let text = child.children().get(2).and_then(Expr::atom).unwrap_or("");
                let key = match kind {
                    "reference" => Some("Reference"),
                    "value" => Some("Value"),
                    _ => None,
                };
                if let Some(key) = key
                    && !fields.contains_key(key)
                {
                    fields.insert(key.to_string(), json!(text));
                }
            }
            _ => {}
        }
    }
    let reference = fields.get("Reference").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let value = fields.get("Value").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut pad_list: Vec<Json> = Vec::new();
    for child in expr.children().iter().skip(1) {
        if child.head() != Some("pad") {
            continue;
        }
        pad_list.push(parse_pad(child, &what, pads, budget)?);
    }
    budget_add(budget, 1, "a footprint")?;
    Ok(json!({
        "name": name,
        "reference": reference,
        "value": value,
        "layer": layer,
        "at": { "x": at[0], "y": at[1], "rot": at[2] },
        "fields": Json::Object(fields),
        "pads": pad_list,
    }))
}

/// Check a count against its cap, naming what passed it.
fn budget_check(count: usize, cap: usize, what: &str) -> Result<usize, String> {
    if count > cap {
        return Err(format!("the board has more than {cap} {what}"));
    }
    Ok(count)
}

/// A **number** of a list's first value, which is a whole number when it is
/// an identifier such as a net number.
fn rounded_id(field: &Expr, what: &str) -> Result<Option<i64>, String> {
    let numbers = numbers_of(field, what)?;
    let Some(first) = numbers.first().copied() else {
        return Ok(None);
    };
    if !first.is_finite() || first < 0.0 || first.fract() != 0.0 || first > 1_000_000_000.0 {
        return Err(format!("{what} is not a whole number: {first}"));
    }
    Ok(Some(first as i64))
}

/// The **net** number an item carries, when it names one.
fn net_of(expr: &Expr, what: &str) -> Result<Option<i64>, String> {
    let Some(field) = expr.field("net") else {
        return Ok(None);
    };
    rounded_id(field, &format!("the net of {what}"))
}

/// The **whole board** the file holds.
struct Board {
    /// Its thickness in millimetres.
    thickness: f64,
    /// Its layer table: `{ id, name, kind }`.
    layers: Vec<Json>,
    /// Its nets: `{ id, name }`.
    nets: Vec<Json>,
    /// Its closed outline contours, in the file's frame.
    outlines: Vec<Vec<[f64; 2]>>,
    /// Its footprints.
    footprints: Vec<Json>,
    /// Its tracks: segments and arcs.
    tracks: Vec<Json>,
    /// Its vias.
    vias: Vec<Json>,
    /// Its filled zones.
    zones: Vec<Json>,
    /// The warnings the reader collected.
    warnings: Vec<String>,
}

impl Board {
    /// The board's **data**: what the node stores, and what the facts report.
    fn json(&self, name: &str) -> Json {
        json!({
            "name": name,
            "frame": "kicad",
            "thickness": self.thickness,
            "layers": self.layers,
            "nets": self.nets,
            "outlines": self.outlines,
            "footprints": self.footprints,
            "tracks": self.tracks,
            "vias": self.vias,
            "zones": self.zones,
            "warnings": self.warnings,
        })
    }

    /// How many pads all the footprints hold.
    fn pads(&self) -> usize {
        self.footprints
            .iter()
            .map(|footprint| footprint.get("pads").and_then(|pads| pads.as_array()).map_or(0, Vec::len))
            .sum()
    }
}

/// **Parse** a KiCad board from its text.
fn parse_board(source: &str) -> Result<Board, String> {
    if source.len() as u64 > MAX_BOARD_BYTES {
        return Err(format!("the board is larger than {MAX_BOARD_BYTES} bytes"));
    }
    let stream = tokens(source)?;
    let mut at = 0usize;
    let root = parse_expr(&stream, &mut at, 0)?;
    if root.head() != Some("kicad_pcb") {
        let found = root.head().unwrap_or("an atom");
        return Err(format!(
            "not a KiCad board file: its root is `{found}` and a board's root is `kicad_pcb`"
        ));
    }
    if at != stream.len() {
        return Err("the board has trailing s-expression data after its root".to_string());
    }
    let mut thickness = DEFAULT_THICKNESS;
    let mut layers: Vec<Json> = Vec::new();
    let mut nets: Vec<Json> = Vec::new();
    let mut segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
    let mut footprints: Vec<Json> = Vec::new();
    let mut footprint_count = 0usize;
    let mut pad_count = 0usize;
    let mut tracks: Vec<Json> = Vec::new();
    let mut vias: Vec<Json> = Vec::new();
    let mut zones: Vec<Json> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut budget = 0usize;

    for item in root.children().iter().skip(1) {
        let Some(head) = item.head() else { continue };
        match head {
            "general" => {
                let Some(field) = item.field("thickness") else { continue };
                let values = numbers_of(field, "the thickness of the board")?;
                let Some(value) = values.first().copied() else {
                    return Err("the thickness of the board is a number".to_string());
                };
                if !(value.is_finite() && (MIN_THICKNESS..=MAX_THICKNESS).contains(&value)) {
                    return Err(format!(
                        "the thickness of the board is between {MIN_THICKNESS} and {MAX_THICKNESS} millimetres: it is {value}"
                    ));
                }
                thickness = value;
            }
            "layers" => {
                for entry in item.children().iter().skip(1) {
                    let Some(entry_head) = entry.head() else { continue };
                    let Ok(id) = entry_head.parse::<i64>() else {
                        return Err(format!(
                            "a layer of the board has an id that is not a whole number: `{entry_head}`"
                        ));
                    };
                    let layer_name = entry.children().get(1).and_then(Expr::atom).unwrap_or("");
                    let layer_kind = entry.children().get(2).and_then(Expr::atom).unwrap_or("");
                    if layer_name.is_empty() {
                        return Err(format!("the layer {id} of the board has no name"));
                    }
                    layers.push(json!({ "id": id, "name": layer_name, "kind": layer_kind }));
                }
            }
            "net" => {
                let Some(id_atom) = item.children().get(1).and_then(Expr::atom) else {
                    return Err("a net of the board has no number".to_string());
                };
                let Ok(id) = id_atom.parse::<f64>() else {
                    return Err(format!("a net of the board has a number that is not a number: `{id_atom}`"));
                };
                if !id.is_finite() || id < 0.0 || id.fract() != 0.0 || id > 1_000_000_000.0 {
                    return Err(format!("a net of the board has a number that is not a whole number: {id}"));
                }
                let net_name = item.children().get(2).and_then(Expr::atom).unwrap_or("");
                nets.push(json!({ "id": id as i64, "name": net_name }));
            }
            "footprint" | "module" => {
                footprints.push(parse_footprint(item, &mut footprint_count, &mut pad_count, &mut budget)?);
            }
            "gr_line" | "gr_rect" | "gr_arc" | "gr_circle" | "gr_poly" | "gr_curve" | "bezier" => {
                let Some(layer) = layer_of(item) else { continue };
                if layer != "Edge.Cuts" {
                    continue;
                }
                let what = format!("an `Edge.Cuts` {head} of the board");
                let Some(stroke) = graphic_stroke(head, item, &what, &mut budget)? else {
                    continue;
                };
                let closed = stroke.closed;
                let mut points = stroke.points;
                if closed
                    && let (Some(first), Some(last)) = (points.first().copied(), points.last().copied())
                    && length_between(first, last) <= OUTLINE_JOIN
                {
                    points.pop();
                }
                let count = points.len();
                if closed {
                    for index in 0..count {
                        let start = points[index];
                        let end = points[(index + 1) % count];
                        if start != end {
                            segments.push((start, end));
                        }
                    }
                } else {
                    for pair in points.windows(2) {
                        if let [start, end] = pair
                            && start != end
                        {
                            segments.push((*start, *end));
                        }
                    }
                }
            }
            "segment" => {
                let what = "a track of the board";
                let layer = layer_of(item).ok_or_else(|| format!("{what} has no layer"))?;
                let start = required_point(item, "start", what)?;
                let end = required_point(item, "end", what)?;
                let width = optional_width(item, what)?;
                let net = net_of(item, what)?;
                budget_add(&mut budget, 2, "a track")?;
                if tracks.len() >= MAX_BOARD_TRACKS {
                    return Err(format!("the board has more than {MAX_BOARD_TRACKS} tracks"));
                }
                tracks.push(json!({
                    "layer": layer,
                    "points": [[start[0], start[1]], [end[0], end[1]]],
                    "width": width,
                    "net": net,
                }));
            }
            "arc" => {
                let what = "a track arc of the board";
                let layer = layer_of(item).ok_or_else(|| format!("{what} has no layer"))?;
                let start = required_point(item, "start", what)?;
                let middle = required_point(item, "mid", what)?;
                let end = required_point(item, "end", what)?;
                let width = optional_width(item, what)?;
                let net = net_of(item, what)?;
                let points = arc_points(start, middle, end);
                budget_add(&mut budget, points.len(), "a track arc")?;
                if tracks.len() >= MAX_BOARD_TRACKS {
                    return Err(format!("the board has more than {MAX_BOARD_TRACKS} tracks"));
                }
                tracks.push(json!({
                    "layer": layer,
                    "points": points.iter().map(|point| json!([point[0], point[1]])).collect::<Vec<Json>>(),
                    "width": width,
                    "net": net,
                }));
            }
            "via" => {
                let what = "a via of the board";
                let at = required_point(item, "at", what)?;
                let size = optional_positive(item, "size", 0.6, what)?;
                let drill = optional_positive(item, "drill", 0.3, what)?;
                let layers = strings_of(item, "layers");
                let net = net_of(item, what)?;
                budget_add(&mut budget, 1, "a via")?;
                if vias.len() >= MAX_BOARD_VIAS {
                    return Err(format!("the board has more than {MAX_BOARD_VIAS} vias"));
                }
                vias.push(json!({
                    "at": [at[0], at[1]],
                    "size": size,
                    "drill": drill,
                    "layers": layers,
                    "net": net,
                }));
            }
            "zone" => {
                let zone_net = net_of(item, "a zone of the board")?;
                let zone_layer = layer_of(item);
                for fill in item.children().iter().filter(|child| child.head() == Some("filled_polygon")) {
                    let layer = layer_of(fill).or_else(|| zone_layer.clone()).unwrap_or_default();
                    let points = xy_points(fill, "a filled polygon of the board")?;
                    budget_add(&mut budget, points.len(), "a filled polygon")?;
                    if zones.len() >= MAX_BOARD_ZONES {
                        return Err(format!("the board has more than {MAX_BOARD_ZONES} zones"));
                    }
                    zones.push(json!({
                        "layer": layer,
                        "net": zone_net,
                        "points": points.iter().map(|point| json!([point[0], point[1]])).collect::<Vec<Json>>(),
                    }));
                }
            }
            _ => {}
        }
    }
    let outlines = join_outline(segments, &mut warnings);
    Ok(Board { thickness, layers, nets, outlines, footprints, tracks, vias, zones, warnings })
}

/// The **width** of a track or an arc: a number above zero, or the default
/// 0.25 mm.
fn optional_width(expr: &Expr, what: &str) -> Result<f64, String> {
    optional_positive(expr, "width", 0.25, what)
}

/// A **positive number** field of an item, with its default when it is absent.
fn optional_positive(expr: &Expr, name: &str, default: f64, what: &str) -> Result<f64, String> {
    let Some(field) = expr.field(name) else {
        return Ok(default);
    };
    let numbers = numbers_of(field, &format!("the `{name}` of {what}"))?;
    let Some(value) = numbers.first().copied() else {
        return Err(format!("the `{name}` of {what} is a number"));
    };
    if !(value.is_finite() && value > 0.0 && value <= MAX_BOARD_NUMBER) {
        return Err(format!("the `{name}` of {what} is not a length above zero: {value}"));
    }
    Ok(value)
}

/// The **bounds** of a list of points, or `null` when there are none.
fn bounds_of(points: &[[f64; 2]]) -> Json {
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in points {
        min[0] = min[0].min(point[0]);
        min[1] = min[1].min(point[1]);
        max[0] = max[0].max(point[0]);
        max[1] = max[1].max(point[1]);
    }
    if !min[0].is_finite() || !min[1].is_finite() || !max[0].is_finite() || !max[1].is_finite() {
        return Json::Null;
    }
    json!({ "min": [min[0], min[1]], "max": [max[0], max[1]] })
}

fn push_flat_points(points: &mut Vec<[f64; 2]>, value: &Json) {
    for point in value.as_array().into_iter().flatten() {
        let x = point.get(0).and_then(|x| x.as_f64());
        let y = point.get(1).and_then(|y| y.as_f64());
        if let (Some(x), Some(y)) = (x, y) {
            points.push([x, y]);
        }
    }
}

/// The points the facts measure the board's bounds over: the outline when it
/// has one, and every placed item otherwise.
fn board_points_flat(
    outlines: &[Json],
    footprints: &[Json],
    tracks: &[Json],
    vias: &[Json],
    zones: &[Json],
) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = Vec::new();
    if !outlines.is_empty() {
        for outline in outlines {
            push_flat_points(&mut points, outline);
        }
        return points;
    }
    for footprint in footprints {
        let at = &footprint["at"];
        if let (Some(x), Some(y)) = (at["x"].as_f64(), at["y"].as_f64()) {
            points.push([x, y]);
        }
    }
    for track in tracks {
        push_flat_points(&mut points, &track["points"]);
    }
    for via in vias {
        let at = &via["at"];
        if let (Some(x), Some(y)) = (at.get(0).and_then(|v| v.as_f64()), at.get(1).and_then(|v| v.as_f64())) {
            points.push([x, y]);
        }
    }
    for zone in zones {
        push_flat_points(&mut points, &zone["points"]);
    }
    points
}

/// The **kind** of a board: what a KiCad board is once it is read.
#[derive(NodeKind)]
#[node_kind(kind = "cad.board", label = "Board", layer = "cad", evaluates)]
pub struct BoardKind;

impl BoardKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: Point) -> bool {
        false
    }

    /// What a board **means**: what it holds, and what follows from it — its
    /// counts and its bounds, derived and never stored.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let data = &node.data;
        let outlines = data.get("outlines").and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let footprints =
            data.get("footprints").and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let tracks = data.get("tracks").and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let vias = data.get("vias").and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let zones = data.get("zones").and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let pads: usize = footprints
            .iter()
            .map(|footprint| footprint.get("pads").and_then(|pads| pads.as_array()).map_or(0, Vec::len))
            .sum();
        let points = board_points_flat(&outlines, &footprints, &tracks, &vias, &zones);
        let layers = data.get("layers").cloned().unwrap_or_else(|| json!([]));
        let nets = data.get("nets").cloned().unwrap_or_else(|| json!([]));
        let warnings = data.get("warnings").cloned().unwrap_or_else(|| json!([]));
        Some(json!({
            "name": data.get("name").cloned().unwrap_or(Json::Null),
            "frame": data.get("frame").cloned().unwrap_or_else(|| json!("kicad")),
            "thickness": data.get("thickness").cloned().unwrap_or(Json::Null),
            "layers": layers,
            "nets": nets,
            "outlines": outlines,
            "footprints": footprints,
            "tracks": tracks,
            "vias": vias,
            "zones": zones,
            "counts": {
                "outlines": outlines.len(),
                "footprints": footprints.len(),
                "pads": pads,
                "tracks": tracks.len(),
                "vias": vias.len(),
                "zones": zones.len(),
            },
            "bounds": bounds_of(&points),
            "warnings": warnings,
        }))
    }
}

/// The name of a **board** when none is given: the file's stem.
fn stem_of(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(|stem| stem.trim().to_string())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "board".to_string())
}

commands! {
    /// **Import** a KiCad board: the board the file holds.
    ///
    /// The board is read from KiCad's s-expression format — its thickness,
    /// layers, nets, closed `Edge.Cuts` outline, footprints with their pads,
    /// tracks, vias and zones — and written as a board node at the top level.
    /// A file that is not a board, a number that is out of range, a missing
    /// position or size and a board of the same name already in the document
    /// are refused by name, and nothing is written before every check.
    cad.board.import {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The board file.
            path: Text,
            /// What to call the board; without it, the file's stem.
            name: Option<Text>,
        },
        run: {
            let id = "cad.board.import".to_string();
            let fail = |message: String| EngineError::Failed { id: id.clone(), message };
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(fail("a board needs a file to read".to_string()));
            }
            let bytes = craftkit_sdk::files::read_bounded(
                std::path::Path::new(&path),
                MAX_BOARD_BYTES,
            )
            .map_err(fail)?;
            let source = std::str::from_utf8(&bytes)
                .map_err(|_| fail("the board file is not UTF-8 text".to_string()))?;
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => stem_of(&path),
            };
            if session
                .document()
                .roots()
                .iter()
                .any(|root| root.kind == BOARD_KIND.kind && root.name == name)
            {
                return Err(fail(format!("the document already has a board named `{name}`")));
            }
            let board = parse_board(source).map_err(fail)?;
            let pads = board.pads();
            let outlines = board.outlines.len();
            let footprints = board.footprints.len();
            let tracks = board.tracks.len();
            let vias = board.vias.len();
            let zones = board.zones.len();
            let thickness = board.thickness;
            let warnings = board.warnings.clone();
            let data = board.json(&name);
            let node = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                BOARD_KIND.kind,
                None,
                data,
            );
            Ok(Outcome::changed(format!("imported the board `{name}`")).with_data(json!({
                "id": node,
                "name": name,
                "path": path,
                "thickness": thickness,
                "outlines": outlines,
                "footprints": footprints,
                "pads": pads,
                "tracks": tracks,
                "vias": vias,
                "zones": zones,
                "warnings": warnings,
            })))
        }
    }
}
