//! The **opacity of an image or placed artwork**: an `ExtGState` with `CA`
//! and `ca` set, drawn around the image's `Do` in a `q` … `Q` of its own.
//!
//! # The rules
//!
//! - **The opacity is a number from 0 to 1.** `0` is transparent and `1`
//!   is opaque; a number that is not finite or outside that range is
//!   refused.
//! - **The value is written as an ExtGState.** The page's
//!   `<ExtGState>` resources gain a state named `PCAlpha` (or the next
//!   name when that one is taken by a different value) whose `/CA` and
//!   `/ca` are the opacity, and the drawing of the image is wrapped in
//!   `q` / `gs` / `Do` / `Q`.
//! - **A second call replaces the first.** When the drawing is already
//!   wrapped in a `PCAlpha` scope, the state the wrapper names is changed
//!   rather than a second scope added.
//! - **The image has to be one the page draws.** The name is a key of
//!   the page's `<XObject>` resources whose subtype is `Image` or `Form`,
//!   and the page's content must have a `Do` for it; anything else is
//!   refused by name.
//! - **A filtered content stream is refused.** Its bytes are not the
//!   content.
//!
//! # What it does not do
//!
//! - **A soft mask or a transparency group is not counted.** The opacity
//!   is the graphics state's `CA` and `ca` and nothing else.
//! - **A page's inherited resources are not rewritten.** Only the
//!   resources the page itself holds are changed.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Number, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.image.opacity";

/// The **prefix** of the graphics states this module writes.
const PREFIX: &str = "PCAlpha";

/// How many names past the first are tried.
const NAME_TRIES: usize = 64;

/// Opacities closer than this are the same.
const SAME: f64 = 1e-6;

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

/// The **entries** of a dictionary, whether it is inline or a reference.
fn entries_of_dict(document: &Document, value: &Json) -> Vec<(String, Json)> {
    if let Some(node) = crate::preflight::node_of(document, value) {
        return crate::entries_of(&node.data);
    }
    let Some(list) = value.get("entries").and_then(|entries| entries.as_array()) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let pair = entry.as_array()?;
            Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.clone()))
        })
        .collect()
}

/// A dictionary, as the document writes an inline one.
fn a_dict(entries: &[(String, Json)]) -> Json {
    json!({ "entries": entries.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>() })
}

/// A node's **data** with its entries replaced, keeping its object number.
fn with_entries(original: &Json, entries: &[(String, Json)]) -> Json {
    json!({
        "object": original.get("object").cloned().unwrap_or(Json::Null),
        "entries": entries.iter().map(|(key, value)| json!([key, value])).collect::<Vec<Json>>(),
    })
}

/// The **node** a reference names.
fn node_of_number(document: &Document, value: &Json) -> Option<u64> {
    let number = crate::number_of(value)?;
    document.walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
}

/// The **state** a page's ExtGState dictionary names with this opacity,
/// or a new name.
///
/// The answer is the name, and whether the state has to be added.
fn state_for(entries: &[(String, Json)], opacity: f64) -> Result<(String, bool), EngineError> {
    let same = |value: &Json| -> bool {
        let entries = entries_of_dict_without_document(value);
        let ka = entries.iter().find(|(key, _)| key == "CA").and_then(|(_, value)| value.as_f64());
        let ca = entries.iter().find(|(key, _)| key == "ca").and_then(|(_, value)| value.as_f64());
        match (ka, ca) {
            (Some(ka), Some(ca)) => (ka - opacity).abs() < SAME && (ca - opacity).abs() < SAME,
            _ => false,
        }
    };
    for (name, value) in entries {
        if name.starts_with(PREFIX) && same(value) {
            return Ok((name.clone(), false));
        }
    }
    for index in 0..NAME_TRIES {
        let name = if index == 0 { PREFIX.to_string() } else { format!("{PREFIX}{index}") };
        if !entries.iter().any(|(held, _)| held == &name) {
            return Ok((name, true));
        }
    }
    Err(EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!(
            "the page has no room for another graphics state: `{PREFIX}` and {NAME_TRIES} more are taken"
        ),
    })
}

/// The **entries** of an inline dictionary, without a document.
fn entries_of_dict_without_document(value: &Json) -> Vec<(String, Json)> {
    let Some(list) = value.get("entries").and_then(|entries| entries.as_array()) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let pair = entry.as_array()?;
            Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.clone()))
        })
        .collect()
}

/// The **page** a node is.
fn a_page(document: &Document, page: u64) -> Result<(), EngineError> {
    let Some(node) = document.node(page) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("there is no node `{page}`"),
        });
    };
    let entries = crate::entries_of(&node.data);
    if !entries.iter().any(|(key, value)| key == "Type" && value.as_str() == Some("Page")) {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the node `{page}` is not a page"),
        });
    }
    Ok(())
}

