//! The **text in a frame**: wrapping it, fitting it to the frame, laying it
//! on a grid and threading it from one frame to the next.
//!
//! A **frame** is a `layout.item.frame` item with a rectangle and a **story**
//! — the text it shows, through the `layout.text` edge. The layout battery
//! owns no font metrics, so it lays text out in its own measure: **a
//! character is one point wide and a line is one point tall**. A frame's
//! width in points is the characters a line of it holds and its height in
//! points is the lines it holds (whole numbers, at least one).
//!
//! The rules:
//!
//! - a **wrapped** frame breaks its text into lines at its own width, on
//!   the spaces where there are any and inside a word that is longer than
//!   the width where there are not; a frame that is not wrapped keeps its
//!   paragraphs as they are written;
//! - **fitting** a frame to its text resizes its height, its width or both
//!   so that the text it lays out fits in it, and `none` takes the fit
//!   fact away without moving the rectangle;
//! - a **grid** is an increment in points above zero, and a gridded frame
//!   lays each of its lines on a baseline that is a multiple of the
//!   increment and at least as low as the line's own place; giving no
//!   increment takes the grid away;
//! - **threading** a frame to the next gives the next frame the same story
//!   and the text that does not fit in the first continues in the next;
//!   a frame with no text to thread, a frame that would follow itself, a
//!   frame that already follows another and a thread that would make a
//!   loop are refused;
//! - every layout loop is bounded, so a huge text or a huge frame cannot
//!   hold the machine.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, Document, EngineError, Node, NodeRef, Number, Outcome, Relation, Session, Text};

use crate::items::may_edit;

/// The **most** lines a frame, or a thread, lays out.
const MAX_LINES: usize = 10_000;

/// The **widest** line, in characters.
const MAX_LINE_CHARS: usize = 10_000;

/// The **largest** grid increment, in points.
const MAX_GRID: f64 = 1000.0;

/// The battery's **measure**: a character is this many points wide.
const CHAR_WIDTH: f64 = 1.0;

/// The battery's **measure**: a line is this many points tall.
const LINE_HEIGHT: f64 = 1.0;

/// The **fits** a frame may take.
pub const FITS: [&str; 4] = ["none", "height", "width", "both"];

