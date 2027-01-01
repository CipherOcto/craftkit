//! The **conversion of spot inks to process colour** through their tint
//! transforms.
//!
//! A `Separation` colour space says how its ink looks without a plate of
//! its own: `[/Separation /name /alternate tint]`, where the alternate
//! is a process colour space and the tint is a function of one input.
//! Converting the spot to process replaces the colour space with its
//! alternate and rewrites the painting operators that used it — the
//! `sc`/`scn` and `SC`/`SCN` that gave a tint — to the process operator
//! with the values the tint transform gives at that tint.
//!
//! # The rules
//!
//! - **The transform is evaluated, not guessed.** The tint function is a
//!   type 2 exponential function; the values at the tint are its `C0` to
//!   `C1` blend. A function that is not type 2 is refused by name, and
//!   so is one whose values do not match the alternate's components.
//! - **Only a process alternate is converted.** `DeviceGray`,
//!   `DeviceRGB` and `DeviceCMYK` are the process colour spaces; any
//!   other alternate is left alone, and naming that ink is refused.
//! - **The separation is replaced by the process space.** The resource's
//!   colour space becomes the alternate's name, and every painting
//!   operator that set a tint in it becomes the process operator:
//!   `g`/`G`, `rg`/`RG` or `k`/`K`.
//! - **A named ink that is not there is refused.** With no `name`, every
//!   separation of the document's pages is converted.
//! - **A filtered content stream is refused.** Its bytes are not the
//!   content, and rewriting them would change what the file says.
//!
//! # What it does not do
//!
//! - **A `DeviceN` space is not converted.** Its transform takes more
//!   than one input, and the rule of this arc is the separation's own
//!   tint transform.
//! - **A page's inherited resources are not rewritten.** Only the
//!   resources the page itself holds are converted.
//! - **Pattern colour spaces are not converted**: an operand that is a
//!   pattern name rather than a tint is left as it is.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.ink.spots";

/// The **process colour space** an alternate names, with its operator
/// and its number of components.
fn process_of(name: &str) -> Option<(&'static str, usize)> {
    match name.trim() {
        "DeviceGray" => Some(("g", 1)),
        "DeviceRGB" => Some(("rg", 3)),
        "DeviceCMYK" => Some(("k", 4)),
        _ => None,
    }
}

/// The **entries** of a dictionary, whether it is inline or a reference.
fn entries_of_dict(document: &Document, value: &Json) -> Option<Vec<(String, Json)>> {
    if let Some(node) = crate::preflight::node_of(document, value) {
        return Some(crate::entries_of(&node.data));
    }
    let list = value.get("entries")?.as_array()?;
    Some(
        list.iter()
            .filter_map(|entry| {
                let pair = entry.as_array()?;
                Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.clone()))
            })
            .collect(),
    )
}

/// The **entry** of a dictionary, by its key.
fn entry<'a>(entries: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    entries.iter().find(|(name, _)| name == key).map(|(_, value)| value)
}

/// The **numbers** a value holds.
fn numbers_of(value: Option<&Json>) -> Vec<f64> {
    value
        .and_then(|value| value.as_array())
        .map(|list| list.iter().filter_map(|item| item.as_f64()).collect())
        .unwrap_or_default()
}