/// The **page's** own resources, changed with the new state; the answer is
/// the state name and the write to make.
fn with_state(
    document: &Document,
    page: u64,
    xobject: &str,
    opacity: f64,
) -> Result<(String, (u64, Json)), EngineError> {
    let id = COMMAND.to_string();
    let Some(page_node) = document.node(page) else {
        return Err(EngineError::Failed { id, message: format!("there is no node `{page}`") });
    };
    let mut page_data = page_node.data.clone();
    let resources_value = {
        let Some(pairs) = pairs_mut(&mut page_data) else {
            return Err(EngineError::Failed { id, message: format!("the page `{page}` has no resources") });
        };
        match pair_value(pairs, "Resources") {
            Some(value) => value.clone(),
            None => {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the page `{page}` has no resources of its own"),
                });
            }
        }
    };
    let resources_node = node_of_number(document, &resources_value);
    let mut resources_data = match resources_node {
        Some(node) => document.node(node).map(|node| node.data.clone()).unwrap_or(Json::Null),
        None => resources_value.clone(),
    };
    // The **XObject** has to be one the page's resources hold, and an
    // image or a form.
    let drawn = {
        let Some(pairs) = pairs_mut(&mut resources_data) else {
            return Err(EngineError::Failed { id, message: format!("the page `{page}` has no resources") });
        };
        let Some(xobjects) = pair_value(pairs, "XObject") else {
            return Err(EngineError::Failed {
                id,
                message: format!("the page names no XObject `{xobject}`"),
            });
        };
        let entries = entries_of_dict(document, xobjects);
        entries.into_iter().find(|(name, _)| name == xobject).map(|(_, value)| value)
    };
    let Some(drawn) = drawn else {
        return Err(EngineError::Failed { id, message: format!("the page names no XObject `{xobject}`") });
    };
    let drawn_node = node_of_number(document, &drawn);
    let drawn_entries = match drawn_node {
        Some(node) => document.node(node).map(|node| crate::entries_of(&node.data)).unwrap_or_default(),
        None => entries_of_dict(document, &drawn),
    };
    let subtype = drawn_entries
        .iter()
        .find(|(key, _)| key == "Subtype")
        .and_then(|(_, value)| value.as_str())
        .unwrap_or_default()
        .to_string();
    if subtype != "Image" && subtype != "Form" {
        return Err(EngineError::Failed {
            id,
            message: format!("`{xobject}` is a `{subtype}` and not an image or placed artwork"),
        });
    }
    // The **ExtGState** resources: the state is added or its value found.
    let ext_value = {
        let Some(pairs) = pairs_mut(&mut resources_data) else {
            return Err(EngineError::Failed { id, message: format!("the page `{page}` has no resources") });
        };
        pair_value(pairs, "ExtGState").map(|value| value.clone())
    };
    let ext_node = ext_value.as_ref().and_then(|value| node_of_number(document, value));
    let mut ext_entries =
        ext_value.as_ref().map(|value| entries_of_dict(document, value)).unwrap_or_default();
    let (state_name, new_state) = state_for(&ext_entries, opacity)?;
    if new_state {
        let definition = a_dict(&[
            ("Type".to_string(), json!("ExtGState")),
            ("CA".to_string(), json!(opacity)),
            ("ca".to_string(), json!(opacity)),
        ]);
        ext_entries.retain(|(name, _)| name != &state_name);
        ext_entries.push((state_name.clone(), definition));
    }
    let ext_json = a_dict(&ext_entries);
    if let Some(node) = ext_node {
        let original = document.node(node).map(|node| node.data.clone()).unwrap_or(Json::Null);
        let write = (node, with_entries(&original, &ext_entries));
        return Ok((state_name, write));
    }
    let Some(pairs) = pairs_mut(&mut resources_data) else {
        return Err(EngineError::Failed { id, message: format!("the page `{page}` has no resources") });
    };
    match pair_value(pairs, "ExtGState") {
        Some(slot) => *slot = ext_json,
        None => pairs.push(json!(["ExtGState", ext_json])),
    }
    let resources_json = resources_data;
    if let Some(node) = resources_node {
        let original = document.node(node).map(|node| node.data.clone()).unwrap_or(Json::Null);
        let entries = entries_of_dict_without_document(&resources_json);
        return Ok((state_name, (node, with_entries(&original, &entries))));
    }
    let Some(pairs) = pairs_mut(&mut page_data) else {
        return Err(EngineError::Failed { id, message: format!("the page `{page}` has no resources") });
    };
    if let Some(slot) = pair_value(pairs, "Resources") {
        *slot = resources_json;
    }
    Ok((state_name, (page, page_data)))
}

