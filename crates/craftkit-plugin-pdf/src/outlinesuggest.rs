//! A **suggested outline**: a bookmark tree proposed for review, not written.
//!
//! A document's headings are either **tagged** — the structure tree has
//! `H`, `H1` to `H6` elements — or they are only visible in the
//! **layout**: lines set larger than the body text, or bold where the
//! body is not. This module proposes a bookmark tree from the tagged
//! headings when the document has them, and from the layout when it does
//! not.
//!
//! The rules:
//!
//! - **The answer is a suggestion.** Nothing is written: the outline of
//!   the document is not changed, and the command is not a change.
//! - **Tagged headings come first.** A document whose structure tree
//!   has headings is read from the tree, and the layout is not guessed
//!   at.
//! - **The body style is the size carrying the most characters.** A
//!   line in one style that follows another line in the same style down
//!   the page is one block; a heading that wraps is one bookmark.
//! - **A block is a heading** when it shows at most three lines and two
//!   hundred characters, includes a letter, and is either 15% larger
//!   than the body or bold where the body is not bold at no less than
//!   90% of the body size on at most two lines.
//! - **Caption leads are not headings.** A block beginning with
//!   `Figure`, `Fig.`, `Table`, `Chart`, `Exhibit` or `Plate` and a
//!   number is a caption.
//! - **Levels never skip.** Heading styles are ranked largest first and
//!   capped at six; a heading is at most one level deeper than the one
//!   before it.
//! - **The walk is bounded.** The pages read, the entries kept and the
//!   size of a title are caps, and the answer says when a cap was hit.
//!
//! # What it does not settle
//!
//! - **The structure tree's role map is not read.** A heading whose
//!   structure element is a mapped custom name is not seen as one.
//! - **A bold word alone on a line inside a sentence is not filtered.**
//!   The line's style is the style of the piece carrying the most
//!   characters, so a sentence split over lines can still offer a bold
//!   word as a heading.
//! - **Page rotation is not applied.** The layout is read in the page's
//!   own coordinates.

use std::collections::HashMap;

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, Outcome};

/// The most pages whose text is read for a layout suggestion.
const MAX_SUGGEST_PAGES: usize = 5_000;
/// The most bookmarks a suggestion holds.
const MAX_SUGGESTED: usize = 10_000;
/// The longest title kept, in characters.
const MAX_SUGGEST_TITLE: usize = 300;
/// How far apart two sizes may be and still be one style.
const SUGGEST_SIZE_TOLERANCE: f64 = 0.25;
/// A block this much larger than the body reads as a heading.
const SUGGEST_HEADING_RATIO: f64 = 1.15;
/// Bold text this much of the body size or more can be a heading by weight.
const SUGGEST_WEIGHT_RATIO: f64 = 0.9;
/// The most lines a heading block shows.
const MAX_SUGGEST_LINES: usize = 3;
/// The most lines a heading by weight alone shows.
const MAX_SUGGEST_WEIGHT_LINES: usize = 2;
/// The most characters a heading block shows.
const MAX_SUGGEST_CHARS: usize = 200;
/// Blocks looked back over for one a line continues.
const SUGGEST_LOOKBACK: usize = 8;
/// The deepest level a suggestion names.
const MAX_SUGGEST_LEVEL: usize = 6;

/// One **suggested** bookmark: a heading, its level and where it is.
#[derive(Debug, Clone, PartialEq)]
struct Suggested {
    /// The level, one to six.
    level: u8,
    /// What the bookmark says.
    title: String,
    /// The page node it goes to.
    page: Option<u64>,
    /// The left of the heading as displayed, when the layout was read.
    left: Option<f64>,
    /// The top of the heading as displayed, when the layout was read.
    top: Option<f64>,
}

impl Suggested {
    /// The entry, as the answer gives it.
    fn to_json(&self) -> Json {
        json!({
            "level": self.level,
            "title": self.title.clone(),
            "page": self.page.map(|page| json!(page)).unwrap_or(Json::Null),
            "left": self.left.map(|left| json!(left)).unwrap_or(Json::Null),
            "top": self.top.map(|top| json!(top)).unwrap_or(Json::Null),
        })
    }
}

/// A **suggestion**: where the headings came from, and the headings.
struct Suggestion {
    /// `structure` or `layout`.
    source: &'static str,
    entries: Vec<Suggested>,
    pages: usize,
    pages_read: usize,
    truncated: bool,
    inferred: bool,
}

/// Collapse whitespace and cut to the title limit.
fn title_of(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(MAX_SUGGEST_TITLE).collect()
}