/// A **tint transform** at one tint: a type 2 exponential function.
fn evaluate(document: &Document, function: &Json, tint: f64) -> Result<Vec<f64>, String> {
    let entries = entries_of_dict(document, function)
        .ok_or_else(|| "the tint transform is not a dictionary".to_string())?;
    let kind =
        entry(&entries, "FunctionType").and_then(|value| value.as_f64()).map(|value| value.round() as i64);
    if kind != Some(2) {
        return Err(format!(
            "the tint transform is of type {}, and only a type 2 transform is evaluated",
            kind.map(|kind| kind.to_string()).unwrap_or_else(|| "none".to_string())
        ));
    }
    let domain = numbers_of(entry(&entries, "Domain"));
    let (d0, d1) = match domain.as_slice() {
        [] => (0.0, 1.0),
        [one] => (0.0, *one),
        [first, second, ..] => (first.min(*second), first.max(*second)),
    };
    let x = if d0.is_finite() && d1.is_finite() && d1 > d0 { tint.clamp(d0, d1) } else { tint };
    let exponent = entry(&entries, "N").and_then(|value| value.as_f64()).unwrap_or(1.0);
    if !exponent.is_finite() || !x.is_finite() {
        return Err("the tint transform is not finite".to_string());
    }
    let c0 = numbers_of(entry(&entries, "C0"));
    let c1 = numbers_of(entry(&entries, "C1"));
    let c0 = if c0.is_empty() { vec![0.0] } else { c0 };
    let c1 = if c1.is_empty() { vec![1.0] } else { c1 };
    if c0.len() != c1.len() || c0.is_empty() {
        return Err("the tint transform's C0 and C1 do not have the same components".to_string());
    }
    let t = x.powf(exponent);
    if !t.is_finite() {
        return Err("the tint transform is not finite at that tint".to_string());
    }
    Ok(c0.iter().zip(&c1).map(|(from, to)| from + (to - from) * t).collect())
}

/// The spaces found in a page, how many were replaced, and where to
/// write the page's resources back.
type Spaces = (Vec<Spot>, usize, Option<(u64, Json)>);

/// A **spot colour** of a page: the resource name, the process operator
/// and the tint transform.
struct Spot {
    /// The resource name in the page's `<ColorSpace>` dictionary.
    resource: String,
    /// The ink's name.
    name: String,
    /// The process operator and the number of components.
    base: &'static str,
    components: usize,
    /// The tint transform, as the document holds it.
    function: Json,
}

/// The **entries** of a dictionary as a mutable list of pairs.
fn pairs_mut(value: &mut Json) -> Option<&mut Vec<Json>> {
    value.get_mut("entries")?.as_array_mut()
}

/// The **value** of a key in a dictionary's pairs.
fn pair_value<'a>(pairs: &'a mut [Json], key: &str) -> Option<&'a mut Json> {
    pairs.iter_mut().find_map(|pair| {
        let list = pair.as_array_mut()?;
        if list.first()?.as_str()? == key { list.get_mut(1) } else { None }
    })
}

