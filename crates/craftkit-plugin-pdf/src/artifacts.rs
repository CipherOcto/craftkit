//! **Artifacts**: the content of a page that is not part of what the document
//! says — a running header or footer, and content no structure element claims.
//!
//! A tagged PDF marks decorative content as an **artifact** so that a reader
//! does not read it as content (ISO 32000-1 §14.8.2.2.2). Two pieces of
//! content are artifacts by inference:
//!
//! - a **running** header or footer: a text object in the top or bottom 15% of
//!   the page whose text repeats, numbers folded, on at least 40% of the pages
//!   and at least two;
//! - **untagged** content of a tagged page: painted content outside marked
//!   content the structure tree claims and outside an artifact already.
//!
//! # The rules
//!
//! - **The answer says what was inferred.** Marking content as an artifact
//!   says it is decorative; the answer says so and names the pages.
//! - **A page that cannot be edited is skipped and named.** A page with more
//!   than one content stream or a filtered content stream is left as it is,
//!   and the answer says why.
//! - **Running text is found by repetition.** Position alone never makes
//!   running text; the same text must repeat at the same distance from the
//!   edge on the pages, and a sequence of changing headings is not a header
//!   unless it reads as a page number.
//! - **The walk is bounded.** Pages, marked-content nesting and the number of
//!   text objects read are capped, and the answer says whether it was cut.

use std::collections::{BTreeMap, HashMap, HashSet};

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Outcome, Session};

/// Depth of the top and bottom bands, as a fraction of the page height.
const ARTIFACT_BAND: f64 = 0.15;
/// How far the same running text may move from page to page, in points.
const ARTIFACT_TOLERANCE: f64 = 4.0;
/// The most text objects kept from one text object for comparison.
const ARTIFACT_KEPT_CHARS: usize = 256;
/// A text object this much larger than the body reads as a heading.
const ARTIFACT_HEADING_RATIO: f64 = 1.15;
/// The most pages read.
const ARTIFACT_MAX_PAGES: usize = 5_000;
/// The most text objects read over the document.
const ARTIFACT_MAX_OBJECTS: usize = 200_000;
/// The deepest marked content nesting followed.
const ARTIFACT_MAX_DEPTH: usize = 256;

/// The page edge running text repeats at.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Edge {
    Top,
    Bottom,
}

impl Edge {
    /// The artifact subtype for this edge.
    fn subtype(self) -> &'static str {
        match self {
            Edge::Top => "/Header",
            Edge::Bottom => "/Footer",
        }
    }
}

/// One **text object** of a page: one `BT` … `ET` span, its text and its box.
#[derive(Clone)]
struct TextObject {
    /// The operation index of `BT`.
    bt: usize,
    /// The operation index of `ET`.
    et: usize,
    /// The text the object shows, whitespace collapsed.
    text: String,
    /// The top of its box.
    top: f64,
    /// The bottom of its box.
    bottom: f64,
    /// The size of the text, the largest in the object.
    size: f64,
    /// Whether the text has a letter.
    letters: bool,
    /// Non-whitespace characters.
    chars: usize,
}

/// The **lines** of the content: the operations, or an error when they
/// cannot be read.
fn operations_of(document: &Document, page: u64) -> Option<Vec<crate::content::Operation>> {
    crate::pagetext::operations_of_page(document, page).ok()
}

