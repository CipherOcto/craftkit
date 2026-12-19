//! How a document is **looked at**: its rulers, the zero point of its
//! view, and the preferences the document keeps.
//!
//! These are **facts of the document**: they are kept in the document's
//! payload, they are read back from the document's evaluated facts, and
//! the front end reads them and does not write them.
//!
//! The rules:
//!
//! - a **ruler** measures in one of the tree's units — `points`, `picas`,
//!   `inches`, `millimetres` or `centimetres` — and the rulers' **origin**
//!   is the `spread`, the `page` or the `spine`;
//! - a unit or an origin that is not one of those is refused by name, and
//!   an axis that was never set says nothing, not `points`;
//! - the **zero point** is a place `x` by `y` from the ruler's origin,
//!   each axis a finite number, and it may be **locked**; a locked zero
//!   point refuses to move or reset;
//! - a **preference** is a name the tree knows with a value of the kind it
//!   takes: a flag is true or false, and a length is a number above zero
//!   in points; a name the tree does not know is refused by name.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Text};

/// The **units** a ruler may measure in: the tree's own.
pub const RULER_UNITS: [&str; 5] = ["points", "picas", "inches", "millimetres", "centimetres"];

/// The places a ruler's **origin** may be.
pub const RULER_ORIGINS: [&str; 3] = ["spread", "page", "spine"];

/// What a **preference's** value is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PreferenceKind {
    /// A flag: true or false.
    Flag,
    /// A length in points, above zero.
    Length,
}

/// The **preferences** the tree knows: each name with the kind of value
/// it takes.
pub const PREFERENCES: [(&str, PreferenceKind); 8] = [
    ("show_hidden_characters", PreferenceKind::Flag),
    ("typographers_quotes", PreferenceKind::Flag),
    ("scale_strokes", PreferenceKind::Flag),
    ("dimensions_include_stroke", PreferenceKind::Flag),
    ("transformations_are_totals", PreferenceKind::Flag),
    ("absolute_page_numbers", PreferenceKind::Flag),
    ("glyph_fallback", PreferenceKind::Flag),
    ("keyboard_increment", PreferenceKind::Length),
];

/// The **rulers** of a document, as they are kept: the unit each axis
/// measures in, and the origin they measure from.
///
/// An axis that was not set says nothing, not `points`.
pub fn rulers_of(node: &Node) -> Json {
    let rulers = node.data.get("rulers");
    let field = |name: &str| {
        rulers
            .and_then(|rulers| rulers.get(name))
            .and_then(|value| value.as_str())
            .map(|text| json!(text))
            .unwrap_or(Json::Null)
    };
    json!({
        "horizontal": field("horizontal"),
        "vertical": field("vertical"),
        "origin": field("origin"),
    })
}

/// The **zero point** of a document's view, as it is kept: its place and
/// whether it is locked.
///
/// A document that has not moved its zero point has it at the origin.
pub fn zero_of(node: &Node) -> Json {
    let zero = node.data.get("zero");
    let axis = |name: &str| {
        zero.and_then(|zero| zero.get(name))
            .and_then(|value| value.as_f64())
            .filter(|value| value.is_finite())
            .unwrap_or(0.0)
    };
    let locked = zero.and_then(|zero| zero.get("locked")).and_then(|value| value.as_bool()).unwrap_or(false);
    json!({ "x": axis("x"), "y": axis("y"), "locked": locked })
}

/// The **preferences** a document has set: their names and their values.
pub fn preferences_of(node: &Node) -> Json {
    match node.data.get("preferences").and_then(|preferences| preferences.as_object()) {
        Some(table) => Json::Object(table.clone()),
        None => Json::Object(Map::new()),
    }
}

/// One of the tree's **units**, by name, trimmed and in lower case.
fn unit_of(text: &str) -> Option<&'static str> {
    let name = text.trim().to_ascii_lowercase();
    RULER_UNITS.iter().find(|unit| **unit == name).copied()
}

/// One of the tree's **origins**, by name, trimmed and in lower case.
fn origin_of(text: &str) -> Option<&'static str> {
    let name = text.trim().to_ascii_lowercase();
    RULER_ORIGINS.iter().find(|origin| **origin == name).copied()
}

/// One of the tree's **preferences**, by name, trimmed and in lower case.
fn preference_of(name: &str) -> Option<(&'static str, PreferenceKind)> {
    let name = name.trim().to_ascii_lowercase();
    PREFERENCES.iter().find(|(known, _)| *known == name).copied()
}