/// Find the spots in a page's **resources** and replace their colour
/// spaces with the process spaces.
///
/// The answer is the spots found, the number of spaces replaced, and the
/// resource write that has to be made: a node's data, or the page's.
fn convert_spaces(document: &Document, page: u64, target: Option<&str>) -> Result<Spaces, EngineError> {
    let id = COMMAND.to_string();
    let Some(page_node) = document.node(page) else {
        return Err(EngineError::Failed { id, message: format!("there is no node `{page}`") });
    };
    let mut page_data = page_node.data.clone();
    // The **resources** the page itself holds.
    let resources_value = {
        let Some(page_pairs) = pairs_mut(&mut page_data) else { return Ok((Vec::new(), 0, None)) };
        match pair_value(page_pairs, "Resources") {
            Some(value) => value.clone(),
            None => return Ok((Vec::new(), 0, None)),
        }
    };
    let resources_node = crate::number_of(&resources_value).and_then(|number| {
        document.walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
    });
    let mut resources_data = match resources_node {
        Some(node) => document.node(node).map(|node| node.data.clone()).unwrap_or(Json::Null),
        None => resources_value.clone(),
    };
    // The **colour spaces** of those resources.
    let Some(color_space) = pairs_mut(&mut resources_data).and_then(|pairs| pair_value(pairs, "ColorSpace"))
    else {
        return Ok((Vec::new(), 0, None));
    };
    let color_node = crate::number_of(color_space).and_then(|number| {
        document.walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
    });
    let mut color_data = match color_node {
        Some(node) => document.node(node).map(|node| node.data.clone()).unwrap_or(Json::Null),
        None => color_space.clone(),
    };
    let Some(pairs) = pairs_mut(&mut color_data) else {
        return Ok((Vec::new(), 0, None));
    };
    let mut spots: Vec<Spot> = Vec::new();
    let mut replaced = 0usize;
    for pair in pairs.iter_mut() {
        let Some(entry) = pair.as_array_mut() else { continue };
        let Some(resource) = entry.first().and_then(|value| value.as_str()).map(String::from) else {
            continue;
        };
        let Some(value) = entry.get_mut(1) else { continue };
        let Some(list) = value.as_array() else { continue };
        if list.first().and_then(|item| item.as_str()) != Some("Separation") {
            continue;
        }
        let Some(ink) = list.get(1).and_then(|item| item.as_str()).map(String::from) else { continue };
        if let Some(target) = target
            && ink != target
        {
            continue;
        }
        let Some(alternate) = list.get(2).and_then(|item| item.as_str()).map(String::from) else {
            return Err(EngineError::Failed {
                id,
                message: format!("the separation `{ink}` names no alternate space"),
            });
        };
        let Some((base, components)) = process_of(&alternate) else {
            if target.is_some() {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the alternate space `{alternate}` of `{ink}` is not a process colour space"
                    ),
                });
            }
            continue;
        };
        let Some(function) = list.get(3).cloned() else {
            return Err(EngineError::Failed {
                id,
                message: format!("the separation `{ink}` has no tint transform"),
            });
        };
        // The transform has to give the alternate's components, at both
        // ends of the tint.
        for tint in [0.0, 1.0] {
            let values = evaluate(document, &function, tint).map_err(|why| EngineError::Failed {
                id: id.clone(),
                message: format!("the tint transform of `{ink}` cannot be used: {why}"),
            })?;
            if values.len() != components {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the tint transform of `{ink}` gives {} value(s), and `{alternate}` has {components}",
                        values.len()
                    ),
                });
            }
        }
        *value = Json::String(alternate);
        spots.push(Spot { resource, name: ink, base, components, function });
        replaced += 1;
    }
    if replaced == 0 {
        return Ok((Vec::new(), 0, None));
    }
    // Write the colour spaces back to where they live.
    let write: (u64, Json) = if let Some(node) = color_node {
        (node, color_data)
    } else if let Some(node) = resources_node {
        let Some(pairs) = pairs_mut(&mut resources_data) else { return Ok((Vec::new(), 0, None)) };
        if let Some(slot) = pair_value(pairs, "ColorSpace") {
            *slot = color_data;
        }
        (node, resources_data)
    } else {
        let Some(pairs) = pairs_mut(&mut resources_data) else { return Ok((Vec::new(), 0, None)) };
        let Some(slot) = pair_value(pairs, "ColorSpace") else { return Ok((Vec::new(), 0, None)) };
        *slot = color_data;
        let Some(page_pairs) = pairs_mut(&mut page_data) else { return Ok((Vec::new(), 0, None)) };
        let Some(slot) = pair_value(page_pairs, "Resources") else { return Ok((Vec::new(), 0, None)) };
        *slot = resources_data;
        (page, page_data)
    };
    Ok((spots, replaced, Some(write)))
}

/// Rewrite the **painting operators** of a content stream that set a
/// tint in one of the converted spots.
///
/// The answer is the bytes of the stream and how many operators changed.
fn convert_content(
    document: &Document,
    bytes: &[u8],
    spots: &[Spot],
) -> Result<(Option<Vec<u8>>, usize), String> {
    let mut operations = crate::content::operations(bytes).map_err(|error| format!("{error:?}"))?;
    let mut fill: Option<String> = None;
    let mut stroke: Option<String> = None;
    let mut changed = 0usize;
    for operation in operations.iter_mut() {
        match operation.operator.as_str() {
            "cs" => {
                fill = operation
                    .operands
                    .first()
                    .and_then(|value| value.as_str())
                    .map(|name| name.trim_start_matches('/').to_string());
            }
            "CS" => {
                stroke = operation
                    .operands
                    .first()
                    .and_then(|value| value.as_str())
                    .map(|name| name.trim_start_matches('/').to_string());
            }
            "sc" | "scn" | "SC" | "SCN" => {
                let is_stroke = operation.operator.starts_with('S');
                let space = if is_stroke { stroke.as_ref() } else { fill.as_ref() };
                let Some(space) = space else { continue };
                let Some(spot) = spots.iter().find(|spot| &spot.resource == space) else { continue };
                if operation.operands.len() != 1 {
                    continue;
                }
                let Some(tint) = operation.operands[0].as_f64() else { continue };
                let values = evaluate(document, &spot.function, tint)?;
                if values.len() != spot.components {
                    return Err(format!(
                        "the tint transform of `{}` gives {} value(s), and `{}` has {}",
                        spot.name,
                        values.len(),
                        spot.base,
                        spot.components
                    ));
                }
                operation.operator = if is_stroke { spot.base.to_uppercase() } else { spot.base.to_string() };
                operation.operands = values.into_iter().map(|value| json!(value)).collect();
                changed += 1;
            }
            _ => {}
        }
    }
    if changed == 0 {
        return Ok((None, 0));
    }
    Ok((Some(crate::content::write_operations(&operations)), changed))
}