/// The **level** a structure element's kind names, when it is a heading.
fn heading_of(kind: &str) -> Option<u8> {
    match kind {
        "H" => Some(1),
        "H1" => Some(1),
        "H2" => Some(2),
        "H3" => Some(3),
        "H4" => Some(4),
        "H5" => Some(5),
        "H6" => Some(6),
        _ => None,
    }
}

/// The **tagged** headings: the `H` and `H1`–`H6` elements of the
/// structure tree, and whether the tree was cut.
fn from_structure(document: &Document) -> (Vec<Suggested>, bool) {
    let (marked, cut) = crate::marked::marked_of(document);
    let mut entries: Vec<Suggested> = Vec::new();
    let mut truncated = cut;
    for element in marked {
        let Some(level) = heading_of(&element.kind) else { continue };
        let text = element.title.as_deref().unwrap_or(&element.text);
        let title = title_of(text);
        if title.is_empty() {
            continue;
        }
        if entries.len() >= MAX_SUGGESTED {
            truncated = true;
            break;
        }
        entries.push(Suggested { level, title, page: element.page, left: None, top: None });
    }
    (entries, truncated)
}

/// A **line** of text on a page, in reading order: its style, its text
/// and its box in the page's own space.
#[derive(Debug, Clone)]
struct Line {
    page: u64,
    text: String,
    x: f64,
    y: f64,
    right: f64,
    size: f64,
    bold: bool,
}

/// Whether a font's name says it is bold.
fn looks_bold(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("bold") || lower.contains("black") || lower.contains("heavy") || lower.contains("demi")
}

/// The **bold** fonts of a page: the resource names whose font says it.
fn bold_fonts(document: &Document, page: u64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (name, font) in crate::pagefonts::fonts_of(document, page) {
        let Some(node) = document.node(font) else { continue };
        let entries = crate::entries_of(&node.data);
        let base = entries
            .iter()
            .find(|(key, _)| key == "BaseFont")
            .and_then(|(_, value)| value.as_str())
            .unwrap_or("");
        if looks_bold(base) {
            out.push(name);
        }
    }
    out
}

/// The **lines** of a page, read from its text pieces.
///
/// Pieces on the same baseline are one line: the pieces are sorted down
/// the page and then from the left, and a piece joins the line above it
/// when its baseline is within a quarter of its size. The line's style
/// is the style of the piece carrying the most characters.
fn lines_of_page(document: &Document, page: u64) -> Vec<Line> {
    let Ok(text) = crate::pagetext::text_of_page(document, page) else { return Vec::new() };
    let bold = bold_fonts(document, page);
    struct Shown {
        text: String,
        x: f64,
        y: f64,
        right: f64,
        size: f64,
        bold: bool,
        chars: usize,
    }
    let mut pieces: Vec<Shown> = Vec::new();
    for piece in &text.pieces {
        let trimmed = piece.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (Some(x), Some(y)) = (piece.x, piece.y) else { continue };
        let Some(size) = piece.size else { continue };
        if !x.is_finite() || !y.is_finite() || !size.is_finite() || size <= 0.0 || size > 1_000.0 {
            continue;
        }
        let chars = trimmed.chars().filter(|c| !c.is_whitespace()).count();
        let width = piece.width.filter(|width| width.is_finite() && *width >= 0.0);
        let right = x + width.unwrap_or(chars as f64 * size * 0.5);
        let is_bold = piece.font.as_deref().map(|name| bold.iter().any(|held| held == name)).unwrap_or(false);
        pieces.push(Shown { text: trimmed.to_string(), x, y, right, size, bold: is_bold, chars });
    }
    // Down the page, and along each row from the left. Baselines of one
    // row differ by a fraction of a point, so rows are compared at a
    // tenth of a point.
    pieces.sort_by(|a, b| (b.y * 10.0).round().total_cmp(&(a.y * 10.0).round()).then(a.x.total_cmp(&b.x)));
    let mut lines: Vec<Line> = Vec::new();
    let mut current: Option<(Vec<Shown>, f64)> = None;
    let flush = |current: &mut Option<(Vec<Shown>, f64)>, lines: &mut Vec<Line>| {
        let Some((group, _)) = current.take() else { return };
        let Some(first) = group.first() else { return };
        let dominant = group.iter().max_by_key(|shown| shown.chars).unwrap_or(first);
        let text = group.iter().map(|shown| shown.text.as_str()).collect::<Vec<_>>().join(" ");
        let right = group.iter().map(|shown| shown.right).fold(f64::MIN, f64::max);
        let x = group.iter().map(|shown| shown.x).fold(f64::MAX, f64::min);
        lines.push(Line { page, text, x, y: first.y, right, size: dominant.size, bold: dominant.bold });
    };
    for shown in pieces {
        let joins = current
            .as_ref()
            .map(|(group, y)| {
                let size = group.first().map(|first| first.size.max(shown.size)).unwrap_or(shown.size);
                (shown.y - *y).abs() <= size * 0.25
            })
            .unwrap_or(false);
        match &mut current {
            Some((group, _)) if joins => group.push(shown),
            _ => {
                flush(&mut current, &mut lines);
                let y = shown.y;
                current = Some((vec![shown], y));
            }
        }
    }
    flush(&mut current, &mut lines);
    lines
}