commands! {
    /// **Set** the rulers of a document: the unit each axis measures in,
    /// and the origin the rulers measure from.
    ///
    /// An axis or an origin that is not said keeps what it had.
    layout.ruler.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The unit the horizontal ruler measures in: `points`,
            /// `picas`, `inches`, `millimetres` or `centimetres`.
            horizontal: Option<Text>,
            /// The unit the vertical ruler measures in.
            vertical: Option<Text>,
            /// What the rulers measure from: `spread`, `page` or `spine`.
            origin: Option<Text>,
        },
        run: {
            let id = "layout.ruler.set".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "layout.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            if self.horizontal.is_none() && self.vertical.is_none() && self.origin.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let mut chosen: Vec<(&str, &'static str)> = Vec::new();
            for (name, given) in [("horizontal", &self.horizontal), ("vertical", &self.vertical)] {
                let Some(given) = given else { continue };
                let Some(unit) = unit_of(&given.0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{}` is not a unit: it is one of {}",
                            given.0.trim(),
                            RULER_UNITS.join(", ")
                        ),
                    });
                };
                chosen.push((name, unit));
            }
            if let Some(given) = &self.origin {
                let Some(origin) = origin_of(&given.0) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "`{}` is not a ruler origin: it is one of {}",
                            given.0.trim(),
                            RULER_ORIGINS.join(", ")
                        ),
                    });
                };
                chosen.push(("origin", origin));
            }
            let mut rulers = match node.data.get("rulers").and_then(|rulers| rulers.as_object()).cloned() {
                Some(map) => map,
                None => Map::new(),
            };
            for (name, value) in chosen {
                rulers.insert(name.to_string(), Json::String(value.to_string()));
            }
            if let Some(node) = session.document_mut()?.node_mut(document) {
                node.data["rulers"] = Json::Object(rulers);
            }
            let rulers = session.document().node(document).map(rulers_of).unwrap_or(Json::Null);
            Ok(Outcome::changed(format!("the rulers of the document `{document}` are set"))
                .with_data(json!({ "document": document, "rulers": rulers })))

        }
    }

    /// **Set** the zero point of a document's view.
    ///
    /// The zero point is a place measured from the ruler's origin. It
    /// may be locked, and a locked zero point refuses to move or reset.
    /// A reset puts it back at the origin.
    layout.view.zero.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The place of the zero point, in points right of the ruler
            /// origin.
            x: Option<Number>,
            /// The place of the zero point, in points below the ruler
            /// origin.
            y: Option<Number>,
            /// Put the zero point back at the origin.
            reset: Option<Bool>,
            /// Whether the zero point is locked.
            locked: Option<Bool>,
        },
        run: {
            let id = "layout.view.zero.set".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "layout.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let reset = self.reset.as_ref().map(|flag| flag.0).unwrap_or(false);
            let moving = reset || self.x.is_some() || self.y.is_some();
            if !moving && self.locked.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            if reset && (self.x.is_some() || self.y.is_some()) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the zero point is reset or moved, and not both".to_string(),
                });
            }
            let current = zero_of(node);
            let was_locked = current["locked"].as_bool().unwrap_or(false);
            if moving && was_locked {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the zero point is locked".to_string(),
                });
            }
            let mut x = current["x"].as_f64().unwrap_or(0.0);
            let mut y = current["y"].as_f64().unwrap_or(0.0);
            if reset {
                x = 0.0;
                y = 0.0;
            }
            for (axis, given) in [("x", &self.x), ("y", &self.y)] {
                let Some(given) = given else { continue };
                let value = given.0;
                if !value.is_finite() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("{value} is not a place: each axis is a finite number"),
                    });
                }
                if axis == "x" {
                    x = value;
                } else {
                    y = value;
                }
            }
            let locked = self.locked.as_ref().map(|flag| flag.0).unwrap_or(was_locked);
            let zero = json!({ "x": x, "y": y, "locked": locked });
            if let Some(node) = session.document_mut()?.node_mut(document) {
                node.data["zero"] = zero.clone();
            }
            Ok(Outcome::changed(format!("the zero point of the document `{document}` is set"))
                .with_data(json!({ "document": document, "zero": zero })))

        }
    }

    /// **Set** a preference of a document.
    ///
    /// The preference is named and its value is given. A name the tree
    /// does not know is refused by name, and a value that is not of the
    /// kind the preference takes is refused.
    layout.preference.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The preference's name: one of the tree's preferences.
            name: Text,
            /// The preference's value: a flag is `true` or `false`, and a
            /// length is a number above zero in points.
            value: Json,
        },
        run: {
            let id = "layout.preference.set".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "layout.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let Some((name, kind)) = preference_of(&self.name.0) else {
                let known: Vec<&str> = PREFERENCES.iter().map(|(known, _)| *known).collect();
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{}` is not a preference the tree knows: it is one of {}",
                        self.name.0.trim(),
                        known.join(", ")
                    ),
                });
            };
            let value = match kind {
                PreferenceKind::Flag => match &self.value {
                    Json::Bool(flag) => json!(flag),
                    _ => {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("`{name}` is a flag: its value is true or false"),
                        });
                    }
                },
                PreferenceKind::Length => match self.value.as_f64().filter(|number| number.is_finite() && *number > 0.0)
                {
                    Some(number) => json!(number),
                    None => {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("`{name}` is a length: its value is a number above zero in points"),
                        });
                    }
                },
            };
            let mut preferences = match node.data.get("preferences").and_then(|table| table.as_object()).cloned() {
                Some(map) => map,
                None => Map::new(),
            };
            preferences.insert(name.to_string(), value.clone());
            if let Some(node) = session.document_mut()?.node_mut(document) {
                node.data["preferences"] = Json::Object(preferences);
            }
            let preferences = session.document().node(document).map(preferences_of).unwrap_or(Json::Null);
            Ok(Outcome::changed(format!("the document `{document}` has the preference `{name}`"))
                .with_data(json!({
                    "document": document,
                    "name": name,
                    "value": value,
                    "preferences": preferences,
                })))

        }
    }
}
