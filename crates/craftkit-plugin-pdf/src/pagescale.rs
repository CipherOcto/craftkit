//! The **scaling of a page**: its contents, its boxes, its annotations,
//! its destinations and its measure factors move to a new size.
//!
//! # The rules
//!
//! - **The page is scaled by a matrix.** The matrix is written into the
//!   page's content as `cm`, so everything the page draws moves with the
//!   page. The page's media box becomes the new size, and the other boxes
//!   that the page itself names are scaled with it and cut back to the
//!   new paper.
//! - **Fit, fill or stretch.** `fit` keeps the proportions and leaves
//!   the page inside the new size; `fill` keeps the proportions and
//!   covers the new size; `stretch` scales the two axes apart. A mode
//!   that is not one of the three is refused by name.
//! - **The annotation geometry moves with the page.** The rectangle of
//!   an annotation of the page is scaled, and so are its quadrilateral
//!   points.
//! - **The destinations move with the page.** A destination that points
//!   at this page has its coordinates scaled: the `XYZ`, `FitH`, `FitV`
//!   and `FitR` forms.
//! - **The measure factors move with the page.** A measure dictionary's
//!   `/R` is a number of units per user unit; when the user space is
//!   scaled by `s`, the value is divided by `s`.
//! - **A page that cannot be placed is refused.** A size that is not
//!   two finite numbers, a page smaller than a point, a node that is not
//!   a page, and a filtered content stream are each refused.
//!
//! # What it does not do
//!
//! - **The streams a page points at are not scaled**: an image or a form
//!   XObject keeps its own bytes, and only the page's own content is
//!   given the matrix.
//! - **The appearance streams of annotations are not rewritten**: the
//!   annotation's `/Rect` moves and the appearance stream itself is the
//!   file's own.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.page.scale";

/// The **modes** the command knows.
pub const MODES: [&str; 3] = ["fit", "fill", "stretch"];

/// A number written the way a content stream writes one.
fn number(value: f64) -> String {
    let mut text = format!("{value:.6}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".to_string();
    }
    text
}

/// The **matrix** that maps the old page onto the new one.
///
/// The answer is `[a, b, c, d, e, f]`, and a point `(x, y)` of the old
/// page goes to `(a x + c y + e, b x + d y + f)`.
fn matrix_for(mode: &str, old: [f64; 4], width: f64, height: f64) -> Result<[f64; 6], EngineError> {
    let old_width = old[2] - old[0];
    let old_height = old[3] - old[1];
    if old_width < 1.0 || old_height < 1.0 {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the page is smaller than a point, and it cannot be placed".to_string(),
        });
    }
    if !width.is_finite() || !height.is_finite() || width < 1.0 || height < 1.0 {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the new size is not two numbers of at least one point".to_string(),
        });
    }
    let (sx, sy, tx, ty) = match mode {
        "stretch" => {
            let sx = width / old_width;
            let sy = height / old_height;
            (sx, sy, -old[0] * sx, -old[1] * sy)
        }
        "fit" | "fill" => {
            let fit = width / old_width;
            let fill = height / old_height;
            let scale = if mode == "fit" { fit.min(fill) } else { fit.max(fill) };
            let tx = -old[0] * scale + (width - old_width * scale) / 2.0;
            let ty = -old[1] * scale + (height - old_height * scale) / 2.0;
            (scale, scale, tx, ty)
        }
        other => {
            return Err(EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("`{other}` is not a mode of scaling: the modes are {}", MODES.join(", ")),
            });
        }
    };
    if !sx.is_finite() || !sy.is_finite() || !tx.is_finite() || !ty.is_finite() {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the page cannot be placed at that size".to_string(),
        });
    }
    Ok([sx, 0.0, 0.0, sy, tx, ty])
}

/// Where a point goes after a matrix.
fn apply(matrix: [f64; 6], x: f64, y: f64) -> (f64, f64) {
    (matrix[0] * x + matrix[2] * y + matrix[4], matrix[1] * x + matrix[3] * y + matrix[5])
}

/// A rectangle, turned by the matrix and put the right way round.
fn rect_of(matrix: [f64; 6], rect: [f64; 4]) -> [f64; 4] {
    let corners = [
        apply(matrix, rect[0], rect[1]),
        apply(matrix, rect[2], rect[1]),
        apply(matrix, rect[0], rect[3]),
        apply(matrix, rect[2], rect[3]),
    ];
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in corners {
        out[0] = out[0].min(x);
        out[1] = out[1].min(y);
        out[2] = out[2].max(x);
        out[3] = out[3].max(y);
    }
    out
}