commands! {
    /// **Convert spot inks to process colour** through their tint
    /// transforms.
    ///
    /// Every `Separation` of the document's pages whose alternate is a
    /// process colour space is converted — or only the one `name`
    /// names. Its colour space becomes the alternate's name, and every
    /// painting operator that set a tint in it becomes the process
    /// operator with the values the tint transform gives.
    pdf.ink.spots {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The spot ink to convert; every spot of the document when it
            /// is not named.
            name: Option<Text>,
        },
        run: {
            let id = COMMAND.to_string();
            let target = self
                .name
                .as_ref()
                .map(|name| name.0.trim().to_string())
                .filter(|name| !name.is_empty());
            let (pages, truncated) = crate::pageorder::pages_in_order(session.document());
            if truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            let mut stream_writes: Vec<(String, Vec<u8>)> = Vec::new();
            let mut node_writes: Vec<(u64, Json)> = Vec::new();
            let mut names: Vec<String> = Vec::new();
            let mut spaces = 0usize;
            let mut operators = 0usize;
            for page in pages {
                let (spots, replaced, write) = convert_spaces(session.document(), page, target.as_deref())?;
                if write.is_none() {
                    continue;
                }
                if let Some(write) = write {
                    node_writes.push(write);
                }
                spaces += replaced;
                for spot in &spots {
                    if !names.contains(&spot.name) {
                        names.push(spot.name.clone());
                    }
                }
                // The page's **content**: the streams are read and the
                // painting operators converted in memory first.
                let Some(node) = session.document().node(page) else { continue };
                for stream in crate::headerfooter::content_streams(session.document(), node) {
                    let Some(stream_node) = session.document().node(stream) else { continue };
                    let entries = crate::entries_of(&stream_node.data);
                    if let Some(filters) = crate::filters::filter_of(&entries) {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "the content stream is filtered by {filters:?}, and its bytes are not the content"
                            ),
                        });
                    }
                    let Some(path) = stream_node.stream.clone() else { continue };
                    let limits = crate::filters::Limits::default();
                    let bytes = craftkit_sdk::files::read_bounded(
                        std::path::Path::new(&path),
                        limits.max_input as u64,
                    )
                    .map_err(|message| EngineError::Failed {
                        id: id.clone(),
                        message: format!("the page's content cannot be read: {message}"),
                    })?;
                    let (rewritten, changed) = convert_content(session.document(), &bytes, &spots)
                        .map_err(|why| EngineError::Failed { id: id.clone(), message: why })?;
                    if let Some(rewritten) = rewritten {
                        operators += changed;
                        stream_writes.push((path, rewritten));
                    }
                }
            }
            if spaces == 0 {
                if let Some(target) = target {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("the document has no spot ink `{target}` to convert"),
                    });
                }
                return Ok(Outcome::new("the document has no spot ink to convert".to_string()));
            }
            for (node, data) in node_writes {
                if let Some(held) = session.document_mut()?.node_mut(node) {
                    held.data = data;
                }
            }
            for (path, bytes) in &stream_writes {
                std::fs::write(path, bytes).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page's content cannot be written: {error}"),
                })?;
            }
            Ok(Outcome::changed(format!("{} spot ink(s) are converted to process", names.len()))
                .with_data(json!({
                    "inks": names,
                    "spaces": spaces,
                    "operators": operators,
                    "streams": stream_writes.len(),
                })))
        }
    }
}