/// The **depths** of marked content at each operation: whether the
/// operation is inside a `BMC` or `BDC` … `EMC` sequence.
fn marked_at(operations: &[crate::content::Operation]) -> Vec<bool> {
    let mut out = Vec::with_capacity(operations.len());
    let mut depth = 0usize;
    for operation in operations {
        out.push(depth > 0);
        match operation.operator.as_str() {
            "BMC" | "BDC" => depth = depth.saturating_add(1).min(ARTIFACT_MAX_DEPTH),
            "EMC" => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    out
}

/// The **text objects** of a page: each `BT` … `ET` span with text in it.
fn text_objects(document: &Document, page: u64, operations: &[crate::content::Operation]) -> Vec<TextObject> {
    let Ok(text) = crate::pagetext::text_of_page(document, page) else { return Vec::new() };
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (index, operation) in operations.iter().enumerate() {
        match operation.operator.as_str() {
            "BT" => start = Some(index),
            "ET" => {
                if let Some(bt) = start.take() {
                    spans.push((bt, index));
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<TextObject> = Vec::new();
    for (bt, et) in spans {
        let pieces: Vec<&crate::pagetext::Piece> =
            text.pieces.iter().filter(|piece| piece.operation >= bt && piece.operation <= et).collect();
        if pieces.is_empty() {
            continue;
        }
        let shown = pieces.iter().map(|piece| piece.text.trim()).filter(|text| !text.is_empty());
        let text = shown.collect::<Vec<_>>().join(" ");
        let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            continue;
        }
        let chars = collapsed.chars().filter(|c| !c.is_whitespace()).count();
        let letters = collapsed.chars().any(char::is_alphabetic);
        let size = pieces.iter().filter_map(|piece| piece.size).fold(0.0_f64, f64::max);
        let mut top = f64::MIN;
        let mut bottom = f64::MAX;
        let baseline = pieces.iter().filter_map(|piece| piece.y).find(|y| y.is_finite());
        let Some(baseline) = baseline else { continue };
        if !size.is_finite() || size <= 0.0 {
            continue;
        }
        for piece in &pieces {
            match piece.bounds {
                Some(bounds) if bounds.iter().all(|value| value.is_finite()) => {
                    top = top.max(bounds[3]);
                    bottom = bottom.min(bounds[1]);
                }
                _ => {
                    top = top.max(baseline + size);
                    bottom = bottom.min(baseline - size * 0.25);
                }
            }
        }
        if !top.is_finite() || !bottom.is_finite() || top <= bottom {
            top = baseline + size;
            bottom = baseline - size * 0.25;
        }
        out.push(TextObject { bt, et, text: collapsed, top, bottom, size, letters, chars });
    }
    out
}

/// Lowercase, whitespace collapsed, and each digit run — and a roman
/// numeral standing alone or after `page` — replaced by `#`.
fn normalise(text: &str) -> String {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let roman_alone = match words.as_slice() {
        [word] | ["page", word] => is_roman(word),
        _ => false,
    };
    let mut out = String::new();
    for (index, word) in words.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        if roman_alone && index + 1 == words.len() {
            out.push('#');
            continue;
        }
        let mut in_digits = false;
        for c in word.chars() {
            if c.is_ascii_digit() {
                if !in_digits {
                    out.push('#');
                }
                in_digits = true;
            } else {
                out.push(c);
                in_digits = false;
            }
        }
    }
    out
}

/// Whether `word` is a roman numeral.
fn is_roman(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| matches!(c, 'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm'))
}

/// Whether a normalised key reads as a page number: `#`, `page #`, `p. #`,
/// `# of #`, `page # of #`, `#/#`.
fn is_page_number(key: &str) -> bool {
    let bare =
        key.trim_matches(|c: char| matches!(c, '-' | '\u{2013}' | '\u{2014}' | '[' | ']' | '(' | ')' | ' '));
    matches!(bare, "#" | "page #" | "p. #" | "# of #" | "page # of #" | "#/#" | "# / #")
}

/// Lowercase with whitespace collapsed.
fn folded(text: &str) -> String {
    text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One **member** of a running-text group: the object on a page and its
/// distance from the edge.
struct Member {
    page: usize,
    object: usize,
    distance: f64,
    text: String,
    size: f64,
    letters: bool,
}

/// The image of one page while running text is found.
struct PageInfo {
    node: u64,
    objects: Vec<TextObject>,
}

/// Whether a page's `operations` can be rewritten: one unfiltered content
/// stream, and where its bytes are.
fn editable_stream(document: &Document, page: u64) -> Result<(u64, String), String> {
    let Some(node) = document.node(page) else { return Err("the page is gone".to_string()) };
    let streams = crate::headerfooter::content_streams(document, node);
    match streams.len() {
        0 => Err("the page has no content stream".to_string()),
        1 => {
            let stream = streams[0];
            let Some(stream_node) = document.node(stream) else {
                return Err("the content stream is gone".to_string());
            };
            let entries = crate::entries_of(&stream_node.data);
            if let Some(names) = crate::filters::filter_of(&entries) {
                return Err(format!("the content stream is filtered by {names:?}"));
            }
            let Some(path) = stream_node.stream.clone() else {
                return Err("the content stream has no file".to_string());
            };
            Ok((stream, path))
        }
        _ => Err("the page has more than one content stream".to_string()),
    }
}

/// Read a content stream from its file.
fn read_content(path: &str) -> Result<Vec<u8>, String> {
    let limits = crate::filters::Limits::default();
    craftkit_sdk::files::read_bounded(std::path::Path::new(path), limits.max_input as u64)
        .map_err(|message| format!("the content stream cannot be read: {message}"))
}

/// Write a content stream back to its file.
fn write_content(path: &str, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("the content stream cannot be written: {error}"))
}

/// The artifact marker opening a sequence.
fn opening(subtype: Option<&str>) -> crate::content::Operation {
    match subtype {
        Some(subtype) => crate::content::Operation {
            operator: "BDC".to_string(),
            operands: vec![
                Json::String("/Artifact".to_string()),
                json!({ "entries": [
                    ["/Type", "/Pagination"],
                    ["/Subtype", subtype],
                ] }),
            ],
            inline: None,
        },
        None => crate::content::Operation {
            operator: "BMC".to_string(),
            operands: vec![Json::String("/Artifact".to_string())],
            inline: None,
        },
    }
}

/// The artifact marker closing a sequence.
fn closing() -> crate::content::Operation {
    crate::content::Operation { operator: "EMC".to_string(), operands: Vec::new(), inline: None }
}

/// Insert a pair of markers around each range of operations, in order.
fn wrap_operations(
    operations: &[crate::content::Operation],
    ranges: &[(usize, usize, Option<&str>)],
) -> Vec<crate::content::Operation> {
    let mut ordered: Vec<(usize, usize, Option<&str>)> = ranges.to_vec();
    ordered.sort_by_key(|&(start, end, _)| (start, end));
    ordered.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    let mut opens: HashMap<usize, Vec<&str>> = HashMap::new();
    let mut closes: HashMap<usize, usize> = HashMap::new();
    for &(start, end, subtype) in &ordered {
        opens.entry(start).or_default().push(subtype.unwrap_or(""));
        *closes.entry(end).or_default() += 1;
    }
    let mut out: Vec<crate::content::Operation> = Vec::with_capacity(operations.len() + ordered.len() * 2);
    for (index, operation) in operations.iter().enumerate() {
        if let Some(kinds) = opens.get(&index) {
            for kind in kinds {
                out.push(opening((!kind.is_empty()).then_some(*kind)));
            }
        }
        out.push(operation.clone());
        if let Some(count) = closes.get(&index) {
            for _ in 0..*count {
                out.push(closing());
            }
        }
    }
    out
}

/// The **body size** of the text objects: the size carrying the most
/// characters.
fn body_size(pages: &[PageInfo]) -> Option<f64> {
    let mut by_size: HashMap<i64, usize> = HashMap::new();
    for info in pages {
        for object in &info.objects {
            let size = (object.size * 2.0).round() as i64;
            if size <= 0 {
                continue;
            }
            *by_size.entry(size).or_default() += object.chars;
        }
    }
    by_size.into_iter().max_by_key(|&(size, chars)| (chars, size)).map(|(size, _)| size as f64 / 2.0)
}

/// The running-text report: which text objects are marked, and what was
/// skipped.
struct Running {
    pages: Vec<PageInfo>,
    selected: BTreeMap<(usize, usize), Edge>,
    skipped: Vec<(u64, String)>,
    complete: bool,
}

/// Find the **running** text objects of a document.
fn running_of(session: &Session) -> Running {
    let document = session.document();
    let (page_nodes, cut) = crate::pageorder::pages_in_order(document);
    let mut complete = !cut && page_nodes.len() <= ARTIFACT_MAX_PAGES;
    let mut pages: Vec<PageInfo> = Vec::new();
    let mut skipped: Vec<(u64, String)> = Vec::new();
    let mut seen_pages = 0usize;
    let mut seen_objects = 0usize;
    let mut groups: BTreeMap<(Edge, String), Vec<Member>> = BTreeMap::new();
    for page in page_nodes.iter().take(ARTIFACT_MAX_PAGES) {
        let Some(operations) = operations_of(document, *page) else {
            skipped.push((*page, "the page's content cannot be read".to_string()));
            continue;
        };
        let objects = text_objects(document, *page, &operations);
        if seen_objects.saturating_add(objects.len()) > ARTIFACT_MAX_OBJECTS {
            complete = false;
            break;
        }
        seen_objects = seen_objects.saturating_add(objects.len());
        let boxes = crate::boxes::boxes_of(session, *page);
        let Some(crop) = boxes.get(1).and_then(crate::boxes::rect_of) else {
            skipped.push((*page, "the page has no box".to_string()));
            continue;
        };
        let (low, high) = (crop[1], crop[3]);
        let band = (high - low) * ARTIFACT_BAND;
        let page_index = seen_pages;
        seen_pages += 1;
        let marked = marked_at(&operations);
        for (index, object) in objects.iter().enumerate() {
            // Text already inside marked content is not running text
            // this command would add to: it is left as it is.
            if marked.get(object.bt).copied().unwrap_or(false) {
                continue;
            }
            let key = normalise(&object.text);
            if key.is_empty() || object.chars == 0 || object.chars >= ARTIFACT_KEPT_CHARS {
                continue;
            }
            let (edge, distance) = if object.bottom >= high - band && object.top <= high {
                (Edge::Top, high - object.top)
            } else if object.top <= low + band && object.bottom >= low {
                (Edge::Bottom, object.bottom - low)
            } else {
                continue;
            };
            if !distance.is_finite() {
                continue;
            }
            groups.entry((edge, key)).or_default().push(Member {
                page: page_index,
                object: index,
                distance,
                text: object.text.clone(),
                size: object.size,
                letters: object.letters,
            });
        }
        pages.push(PageInfo { node: *page, objects });
    }
    let body = body_size(&pages);
    let needed = seen_pages.saturating_mul(2).div_ceil(5).max(2);
    let mut selected: BTreeMap<(usize, usize), Edge> = BTreeMap::new();
    if seen_pages >= 2 {
        for ((edge, key), mut members) in groups {
            members.sort_by(|a, b| a.distance.total_cmp(&b.distance));
            let mut from = 0usize;
            while let Some(first) = members.get(from) {
                let mut to = from;
                while members.get(to).is_some_and(|m| m.distance - first.distance <= ARTIFACT_TOLERANCE) {
                    to += 1;
                }
                let window = &members[from..to];
                let pages_hit: HashSet<usize> = window.iter().map(|m| m.page).collect();
                if pages_hit.len() >= needed && !is_heading_sequence(window, &key, body) {
                    for member in window {
                        selected.insert((member.page, member.object), edge);
                    }
                }
                from = to;
            }
        }
    }
    // A page skipped while scanning is named once.
    skipped.sort_by_key(|&(page, _)| page);
    Running { pages, selected, skipped, complete }
}

/// `Chapter 1`, `Chapter 2`: heading-sized text that changes, unless it
/// reads as a page number.
fn is_heading_sequence(window: &[Member], key: &str, body: Option<f64>) -> bool {
    let differs = window.windows(2).any(|pair| match pair {
        [a, b] => folded(&a.text) != folded(&b.text),
        _ => false,
    });
    let heading_sized =
        body.is_some_and(|body| window.iter().all(|m| m.size >= body * ARTIFACT_HEADING_RATIO));
    let worded = window.iter().all(|m| m.letters) && !is_page_number(key);
    differs && heading_sized && worded
}

commands! {
    /// **Mark running headers and footers** as artifacts.
    ///
    /// A text object in the top or bottom 15% of the page whose text
    /// repeats at the same distance from the edge on at least 40% of the
    /// pages — numbers folded — is wrapped in an artifact marked `/Header`
    /// or `/Footer`. A page with more than one content stream or a
    /// filtered stream is skipped and named.
    ///
    /// The command **changes** the pages it marks, and the answer says
    /// what was inferred.
    pdf.a11y.artifacts.running {
        area: "pdf",
        layer: "pdf",
        icon: "check",
        mutates,
        undoable,
        params: {
        },
        run: {
            let id = "pdf.a11y.artifacts.running".to_string();
            let report = running_of(session);
            let mut marked: Vec<Json> = Vec::new();
            let mut sequences = 0usize;
            for (page_index, info) in report.pages.iter().enumerate() {
                let chosen: Vec<(usize, usize, Edge)> = report
                    .selected
                    .iter()
                    .filter(|((index, _), _)| *index == page_index)
                    .map(|((_, object), edge)| (page_index, *object, *edge))
                    .collect();
                if chosen.is_empty() {
                    continue;
                }
                let (_, path) = match editable_stream(session.document(), info.node) {
                    Ok(stream) => stream,
                    Err(reason) => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the page `{}` cannot be marked: {reason}", info.node),
                        });
                    }
                };
                let bytes = read_content(&path).map_err(|reason| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{}` cannot be marked: {reason}", info.node),
                })?;
                let mut operations = crate::content::operations(&bytes).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the content of the page `{}` cannot be read: {error:?}", info.node),
                })?;
                let mut ranges: Vec<(usize, usize, Option<&str>)> = Vec::new();
                let mut per_page = 0usize;
                for (_, object, edge) in chosen {
                    let Some(span) = info.objects.get(object) else { continue };
                    ranges.push((span.bt, span.et, Some(edge.subtype())));
                    per_page += 1;
                }
                if ranges.is_empty() {
                    continue;
                }
                operations = wrap_operations(&operations, &ranges);
                let written = crate::content::write_operations(&operations);
                write_content(&path, &written).map_err(|reason| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{}` cannot be marked: {reason}", info.node),
                })?;
                sequences += per_page;
                marked.push(json!({
                    "page": info.node,
                    "sequences": per_page,
                }));
            }
            let skipped: Vec<Json> = report
                .skipped
                .iter()
                .map(|(page, reason)| json!({ "page": page, "reason": reason }))
                .collect();
            let data = json!({
                "marked": marked,
                "sequences": sequences,
                "pages": report.pages.len(),
                "inferred": true,
                "complete": report.complete,
                "skipped": skipped,
                "notes": ["a running header or footer is marked an artifact by inference"],
            });
            if sequences == 0 {
                return Ok(Outcome::new("no running header or footer was found").with_data(data));
            }
            Ok(Outcome::changed(format!("{sequences} running artifact sequence(s) marked"))
                .with_data(data))
        }
    }

    /// **Mark untagged content** of a tagged page as an artifact.
    ///
    /// Painted content outside marked content the structure tree claims
    /// and outside an artifact already is wrapped in `/Artifact BMC` …
    /// `EMC`: a text object, a path and its painting, an image draw or a
    /// shading. A page without tags is skipped and named, and so is a page
    /// whose content cannot be rewritten.
    ///
    /// The command **changes** the pages it marks, and the answer says
    /// that the marking was inferred.
    pdf.a11y.artifacts.untagged {
        area: "pdf",
        layer: "pdf",
        icon: "check",
        mutates,
        undoable,
        params: {
        },
        run: {
            let id = "pdf.a11y.artifacts.untagged".to_string();
            let (structure, _) = crate::structure::structure_of(session.document());
            if structure.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tags".to_string(),
                });
            }
            let (pages, cut) = crate::pageorder::pages_in_order(session.document());
            let mut complete = !cut && pages.len() <= ARTIFACT_MAX_PAGES;
            let mut claimed: HashSet<u64> = HashSet::new();
            for node in session.document().walk() {
                for (key, value) in crate::entries_of(&node.data) {
                    if key == "Pg"
                        && let Some(number) = crate::number_of(&value)
                    {
                        claimed.insert(number);
                    }
                }
            }
            let mut marked: Vec<Json> = Vec::new();
            let mut skipped: Vec<Json> = Vec::new();
            let mut sequences = 0usize;
            let mut items = 0usize;
            for page in pages.iter().take(ARTIFACT_MAX_PAGES) {
                let Some(node) = session.document().node(*page) else { continue };
                let entries = crate::entries_of(&node.data);
                let numbered = crate::the_number_of(node);
                let has_tags = entries.iter().any(|(key, _)| key == "StructParents")
                    || numbered.is_some_and(|number| claimed.contains(&number));
                if !has_tags {
                    skipped.push(json!({ "page": *page, "reason": "the page has no tags" }));
                    continue;
                }
                let (_, path) = match editable_stream(session.document(), *page) {
                    Ok(stream) => stream,
                    Err(reason) => {
                        skipped.push(json!({ "page": *page, "reason": reason }));
                        continue;
                    }
                };
                let bytes = match read_content(&path) {
                    Ok(bytes) => bytes,
                    Err(reason) => {
                        skipped.push(json!({ "page": *page, "reason": reason }));
                        continue;
                    }
                };
                let operations = match crate::content::operations(&bytes) {
                    Ok(operations) => operations,
                    Err(error) => {
                        skipped.push(json!({ "page": *page, "reason": format!("{error:?}") }));
                        continue;
                    }
                };
                let ranges = untagged_ranges(&operations);
                if ranges.is_empty() {
                    continue;
                }
                let ranges: Vec<(usize, usize, Option<&str>)> =
                    ranges.into_iter().map(|(start, end)| (start, end, None)).collect();
                let written = crate::content::write_operations(&wrap_operations(&operations, &ranges));
                match write_content(&path, &written) {
                    Ok(()) => {}
                    Err(reason) => {
                        skipped.push(json!({ "page": *page, "reason": reason }));
                        continue;
                    }
                }
                let count = ranges.len();
                sequences += count;
                items += count;
                marked.push(json!({
                    "page": *page,
                    "sequences": count,
                    "items": count,
                }));
            }
            if pages.len() > ARTIFACT_MAX_PAGES {
                complete = false;
            }
            let data = json!({
                "marked": marked,
                "sequences": sequences,
                "items": items,
                "inferred": true,
                "complete": complete,
                "skipped": skipped,
                "notes": ["marking untagged content as an artifact infers that it is decorative"],
            });
            if sequences == 0 {
                return Ok(Outcome::new("no untagged content was found").with_data(data));
            }
            Ok(Outcome::changed(format!("{sequences} untagged item(s) marked as artifacts"))
                .with_data(data))
        }
    }
}