/// The **frame** a command is about.
fn frame_of(session: &Session, command: &str, frame: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(frame) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no frame `{frame}`"),
        });
    };
    if node.kind != "layout.item.frame" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{frame}` is a `{}` and not a frame", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **rectangle** of a frame, if it has one.
fn rect_of(node: &Node) -> Option<(f64, f64, f64, f64)> {
    let rect = node.data.get("rect")?.as_object()?;
    let x = rect.get("x")?.as_f64().filter(|value| value.is_finite())?;
    let y = rect.get("y")?.as_f64().filter(|value| value.is_finite())?;
    let width = rect.get("width")?.as_f64().filter(|value| value.is_finite())?;
    let height = rect.get("height")?.as_f64().filter(|value| value.is_finite())?;
    Some((x, y, width, height))
}

/// Whether a frame is **wrapped** at its own width.
pub fn wrap_of(node: &Node) -> bool {
    node.data.get("wrap").and_then(|wrap| wrap.as_bool()).unwrap_or(false)
}

/// The **fit** of a frame, as it is reported: its mode, or none.
pub fn fit_of(node: &Node) -> Json {
    match node.data.get("fit").and_then(|fit| fit.as_str()) {
        Some(fit) if fit != "none" => json!(fit),
        _ => Json::Null,
    }
}

/// The **grid increment** of a frame, if it has a grid.
fn grid_increment_of(node: &Node) -> Option<f64> {
    node.data.get("grid").and_then(|grid| grid.as_f64()).filter(|grid| grid.is_finite() && *grid > 0.0)
}

/// The **grid** of a frame, as it is reported: its increment, or none.
pub fn grid_of(node: &Node) -> Json {
    match grid_increment_of(node) {
        Some(increment) => json!(increment),
        None => Json::Null,
    }
}

/// The **next** frame of a frame's thread, as it is reported: its id, or
/// none.
pub fn next_of(node: &Node) -> Json {
    match node.data.get("thread").and_then(|next| next.as_u64()) {
        Some(next) => json!(next),
        None => Json::Null,
    }
}

/// The characters a line of a frame holds.
fn width_chars_of(node: &Node) -> usize {
    let Some((_, _, width, _)) = rect_of(node) else { return 0 };
    let chars = (width / CHAR_WIDTH).floor();
    if !chars.is_finite() || chars <= 0.0 {
        return 0;
    }
    if chars >= MAX_LINE_CHARS as f64 { MAX_LINE_CHARS } else { chars as usize }
}

/// The lines a frame holds.
pub fn capacity_of(node: &Node) -> usize {
    let Some((_, _, _, height)) = rect_of(node) else { return 0 };
    let lines = (height / LINE_HEIGHT).floor();
    if !lines.is_finite() || lines <= 0.0 {
        return 0;
    }
    if lines >= MAX_LINES as f64 { MAX_LINES } else { lines as usize }
}

/// The **story** a frame shows, as an id.
fn story_of(document: &Document, frame: &Node) -> Option<u64> {
    document
        .relations
        .iter()
        .find(|relation| relation.kind == "layout.text" && relation.from == frame.id)
        .map(|relation| relation.to)
}

/// The **text** a frame shows.
fn story_text_of(document: &Document, frame: &Node) -> Option<String> {
    let story = story_of(document, frame)?;
    let node = document.node(story)?;
    node.data.get("text").and_then(|text| text.as_str()).map(|text| text.to_string())
}

/// One line of a paragraph, at most `width` characters wide, and what is
/// left of the paragraph after it.
fn take_line(paragraph: &str, width: usize) -> (String, &str) {
    let width = width.max(1);
    let mut space: Option<usize> = None;
    let mut cut: Option<usize> = None;
    for (count, (index, ch)) in paragraph.char_indices().enumerate() {
        if count == width {
            cut = Some(index);
            break;
        }
        if ch == ' ' || ch == '\t' {
            space = Some(index);
        }
    }
    let Some(cut) = cut else {
        return (paragraph.trim().to_string(), "");
    };
    match space {
        Some(at) if at > 0 => {
            let line = paragraph[..at].trim().to_string();
            let rest = paragraph[at..].trim_start();
            (line, rest)
        }
        Some(_) => take_line(paragraph.trim_start(), width),
        None => (paragraph[..cut].to_string(), &paragraph[cut..]),
    }
}

/// Lay a text out at a width: the lines that are held and the text that
/// is left over.
///
/// A wrapped text is broken into lines at the width; an unwrapped text
/// keeps one paragraph per line. At most `capacity` lines are held and
/// the rest of the text is returned.
fn laid_out(text: &str, width: usize, capacity: usize, wrap: bool) -> (Vec<String>, String) {
    if capacity == 0 || text.is_empty() {
        return (Vec::new(), text.to_string());
    }
    let width = width.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut rest = text;
    while lines.len() < capacity && !rest.is_empty() {
        if !wrap {
            match rest.find('\n') {
                Some(at) => {
                    lines.push(rest[..at].to_string());
                    rest = &rest[at + 1..];
                }
                None => {
                    lines.push(rest.to_string());
                    rest = "";
                }
            }
            continue;
        }
        let (paragraph, after) = match rest.find('\n') {
            Some(at) => (&rest[..at], &rest[at + 1..]),
            None => (rest, ""),
        };
        if paragraph.is_empty() {
            lines.push(String::new());
            rest = after;
            continue;
        }
        let (line, within) = take_line(paragraph, width);
        lines.push(line);
        if within.is_empty() {
            rest = after;
        } else {
            let offset = within.as_ptr() as usize - text.as_ptr() as usize;
            rest = &text[offset..];
        }
    }
    (lines, rest.to_string())
}

/// Every line a text lays out into at a width, bounded.
fn full_lines(text: &str, width: usize, wrap: bool) -> Vec<String> {
    laid_out(text, width, MAX_LINES, wrap).0
}

/// The **predecessor** of a frame in its thread, if another frame threads
/// into it.
fn predecessor_of(document: &Document, frame: u64) -> Option<u64> {
    document
        .walk()
        .find(|node| {
            node.kind == "layout.item.frame"
                && node.data.get("thread").and_then(|next| next.as_u64()) == Some(frame)
        })
        .map(|node| node.id)
}

/// The **thread** a frame is in: its frames, from the head of the thread in
/// order.
fn thread_of(document: &Document, frame: &Node) -> Vec<u64> {
    let mut head = frame.id;
    let mut walked = vec![frame.id];
    while let Some(previous) = predecessor_of(document, head) {
        if walked.contains(&previous) || walked.len() >= MAX_LINES {
            break;
        }
        walked.push(previous);
        head = previous;
    }
    let mut chain: Vec<u64> = Vec::new();
    let mut current = Some(head);
    while let Some(id) = current {
        if chain.len() >= MAX_LINES || chain.contains(&id) {
            break;
        }
        match document.node(id) {
            Some(node) if node.kind == "layout.item.frame" => {
                chain.push(id);
                current = node.data.get("thread").and_then(|next| next.as_u64());
            }
            _ => break,
        }
    }
    if !chain.contains(&frame.id) {
        return vec![frame.id];
    }
    chain
}

/// The lines a frame holds, and whether text is left over after it.
fn layout_of(document: &Document, frame: &Node) -> (Vec<String>, bool) {
    let chain = thread_of(document, frame);
    let Some(head) = chain.first().and_then(|id| document.node(*id)) else {
        return (Vec::new(), false);
    };
    let text = story_text_of(document, head).unwrap_or_default();
    if text.is_empty() {
        return (Vec::new(), false);
    }
    let mut rest = text;
    for id in &chain {
        let Some(node) = document.node(*id) else { continue };
        let (held, left) = laid_out(&rest, width_chars_of(node), capacity_of(node), wrap_of(node));
        if *id == frame.id {
            return (held, !left.trim().is_empty());
        }
        rest = left;
    }
    (Vec::new(), false)
}

/// The **lines** a frame holds, as they are reported.
pub fn lines_json(document: &Document, frame: &Node) -> Json {
    json!(layout_of(document, frame).0)
}

/// Whether text is **left over** after a frame, as it is reported.
pub fn overflow_of(document: &Document, frame: &Node) -> bool {
    layout_of(document, frame).1
}

/// The **baselines** of a gridded frame's lines, or none.
pub fn baselines_json(document: &Document, frame: &Node) -> Json {
    let Some(increment) = grid_increment_of(frame) else { return Json::Null };
    let (lines, _) = layout_of(document, frame);
    let mut baselines: Vec<Json> = Vec::with_capacity(lines.len());
    let mut previous: f64 = 0.0;
    for index in 0..lines.len() {
        let baseline = if index == 0 {
            0.0
        } else {
            let place = previous + LINE_HEIGHT;
            (place / increment).ceil() * increment
        };
        baselines.push(json!(baseline));
        previous = baseline;
    }
    json!(baselines)
}

commands! {
    /// **Wrap** a frame's text at the frame's own width.
    ///
    /// A wrapped frame breaks its text into lines at its width; a frame
    /// that is not wrapped keeps its paragraphs as they are written.
    layout.frame.wrap.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The frame.
            frame: NodeRef,
            /// Whether the frame's text is wrapped at its width.
            wrap: Bool,
        },
        run: {
            let id = "layout.frame.wrap.set".to_string();
            let frame = self.frame.0;
            let node = frame_of(session, &id, frame)?;
            may_edit(session, &node, &id)?;
            let wrap = self.wrap.0;
            if let Some(node) = session.document_mut()?.node_mut(frame) {
                if wrap {
                    node.data["wrap"] = json!(true);
                } else if let Some(map) = node.data.as_object_mut() {
                    map.remove("wrap");
                }
            }
            let said = if wrap {
                format!("the frame `{frame}` is wrapped")
            } else {
                format!("the frame `{frame}` is not wrapped")
            };
            Ok(Outcome::changed(said).with_data(json!({ "frame": frame, "wrap": wrap })))

        }
    }

    /// **Fit** a frame to its text.
    ///
    /// The height, the width or both are grown to hold the lines the text
    /// lays out into; `none` takes the fit away and leaves the rectangle
    /// where it is.
    layout.frame.fit.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The frame.
            frame: NodeRef,
            /// What to fit: `none`, `height`, `width` or `both`.
            fit: Text,
        },
        run: {
            let id = "layout.frame.fit.set".to_string();
            let frame = self.frame.0;
            let node = frame_of(session, &id, frame)?;
            may_edit(session, &node, &id)?;
            let mode = self.fit.0.trim().to_ascii_lowercase();
            if !FITS.contains(&mode.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{}` is not a fit: it is `none`, `height`, `width` or `both`",
                        self.fit.0
                    ),
                });
            }
            let Some((x, y, width, height)) = rect_of(&node) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{frame}` has no rectangle"),
                });
            };
            let text = story_text_of(session.document(), &node).unwrap_or_default();
            let lines = full_lines(&text, width_chars_of(&node), wrap_of(&node));
            let (mut new_width, mut new_height) = (width, height);
            if mode == "height" || mode == "both" {
                new_height = lines.len().max(1) as f64 * LINE_HEIGHT;
            }
            if mode == "width" || mode == "both" {
                let longest = lines.iter().map(|line| line.chars().count()).max().unwrap_or(1).max(1);
                new_width = longest as f64 * CHAR_WIDTH;
            }
            if let Some(node) = session.document_mut()?.node_mut(frame) {
                if mode == "none" {
                    if let Some(map) = node.data.as_object_mut() {
                        map.remove("fit");
                    }
                } else {
                    node.data["fit"] = json!(mode);
                    node.data["rect"] = json!({
                        "x": x,
                        "y": y,
                        "width": new_width,
                        "height": new_height,
                    });
                }
            }
            let rect = rect_of(session.document().node(frame).unwrap_or(&node))
                .map(|(x, y, width, height)| json!({ "x": x, "y": y, "width": width, "height": height }))
                .unwrap_or(Json::Null);
            Ok(Outcome::changed(format!("the frame `{frame}` is fitted `{mode}`"))
                .with_data(json!({ "frame": frame, "fit": fit_of(&node), "rect": rect })))

        }
    }

    /// **Lay** a frame's text on a baseline grid, or take the grid away.
    ///
    /// The increment is in points and must be above zero; giving no
    /// increment takes the grid away.
    layout.frame.grid.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The frame.
            frame: NodeRef,
            /// The grid's increment, in points; no increment is no grid.
            increment: Option<Number>,
        },
        run: {
            let id = "layout.frame.grid.set".to_string();
            let frame = self.frame.0;
            let node = frame_of(session, &id, frame)?;
            may_edit(session, &node, &id)?;
            let increment = match &self.increment {
                Some(value) => {
                    let increment = value.0;
                    if !increment.is_finite() || increment <= 0.0 || increment > MAX_GRID {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "{increment} is not a grid increment: an increment is a number of points above zero and at most {MAX_GRID}"
                            ),
                        });
                    }
                    Some(increment)
                }
                None => None,
            };
            if let Some(node) = session.document_mut()?.node_mut(frame) {
                match increment {
                    Some(increment) => node.data["grid"] = json!(increment),
                    None => {
                        if let Some(map) = node.data.as_object_mut() {
                            map.remove("grid");
                        }
                    }
                }
            }
            let said = match increment {
                Some(increment) => format!("the frame `{frame}` is laid on a grid of {increment} points"),
                None => format!("the frame `{frame}` is laid on no grid"),
            };
            Ok(Outcome::changed(said).with_data(json!({
                "frame": frame,
                "grid": match increment {
                    Some(increment) => json!(increment),
                    None => Json::Null,
                },
            })))

        }
    }

    /// **Thread** a frame's text to the next frame, or break the thread.
    ///
    /// The next frame is given the same story, and the text that does not
    /// fit in this frame continues in the next. Giving no next frame takes
    /// the thread away.
    layout.frame.thread.set {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The frame.
            frame: NodeRef,
            /// The frame the text continues in; no frame breaks the thread.
            next: Option<NodeRef>,
        },
        run: {
            let id = "layout.frame.thread.set".to_string();
            let frame = self.frame.0;
            let node = frame_of(session, &id, frame)?;
            may_edit(session, &node, &id)?;
            let Some(next) = &self.next else {
                if node.data.get("thread").and_then(|next| next.as_u64()).is_none() {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the frame `{frame}` is not threaded to another frame"),
                    });
                }
                let story = story_of(session.document(), &node);
                let old_next = node.data.get("thread").and_then(|next| next.as_u64());
                if let Some(node) = session.document_mut()?.node_mut(frame)
                    && let Some(map) = node.data.as_object_mut()
                {
                    map.remove("thread");
                }
                if let (Some(old_next), Some(story)) = (old_next, story) {
                    session.document_mut()?.remove_relations(|relation| {
                        relation.kind == "layout.text" && relation.from == old_next && relation.to == story
                    });
                }
                return Ok(Outcome::changed(format!("the frame `{frame}` is no longer threaded"))
                    .with_data(json!({ "frame": frame, "next": Json::Null })));
            };
            let next = next.0;
            if next == frame {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{frame}` cannot follow itself"),
                });
            }
            let next_node = frame_of(session, &id, next)?;
            may_edit(session, &next_node, &id)?;
            let has_text =
                story_text_of(session.document(), &node).map(|text| !text.trim().is_empty()).unwrap_or(false);
            if !has_text {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{frame}` has no text to thread"),
                });
            }
            if let Some(previous) = predecessor_of(session.document(), next)
                && previous != frame
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{next}` already follows `{previous}`"),
                });
            }
            let mut current = Some(next);
            let mut walked: Vec<u64> = Vec::new();
            while let Some(at) = current {
                if at == frame {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("threading `{next}` after `{frame}` would make a loop"),
                    });
                }
                if walked.contains(&at) || walked.len() >= MAX_LINES {
                    break;
                }
                walked.push(at);
                current = session
                    .document()
                    .node(at)
                    .and_then(|node| node.data.get("thread"))
                    .and_then(|value| value.as_u64());
            }
            let story = story_of(session.document(), &node);
            let story_name = story.and_then(|story| session.document().node(story)).map(|node| node.name.clone());
            if let Some(node) = session.document_mut()?.node_mut(frame) {
                node.data["thread"] = json!(next);
            }
            if let (Some(story), Some(story_name)) = (story, story_name) {
                session.document_mut()?.add_relation(Relation::with_payload(
                    next,
                    story,
                    "layout.text",
                    json!({ "story": story_name }),
                ));
            }
            Ok(Outcome::changed(format!("the frame `{next}` follows `{frame}`"))
                .with_data(json!({ "frame": frame, "next": next })))

        }
    }
}