/// A **block** of lines in one style, one after another down a page.
struct Block {
    page: u64,
    first: Line,
    last: Line,
    title: String,
    lines: usize,
    chars: usize,
    letters: bool,
    size: f64,
    bold: bool,
}

impl Block {
    /// A block of one line.
    fn new(line: Line) -> Block {
        let mut block = Block {
            page: line.page,
            first: line.clone(),
            last: line,
            title: String::new(),
            lines: 0,
            chars: 0,
            letters: false,
            size: 0.0,
            bold: false,
        };
        block.size = block.first.size;
        block.bold = block.first.bold;
        let text = block.first.text.clone();
        block.add_text(&text, false);
        block
    }

    /// Whether `line` is in this block's style and continues it.
    fn continues(&self, line: &Line) -> bool {
        let size = self.size;
        let under = line.x < self.last.right && self.last.x < line.right;
        line.page == self.page
            && line.bold == self.bold
            && (line.size - size).abs() <= SUGGEST_SIZE_TOLERANCE
            && line.y < self.last.y - size * 0.5
            && self.last.y - line.y <= size * 1.4
            && under
    }

    /// Add a line to the block.
    fn add(&mut self, line: Line) {
        let text = line.text.clone();
        self.last = line;
        self.add_text(&text, true);
    }

    /// Count a line's text and keep what fits of the title.
    fn add_text(&mut self, text: &str, join: bool) {
        self.lines = self.lines.saturating_add(1);
        self.chars = self.chars.saturating_add(text.chars().filter(|c| !c.is_whitespace()).count());
        self.letters |= text.chars().any(char::is_alphabetic);
        if join && self.title.chars().count() < MAX_SUGGEST_TITLE {
            self.title.push(' ');
        }
        let room = MAX_SUGGEST_TITLE.saturating_sub(self.title.chars().count());
        self.title.extend(text.chars().take(room));
    }
}

/// Whether `text` starts with a caption lead and a number.
fn is_caption(text: &str) -> bool {
    let t = text.trim_start();
    ["Figure", "Fig.", "Table", "Chart", "Exhibit", "Plate"].iter().any(|lead| {
        let Some(rest) = t
            .get(..lead.len())
            .filter(|head| head.eq_ignore_ascii_case(lead))
            .and_then(|_| t.get(lead.len()..))
        else {
            return false;
        };
        rest.trim_start().chars().next().is_some_and(|c| c.is_ascii_digit())
    })
}

/// A size to its half point, as the rank key.
fn half_points(size: f64) -> i64 {
    (size * 2.0).round() as i64
}