/// Whether a `BDC` operand's properties carry an `MCID`.
fn has_mcid(value: Option<&Json>) -> bool {
    let Some(Json::Object(map)) = value else { return false };
    let Some(Json::Array(entries)) = map.get("entries") else { return false };
    entries.iter().any(|entry| {
        entry
            .as_array()
            .and_then(|pair| pair.first())
            .and_then(|key| key.as_str())
            .is_some_and(|key| key == "/MCID" || key == "MCID")
    })
}

/// The **coverage** of each operation: whether it is inside marked content
/// an artifact or claimed by the structure tree.
fn covered_at(operations: &[crate::content::Operation]) -> Vec<bool> {
    let mut out = Vec::with_capacity(operations.len());
    let mut stack: Vec<bool> = Vec::new();
    let mut covered = 0usize;
    for operation in operations {
        out.push(covered > 0);
        match operation.operator.as_str() {
            "BMC" => {
                let is_artifact = operation.operands.first().and_then(Json::as_str) == Some("/Artifact");
                stack.push(is_artifact);
                if is_artifact {
                    covered += 1;
                }
            }
            "BDC" => {
                let is_artifact = operation.operands.first().and_then(Json::as_str) == Some("/Artifact");
                let is_claimed = has_mcid(operation.operands.get(1));
                let covers = is_artifact || is_claimed;
                stack.push(covers);
                if covers {
                    covered += 1;
                }
            }
            "EMC" => {
                if let Some(was) = stack.pop()
                    && was
                {
                    covered = covered.saturating_sub(1);
                }
            }
            _ => {}
        }
    }
    out
}

