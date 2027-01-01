//! The **renaming of a spot ink** across the document's colour spaces.
//!
//! A spot ink is named in a `Separation` or `DeviceN` colour space, and
//! in the attributes of a `DeviceN` space and the separation info of a
//! page. Renaming it changes every one of those names, and leaves the
//! alternate space and the tint transform as they were, so the page
//! looks the same on screen.
//!
//! # The rules
//!
//! - **The old name is gone.** Every `Separation` and `DeviceN` colour
//!   space that names the old ink names the new one, and the attribute
//!   dictionaries keyed by it (`/Colorants`, and `/MixingHints`'s
//!   `/Solidities`, `/DotGain` and `/PrintingOrder`) and a page's
//!   `/SeparationInfo /DeviceColorant` are renamed with it.
//! - **A process ink cannot be renamed away.** `Cyan`, `Magenta`,
//!   `Yellow` and `Black` name the process plates; `All` and `None` are
//!   not inks; a name is not empty and is at most 127 bytes.
//! - **A `DeviceN` that names both inks is refused.** Renaming one
//!   component of such a space would leave two components of one ink,
//!   so the command refuses and changes nothing.
//! - **Renaming to an ink the file already names merges the two.** The
//!   answer says `merged`.
//!
//! # What it does not do
//!
//! - **The content streams are not rewritten.** They name colour spaces
//!   by resource name and not by ink; an inline image's own colour space
//!   keeps the old name.
//! - **The name is the file's plain string.** The `#XX` spelling of an
//!   escaped PDF name is not decoded here.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Outcome, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.ink.rename";

/// The **process colorants**, which name the device's own plates.
const PROCESS: [&str; 4] = ["Cyan", "Magenta", "Yellow", "Black"];

/// The longest ink name a reader has to accept (ISO 32000-1 Annex C).
const INK_NAME_LENGTH: usize = 127;

/// The keys whose dictionary is keyed by ink names.
const KEYED_BY_INK: [&str; 4] = ["Colorants", "Solidities", "DotGain", "PrintingOrder"];

/// What the rename does as it walks.
struct Rename {
    /// The old name.
    from: String,
    /// The new name.
    to: String,
    /// How many colour spaces changed.
    spaces: usize,
}

/// Whether a colour space array names an ink, and whether it names both.
fn names_of(array: &[Json]) -> Option<Vec<&str>> {
    let kind = array.first()?.as_str()?;
    match kind {
        "Separation" => array.get(1)?.as_str().map(|name| vec![name]),
        "DeviceN" => {
            let list = array.get(1)?.as_array()?;
            Some(list.iter().filter_map(|value| value.as_str()).collect())
        }
        _ => None,
    }
}

/// Whether the document names an ink in any colour space.
fn document_names_ink(document: &craftkit_sdk::Document, name: &str) -> bool {
    fn walk(value: &Json, name: &str, depth: usize) -> bool {
        if depth > crate::MAX_ANCESTORS {
            return false;
        }
        match value {
            Json::Array(list) => {
                if names_of(list).is_some_and(|names| names.contains(&name)) {
                    return true;
                }
                list.iter().any(|item| walk(item, name, depth + 1))
            }
            Json::Object(map) => map.values().any(|item| walk(item, name, depth + 1)),
            _ => false,
        }
    }
    document.walk().any(|node| walk(&node.data, name, 0))
}

/// Whether a `DeviceN` space of the document names both inks.
fn a_space_names_both(document: &craftkit_sdk::Document, from: &str, to: &str) -> bool {
    fn walk(value: &Json, from: &str, to: &str, depth: usize) -> bool {
        if depth > crate::MAX_ANCESTORS {
            return false;
        }
        match value {
            Json::Array(list) => {
                if let Some(names) = names_of(list)
                    && names.contains(&from)
                    && names.contains(&to)
                {
                    return true;
                }
                list.iter().any(|item| walk(item, from, to, depth + 1))
            }
            Json::Object(map) => map.values().any(|item| walk(item, from, to, depth + 1)),
            _ => false,
        }
    }
    document.walk().any(|node| walk(&node.data, from, to, 0))
}