/// The **rectangle** a value is, if it is one.
fn as_rect(value: &Json) -> Option<[f64; 4]> {
    let numbers: Vec<f64> = value.as_array()?.iter().filter_map(|number| number.as_f64()).collect();
    if numbers.len() != 4 || numbers.iter().any(|number| !number.is_finite()) {
        return None;
    }
    Some([
        numbers[0].min(numbers[2]),
        numbers[1].min(numbers[3]),
        numbers[0].max(numbers[2]),
        numbers[1].max(numbers[3]),
    ])
}

/// The **intersection** of two rectangles.
fn intersect(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// Whether a value is a **destination** pointing at the page, and the
/// destination with its coordinates scaled.
fn scaled_destination(value: &Json, page_number: u64, matrix: [f64; 6]) -> Option<Json> {
    let list = value.as_array()?;
    let first = list.first()?;
    if crate::number_of(first) != Some(page_number) {
        return None;
    }
    let form = list.get(1)?.as_str()?;
    let mut out = list.clone();
    let coordinate = |index: usize, out: &mut Vec<Json>| {
        let Some(number) = out.get(index).and_then(|value| value.as_f64()) else { return };
        if !number.is_finite() {
            return;
        }
        let moved = match form {
            "XYZ" => apply(matrix, number, 0.0).0,
            "FitH" | "FitBH" => apply(matrix, 0.0, number).1,
            "FitV" | "FitBV" => apply(matrix, number, 0.0).0,
            _ => number,
        };
        if let Some(slot) = out.get_mut(index) {
            *slot = json!(moved);
        }
    };
    match form {
        "XYZ" => {
            coordinate(2, &mut out);
            coordinate(3, &mut out);
        }
        "FitH" | "FitBH" | "FitV" | "FitBV" => coordinate(2, &mut out),
        "FitR" => {
            let rect = as_rect(&Json::Array(out[2..6].to_vec()))?;
            let moved = rect_of(matrix, rect);
            for (index, value) in moved.iter().enumerate() {
                out[2 + index] = json!(value);
            }
        }
        _ => return None,
    }
    Some(Json::Array(out))
}

/// Scale the **destinations** of a value, everywhere they appear.
fn scale_destinations(value: &mut Json, page_number: u64, matrix: [f64; 6]) {
    match value {
        Json::Array(list) => {
            if let Some(scaled) = scaled_destination(&Json::Array(list.clone()), page_number, matrix) {
                *value = scaled;
                return;
            }
            for item in list.iter_mut() {
                scale_destinations(item, page_number, matrix);
            }
        }
        Json::Object(map) => {
            for (_, item) in map.iter_mut() {
                scale_destinations(item, page_number, matrix);
            }
        }
        _ => {}
    }
}

/// Scale the **measure** factors of a dictionary value.
///
/// A measure dictionary names `X` and `Y` dictionaries, each of them
/// with an `/R`. The number of units per user unit is divided by the
/// scale of its axis.
fn scale_measure(value: &mut Json, sx: f64, sy: f64) {
    let Some(entries) = value.get_mut("entries").and_then(|entries| entries.as_array_mut()) else {
        return;
    };
    for entry in entries.iter_mut() {
        let Some(pair) = entry.as_array_mut() else { continue };
        let Some(key) = pair.first().and_then(|key| key.as_str()).map(String::from) else { continue };
        if key != "X" && key != "Y" {
            continue;
        }
        let scale = if key == "X" { sx } else { sy };
        let Some(axis) = pair.get_mut(1) else { continue };
        let Some(axis_entries) = axis.get_mut("entries").and_then(|entries| entries.as_array_mut()) else {
            continue;
        };
        for axis_entry in axis_entries.iter_mut() {
            let Some(axis_pair) = axis_entry.as_array_mut() else { continue };
            if axis_pair.first().and_then(|name| name.as_str()) != Some("R") {
                continue;
            }
            let Some(current) = axis_pair.get(1).and_then(|value| value.as_f64()) else { continue };
            if !current.is_finite() || scale == 0.0 {
                continue;
            }
            if let Some(slot) = axis_pair.get_mut(1) {
                *slot = json!(current / scale);
            }
        }
    }
}

/// The **content streams** of a page: the nodes of them.
fn content_streams(session: &Session, page: u64) -> Vec<u64> {
    let Some(node) = session.document().node(page) else { return Vec::new() };
    crate::headerfooter::content_streams(session.document(), node)
}

/// The **page** a node is, or an error that says why not.
fn a_page(session: &Session, page: u64) -> Result<u64, EngineError> {
    let Some(node) = session.document().node(page) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("there is no node `{page}`"),
        });
    };
    if node.kind != "pdf.object" && node.kind != "pdf.stream" {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the node `{page}` is a `{}` and not a page", node.kind),
        });
    }
    let entries = crate::entries_of(&node.data);
    let is_page = entries.iter().any(|(key, value)| key == "Type" && value.as_str() == Some("Page"));
    if !is_page {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the node `{page}` is not a page"),
        });
    }
    crate::the_number_of(node).ok_or_else(|| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("the node `{page}` has no object number"),
    })
}