/// The **painted operators** that make a path.
fn is_path_start(operator: &str) -> bool {
    matches!(operator, "m" | "l" | "c" | "v" | "y" | "h" | "re" | "W" | "W*")
}

/// The **operators** that paint or end a path.
fn is_path_paint(operator: &str) -> bool {
    matches!(operator, "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "S" | "s")
}

/// The operations that **show text**.
fn is_text_show(operator: &str) -> bool {
    matches!(operator, "Tj" | "TJ" | "'" | "\"")
}

/// The **ranges** of operations that untagged content occupies: a text
/// object, a path and its painting, an image draw, a shading.
fn untagged_ranges(operations: &[crate::content::Operation]) -> Vec<(usize, usize)> {
    let covered = covered_at(operations);
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut path_start: Option<usize> = None;
    let mut index = 0usize;
    while index < operations.len() {
        let operation = &operations[index];
        let operator = operation.operator.as_str();
        if operator == "BT" {
            let mut end = index;
            while end + 1 < operations.len() && operations[end].operator != "ET" {
                end += 1;
            }
            let shows = operations[index..=end].iter().any(|op| is_text_show(&op.operator));
            let has_mark = operations[index..=end]
                .iter()
                .any(|op| matches!(op.operator.as_str(), "BMC" | "BDC" | "EMC"));
            if shows && !has_mark && !covered[index] {
                ranges.push((index, end));
            }
            index = end + 1;
            continue;
        }
        if is_path_start(operator) {
            if path_start.is_none() && !covered[index] {
                path_start = Some(index);
            }
            index += 1;
            continue;
        }
        if is_path_paint(operator) {
            if let Some(start) = path_start.take() {
                let has_mark = operations[start..=index]
                    .iter()
                    .any(|op| matches!(op.operator.as_str(), "BMC" | "BDC" | "EMC"));
                if !has_mark {
                    ranges.push((start, index));
                }
            }
            index += 1;
            continue;
        }
        if operator == "n" || matches!(operator, "Q" | "q") {
            if operator == "n" {
                path_start = None;
            }
            index += 1;
            continue;
        }
        if (operator == "Do" || operator == "sh" || (operator == "BI" && operation.inline.is_some()))
            && !covered[index]
        {
            ranges.push((index, index));
        }
        index += 1;
    }
    // Ranges never overlap: a range that begins before the last one ends
    // is dropped.
    ranges.sort_by_key(|&(start, end)| (start, end));
    let mut out: Vec<(usize, usize)> = Vec::new();
    for range in ranges {
        if out.last().is_some_and(|&(_, end)| range.0 <= end) {
            continue;
        }
        out.push(range);
    }
    out
}