/// Rename the ink in a value; the answer is whether anything changed.
///
/// `keyed` is true when the entries of an object are keyed by ink name.
fn rename_value(value: &mut Json, rename: &mut Rename, keyed: bool, depth: usize) -> bool {
    if depth > crate::MAX_ANCESTORS {
        return false;
    }
    let mut changed = false;
    match value {
        Json::Array(list) => {
            if let Some(names) = names_of(list)
                && names.contains(&rename.from.as_str())
            {
                let kind = list.first().and_then(|value| value.as_str()).unwrap_or_default();
                match kind {
                    "Separation" => {
                        if let Some(slot) = list.get_mut(1) {
                            *slot = json!(rename.to);
                            rename.spaces += 1;
                            changed = true;
                        }
                    }
                    "DeviceN" => {
                        let mut touched = false;
                        if let Some(slot) = list.get_mut(1).and_then(|names| names.as_array_mut()) {
                            for name in slot.iter_mut() {
                                if name.as_str() == Some(rename.from.as_str()) {
                                    *name = json!(rename.to);
                                    touched = true;
                                }
                            }
                        }
                        if touched {
                            rename.spaces += 1;
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            for item in list.iter_mut() {
                changed |= rename_value(item, rename, false, depth + 1);
            }
        }
        Json::Object(map) => {
            // A **reference** has no entries; nothing to rename in it.
            if let Some(entries) = map.get_mut("entries").and_then(|entries| entries.as_array_mut()) {
                for entry in entries.iter_mut() {
                    let Some(pair) = entry.as_array_mut() else { continue };
                    let key = pair.first().and_then(|key| key.as_str()).map(String::from);
                    let Some(key) = key else { continue };
                    if keyed
                        && key == rename.from
                        && let Some(slot) = pair.first_mut()
                    {
                        *slot = json!(rename.to);
                        changed = true;
                    }
                    if key == "DeviceColorant"
                        && pair.get(1).and_then(|value| value.as_str()) == Some(rename.from.as_str())
                        && let Some(slot) = pair.get_mut(1)
                    {
                        *slot = json!(rename.to);
                        changed = true;
                    }
                    let child_keyed = KEYED_BY_INK.contains(&key.as_str());
                    if let Some(child) = pair.get_mut(1) {
                        changed |= rename_value(child, rename, child_keyed, depth + 1);
                    }
                }
            } else {
                // An inline dictionary is `{"entries": …}`; a bare map is
                // walked for completeness.
                for item in map.values_mut() {
                    changed |= rename_value(item, rename, false, depth + 1);
                }
            }
        }
        _ => {}
    }
    changed
}

/// The refusal of a pair of ink names, if there is one.
fn refusal(from: &str, to: &str) -> Option<String> {
    if from.is_empty() || to.is_empty() {
        return Some("an ink name is not empty".to_string());
    }
    if from.len() > INK_NAME_LENGTH || to.len() > INK_NAME_LENGTH {
        return Some(format!("an ink name is at most {INK_NAME_LENGTH} bytes"));
    }
    if from == "All" || from == "None" || to == "All" || to == "None" {
        return Some("`All` and `None` are not inks".to_string());
    }
    if PROCESS.contains(&from) {
        return Some(format!("`{from}` is a process ink and cannot be renamed"));
    }
    if from == to {
        return Some("the ink already has that name".to_string());
    }
    None
}

commands! {
    /// **Rename** a spot ink across the document's colour spaces.
    ///
    /// Every `Separation` and `DeviceN` colour space that names the old
    /// ink names the new one, and so do the attribute dictionaries keyed
    /// by it and a page's separation info.
    ///
    /// Renaming to an ink the file already names merges the two, and the
    /// answer says so. A `DeviceN` space that names both inks is refused
    /// and nothing is changed.
    pdf.ink.rename {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The ink that is renamed.
            from: Text,
            /// The name it takes.
            to: Text,
        },
        run: {
            let id = COMMAND.to_string();
            let from = self.from.0.trim().to_string();
            let to = self.to.0.trim().to_string();
            if let Some(why) = refusal(&from, &to) {
                return Err(EngineError::Failed { id, message: why });
            }
            if a_space_names_both(session.document(), &from, &to) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "a DeviceN space names both `{from}` and `{to}`, and renaming would give it two components of one ink"
                    ),
                });
            }
            let merged = document_names_ink(session.document(), &to);
            let nodes: Vec<u64> = session
                .document()
                .walk()
                .filter(|node| node.kind == "pdf.object" || node.kind == "pdf.stream")
                .map(|node| node.id)
                .collect();
            let mut rename = Rename { from: from.clone(), to: to.clone(), spaces: 0 };
            let mut objects = 0usize;
            let mut writes: Vec<(u64, Json)> = Vec::new();
            for node in nodes {
                let Some(held) = session.document().node(node) else { continue };
                let mut data = held.data.clone();
                let before = data.clone();
                if rename_value(&mut data, &mut rename, false, 0) && data != before {
                    writes.push((node, data));
                }
            }
            for (node, data) in writes {
                if let Some(held) = session.document_mut()?.node_mut(node) {
                    held.data = data;
                }
                objects += 1;
            }
            if rename.spaces == 0 {
                return Ok(Outcome::new(format!("the document names no ink `{from}`")));
            }
            Ok(Outcome::changed(format!("the ink `{from}` is renamed to `{to}`")).with_data(json!({
                "from": from,
                "to": to,
                "spaces": rename.spaces,
                "objects": objects,
                "merged": merged,
            })))
        }
    }
}