/// The **layout** suggestion: blocks grouped by style, headings by
/// size and weight, levels ranked over the document.
fn from_layout(document: &Document, pages: usize) -> (Vec<Suggested>, usize, bool) {
    let (page_nodes, cut) = crate::pageorder::pages_in_order(document);
    let mut lines: Vec<Line> = Vec::new();
    let mut pages_read = 0usize;
    let mut truncated = cut || page_nodes.len() > MAX_SUGGEST_PAGES;
    for page in page_nodes.iter().take(MAX_SUGGEST_PAGES) {
        let read = crate::pagetext::text_of_page(document, *page);
        if read.is_err() {
            continue;
        }
        pages_read = pages_read.saturating_add(1);
        lines.extend(lines_of_page(document, *page));
    }
    // The blocks: a line joins the most recent of the last blocks in its
    // style that it continues.
    let mut blocks: Vec<Block> = Vec::new();
    for line in lines {
        let start = blocks.len().saturating_sub(SUGGEST_LOOKBACK);
        let found = blocks
            .get_mut(start..)
            .and_then(|recent| recent.iter_mut().rev().find(|block| block.continues(&line)));
        match found {
            Some(block) => block.add(line),
            None => blocks.push(Block::new(line)),
        }
    }
    let blocks: Vec<Block> = blocks.into_iter().filter(|block| !is_caption(&block.title)).collect();
    // The body style: the size carrying the most characters, and
    // whether most of those characters are bold.
    let mut by_size: HashMap<i64, (usize, usize)> = HashMap::new();
    for block in &blocks {
        if block.chars == 0 {
            continue;
        }
        let entry = by_size.entry(half_points(block.size)).or_default();
        entry.0 = entry.0.saturating_add(block.chars);
        if block.bold {
            entry.1 = entry.1.saturating_add(block.chars);
        }
    }
    let Some((body, (body_chars, bold_chars))) =
        by_size.into_iter().filter(|&(size, _)| size > 0).max_by_key(|&(size, (chars, _))| (chars, size))
    else {
        return (Vec::new(), pages_read, truncated);
    };
    let body = body as f64 / 2.0;
    let body_bold = bold_chars.saturating_mul(2) > body_chars;
    let candidate = |block: &Block| -> bool {
        let fits = block.lines >= 1
            && block.lines <= MAX_SUGGEST_LINES
            && block.chars <= MAX_SUGGEST_CHARS
            && block.letters;
        let by_size = block.size >= body * SUGGEST_HEADING_RATIO;
        let by_weight = block.bold
            && !body_bold
            && block.lines <= MAX_SUGGEST_WEIGHT_LINES
            && block.size >= body * SUGGEST_WEIGHT_RATIO;
        fits && (by_size || by_weight)
    };
    let mut styles: Vec<(i64, bool)> = blocks
        .iter()
        .filter(|block| candidate(block))
        .map(|block| (half_points(block.size), block.bold))
        .collect();
    styles.sort_by(|a, b| b.cmp(a));
    styles.dedup();
    let ranks: HashMap<(i64, bool), usize> =
        styles.into_iter().enumerate().map(|(rank, style)| (style, rank)).collect();
    let mut entries: Vec<Suggested> = Vec::new();
    let mut previous = 0usize;
    for block in &blocks {
        if !candidate(block) {
            continue;
        }
        let rank = ranks.get(&(half_points(block.size), block.bold)).copied().unwrap_or(0);
        let level = rank.saturating_add(1).min(previous.saturating_add(1)).min(MAX_SUGGEST_LEVEL);
        previous = level;
        if entries.len() >= MAX_SUGGESTED {
            truncated = true;
            break;
        }
        let title = title_of(&block.title);
        if title.is_empty() {
            continue;
        }
        entries.push(Suggested {
            level: level as u8,
            title,
            page: Some(block.page),
            left: Some(block.first.x),
            top: Some(block.first.y + block.first.size),
        });
    }
    if pages_read < pages {
        truncated = true;
    }
    (entries, pages_read, truncated)
}

/// The **suggested outline** of a document.
fn suggest(document: &Document) -> Suggestion {
    let (page_nodes, cut) = crate::pageorder::pages_in_order(document);
    let pages = page_nodes.len();
    let (tagged, cut_structure) = from_structure(document);
    if !tagged.is_empty() {
        return Suggestion {
            source: "structure",
            entries: tagged,
            pages,
            pages_read: pages,
            truncated: cut_structure || cut,
            inferred: false,
        };
    }
    let (entries, pages_read, truncated) = from_layout(document, pages);
    Suggestion {
        source: "layout",
        entries,
        pages,
        pages_read,
        truncated: truncated || cut_structure,
        inferred: true,
    }
}

commands! {
    /// **Suggest** an outline for a document.
    ///
    /// The tagged headings of the structure tree are proposed when the
    /// document has them; otherwise headings are inferred from the size
    /// and weight of the text. The answer says which source was used.
    ///
    /// A query: the suggestion changes nothing.
    pdf.outline.suggest {
        area: "pdf",
        layer: "pdf",
        icon: "list",
        params: {
        },
        run: {
            let suggestion = suggest(session.document());
            let count = suggestion.entries.len();
            let entries: Vec<Json> = suggestion.entries.iter().map(Suggested::to_json).collect();
            Ok(Outcome::new(format!("{count} suggested bookmark(s)")).with_data(json!({
                "source": suggestion.source,
                "entries": entries,
                "pages": suggestion.pages,
                "pages_read": suggestion.pages_read,
                "truncated": suggestion.truncated,
                "inferred": suggestion.inferred,
            })))
        }
    }
}