/// Rewrite the content stream: wrap the drawing of `operand` in a
/// `PCAlpha` scope, or replace the state of the one that is there.
fn rewrite(bytes: &[u8], operand: &str, state: &str) -> Result<(Option<Vec<u8>>, usize), String> {
    let mut operations = crate::content::operations(bytes).map_err(|error| format!("{error:?}"))?;
    let name = format!("/{state}");
    // An existing scope around the drawing is changed, not nested.
    for at in 0..operations.len() {
        if operations[at].operator == "q"
            && at + 3 < operations.len()
            && operations[at + 1].operator == "gs"
            && operations[at + 2].operator == "Do"
            && operations[at + 3].operator == "Q"
            && operations[at + 2].operands.first().and_then(|value| value.as_str()) == Some(operand)
            && operations[at + 1]
                .operands
                .first()
                .and_then(|value| value.as_str())
                .is_some_and(|held| held.starts_with(&format!("/{PREFIX}")))
        {
            operations[at + 1].operands = vec![json!(name)];
            let draws = operations
                .iter()
                .filter(|operation| {
                    operation.operator == "Do"
                        && operation.operands.first().and_then(|value| value.as_str()) == Some(operand)
                })
                .count();
            return Ok((Some(crate::content::write_operations(&operations)), draws));
        }
    }
    let mut out: Vec<crate::content::Operation> = Vec::with_capacity(operations.len() + 3);
    let mut draws = 0usize;
    for operation in operations.drain(..) {
        if operation.operator == "Do"
            && operation.operands.first().and_then(|value| value.as_str()) == Some(operand)
        {
            out.push(crate::content::Operation {
                operator: "q".to_string(),
                operands: Vec::new(),
                inline: None,
            });
            out.push(crate::content::Operation {
                operator: "gs".to_string(),
                operands: vec![json!(name)],
                inline: None,
            });
            out.push(operation);
            out.push(crate::content::Operation {
                operator: "Q".to_string(),
                operands: Vec::new(),
                inline: None,
            });
            draws += 1;
        } else {
            out.push(operation);
        }
    }
    if draws == 0 {
        return Ok((None, 0));
    }
    Ok((Some(crate::content::write_operations(&out)), draws))
}

commands! {
    /// **Set the opacity** of an image or placed artwork of a page.
    ///
    /// The value is written as an `ExtGState` with `/CA` and `/ca`, and
    /// the drawing of the XObject is wrapped in a `q` … `Q` scope that
    /// sets it. A second call replaces the value rather than stacking a
    /// second scope.
    pdf.image.opacity {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The page the artwork is on.
            page: NodeRef,
            /// The resource name of the image or form in the page's XObjects.
            name: Text,
            /// The opacity: a number from 0 (transparent) to 1 (opaque).
            opacity: Number,
        },
        run: {
            let id = COMMAND.to_string();
            let page = self.page.0;
            a_page(session.document(), page)?;
            let opacity = self.opacity.0;
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(EngineError::Failed {
                    id,
                    message: "the opacity must be a number from 0 to 1".to_string(),
                });
            }
            let xobject = self.name.0.trim().trim_start_matches('/').to_string();
            if xobject.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "an image or placed artwork has a name".to_string(),
                });
            }
            let operand = format!("/{xobject}");
            // The **resources** are planned first, then the content; only
            // when both are ready is anything written.
            let (state_name, resource_write) = with_state(session.document(), page, &xobject, opacity)?;
            let Some(node) = session.document().node(page) else {
                return Err(EngineError::Failed { id, message: format!("there is no node `{page}`") });
            };
            let mut stream_writes: Vec<(String, Vec<u8>)> = Vec::new();
            let mut draws = 0usize;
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
                let (rewritten, count) = rewrite(&bytes, &operand, &state_name)
                    .map_err(|why| EngineError::Failed { id: id.clone(), message: why })?;
                if let Some(rewritten) = rewritten {
                    stream_writes.push((path, rewritten));
                    draws += count;
                }
            }
            if draws == 0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the page does not draw `{xobject}`"),
                });
            }
            let (node, data) = resource_write;
            if let Some(held) = session.document_mut()?.node_mut(node) {
                held.data = data;
            }
            for (path, bytes) in &stream_writes {
                std::fs::write(path, bytes).map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page's content cannot be written: {error}"),
                })?;
            }
            Ok(Outcome::changed(format!("the opacity of `{xobject}` is set to {opacity}"))
                .with_data(json!({
                    "page": page,
                    "xobject": xobject,
                    "opacity": opacity,
                    "state": state_name,
                    "draws": draws,
                })))
        }
    }
}