commands! {
    /// **Scale** a page's contents to a new size.
    ///
    /// The page's content is given the matrix that maps the old page
    /// onto the new one, the page's boxes are set to the new size, and
    /// the annotations, destinations and measure factors of the page
    /// move with it.
    ///
    /// The modes are `fit`, `fill` and `stretch`; anything else is
    /// refused by name.
    pdf.page.scale {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The page that is scaled.
            page: NodeRef,
            /// The new width of the page, in points.
            width: Number,
            /// The new height of the page, in points.
            height: Number,
            /// `fit`, `fill` or `stretch`; `fit` when it is not named.
            mode: Option<Text>,
        },
        run: {
            let id = COMMAND.to_string();
            let page = self.page.0;
            let page_number = a_page(session, page)?;
            let mode = match &self.mode {
                Some(mode) => mode.0.trim().to_ascii_lowercase(),
                None => "fit".to_string(),
            };
            let boxes = crate::boxes::boxes_of(session, page);
            let old = as_rect(&boxes[0]).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: "the page has no media box to scale".to_string(),
            })?;
            let matrix = matrix_for(&mode, old, self.width.0, self.height.0)?;
            let (sx, sy) = (matrix[0], matrix[3]);
            // The **content**: the matrix goes in front of the page's
            // own content. A filtered stream is refused: its bytes are
            // not the content.
            let streams = content_streams(session, page);
            for stream in &streams {
                let Some(node) = session.document().node(*stream) else { continue };
                let entries = crate::entries_of(&node.data);
                if let Some(names) = crate::filters::filter_of(&entries) {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the content stream is filtered by {names:?}, and its bytes are not the content"
                        ),
                    });
                }
                let Some(path) = node.stream.clone() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the content stream `{stream}` has no file"),
                    });
                };
                let limits = crate::filters::Limits::default();
                let bytes =
                    craftkit_sdk::files::read_bounded(std::path::Path::new(&path), limits.max_input as u64)
                        .map_err(|message| EngineError::Failed {
                            id: id.clone(),
                            message: format!("the page's content cannot be read: {message}"),
                        })?;
                let prefix = format!(
                    "{} {} {} {} {} {} cm\n",
                    number(matrix[0]),
                    number(matrix[1]),
                    number(matrix[2]),
                    number(matrix[3]),
                    number(matrix[4]),
                    number(matrix[5])
                );
                let mut written = prefix.into_bytes();
                written.extend_from_slice(&bytes);
                std::fs::write(&path, &written).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page's content cannot be written: {error}"),
                })?;
            }
            // The **boxes**: the media box is the new size, and every
            // other box the page names itself moves with it.
            let new_media = [0.0, 0.0, self.width.0, self.height.0];
            let media_value = Json::Array(new_media.iter().map(|value| json!(value)).collect());
            if let Some(node) = session.document_mut()?.node_mut(page) {
                let mut entries = crate::entries_of(&node.data);
                for (key, value) in entries.iter_mut() {
                    let is_box = matches!(
                        key.as_str(),
                        "MediaBox" | "CropBox" | "BleedBox" | "TrimBox" | "ArtBox"
                    );
                    if is_box && let Some(rect) = as_rect(value) {
                        let moved = intersect(rect_of(matrix, rect), new_media);
                        *value = Json::Array(moved.iter().map(|number| json!(number)).collect());
                    }
                }
                match entries.iter_mut().find(|(key, _)| key == "MediaBox") {
                    Some(entry) => entry.1 = media_value.clone(),
                    None => entries.push(("MediaBox".to_string(), media_value.clone())),
                }
                node.data = json!({
                    "object": node.data.get("object").cloned().unwrap_or(Json::Null),
                    "entries": entries.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>(),
                });
            }
            // The **annotations**: the rectangle and the quadrilateral
            // points of every annotation of this page move with it.
            let annotation_ids: Vec<u64> = session
                .document()
                .walk()
                .filter(|node| {
                    let entries = crate::entries_of(&node.data);
                    crate::preflight::is_an_annotation(&entries)
                        && entries.iter().any(|(key, value)| {
                            key == "P" && crate::number_of(value) == Some(page_number)
                        })
                })
                .map(|node| node.id)
                .collect();
            for annotation in annotation_ids {
                let Some(node) = session.document().node(annotation) else { continue };
                let mut entries = crate::entries_of(&node.data);
                let mut changed = false;
                for (key, value) in entries.iter_mut() {
                    if key == "Rect"
                        && let Some(rect) = as_rect(value)
                    {
                        let moved = rect_of(matrix, rect);
                        *value = Json::Array(moved.iter().map(|number| json!(number)).collect());
                        changed = true;
                    }
                    if key == "QuadPoints"
                        && let Some(points) = value.as_array()
                    {
                        let mut moved: Vec<Json> = Vec::with_capacity(points.len());
                        let mut numbers: Vec<f64> = points.iter().filter_map(|item| item.as_f64()).collect();
                        if numbers.len() == points.len() {
                            for pair in numbers.chunks_mut(2) {
                                if pair.len() == 2 {
                                    let (x, y) = apply(matrix, pair[0], pair[1]);
                                    moved.push(json!(x));
                                    moved.push(json!(y));
                                }
                            }
                            *value = Json::Array(moved);
                            changed = true;
                        }
                    }
                }
                if changed && let Some(node) = session.document_mut()?.node_mut(annotation) {
                    node.data = json!({
                        "object": node.data.get("object").cloned().unwrap_or(Json::Null),
                        "entries": entries.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>(),
                    });
                }
            }
            // The **destinations**: every destination that points at
            // this page moves with it.
            let nodes: Vec<u64> = session
                .document()
                .walk()
                .filter(|node| node.kind == "pdf.object" || node.kind == "pdf.stream")
                .map(|node| node.id)
                .collect();
            for node_id in nodes {
                let Some(node) = session.document().node(node_id) else { continue };
                let original = node.data.get("entries").cloned().unwrap_or(Json::Null);
                let mut entries = original.clone();
                let before = entries.clone();
                scale_destinations(&mut entries, page_number, matrix);
                if entries != before && let Some(node) = session.document_mut()?.node_mut(node_id) {
                    node.data = json!({
                        "object": node.data.get("object").cloned().unwrap_or(Json::Null),
                        "entries": entries,
                    });
                }
            }
            // The **measure factors**: a measure dictionary of the page
            // has its `/R` divided by the scale of its axis.
            let measure_node: Option<u64> = session.document().node(page).and_then(|node| {
                crate::entries_of(&node.data)
                    .into_iter()
                    .find(|(key, _)| key == "Measure")
                    .and_then(|(_, value)| crate::number_of(&value))
                    .and_then(|number| {
                        session.document().walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
                    })
            });
            for target in measure_node.into_iter().chain(std::iter::once(page)) {
                let Some(node) = session.document().node(target) else { continue };
                let mut data = node.data.clone();
                if target == page {
                    let Some(entries) = data.get_mut("entries").and_then(|entries| entries.as_array_mut())
                    else {
                        continue;
                    };
                    for entry in entries.iter_mut() {
                        let Some(pair) = entry.as_array_mut() else { continue };
                        if pair.first().and_then(|key| key.as_str()) != Some("Measure") {
                            continue;
                        }
                        let Some(measure) = pair.get_mut(1) else { continue };
                        if measure.get("entries").is_some() {
                            scale_measure(measure, sx, sy);
                        }
                    }
                } else {
                    scale_measure(&mut data, sx, sy);
                }
                if let Some(node) = session.document_mut()?.node_mut(target) {
                    node.data = data;
                }
            }
            Ok(Outcome::changed(format!("the page `{page}` is scaled to {} x {}", self.width.0, self.height.0))
                .with_data(json!({
                    "page": page,
                    "mode": mode,
                    "width": self.width.0,
                    "height": self.height.0,
                    "matrix": matrix,
                    "streams": streams.len(),
                })))
        }
    }
}
