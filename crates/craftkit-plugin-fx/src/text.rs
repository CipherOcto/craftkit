//! The **content** of a text layer, and the **animators** that drive it.
//!
//! A text layer is a layer whose content is **text**: the words of the
//! text, in the layer's own space. The text is a group in the layer's
//! property tree — `contents/text/words` — so every word of it is
//! addressable like any other property.
//!
//! And the layer may carry **animators**: a named set of properties
//! that the text answers to over a **range** of its characters. An
//! animator is a group in the same tree — `contents/text/animators/#1`
//! — and it carries the property it drives, the value it drives it to,
//! and its **selector**: the range of characters it applies to.
//!
//! # What the port found
//!
//! - **The upstream's text animator is a group with two groups in it**:
//!   its **selectors** and its **properties**. Here an animator is a
//!   group with its **selector** and its **property** — one of each,
//!   because the tree's facts are small on purpose and the upstream's
//!   animator has thirty kinds of property.
//! - **The upstream's selectors are addressed by their position** in
//!   the animator's own list, and they **combine** — add, subtract,
//!   intersect, min, max, difference. Here an animator carries **one**
//!   selector, and there is nothing to combine.
//! - **The upstream's range is in percent**, and it may count
//!   characters, words or lines. Here the range is in **characters** —
//!   the characters of the layer's own text, its words with a space
//!   between them — and there is one unit.
//! - **The upstream clamps the range** when it reads it. Here a range
//!   that is not there is **refused**.
//!
//! # What it does not do
//!
//! - **The text is not drawn**, and the animator's value changes
//!   nothing that is painted: the tree draws no text layer, and a
//!   setting of a thing that is not drawn is a fact of no use.
//! - **There is no wiggly selector and no expression selector**: an
//!   expression selector is a per-character expression, and the tree's
//!   expressions are the battery's own arithmetic.
//! - **The animator's property is one of five**: a position, a scale, a
//!   rotation, an opacity and a tracking. The upstream has thirty, and
//!   most of them are a colour.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Text};

/// The **group** the content of a layer is in.
///
/// The name is the application's own — like `transform` and `effects` —
/// and the content in it is a **text**.
const CONTENTS: &str = "contents";

/// The **properties** an animator may drive.
///
/// The names are the tree's own, and there are five of them: a
/// position, a scale, a rotation, an opacity and a tracking. The
/// upstream has thirty, and most of them are a colour — and a colour
/// is not one of the tree's facts.
const ANIMATOR_PROPERTIES: [&str; 5] = ["position", "scale", "rotation", "opacity", "tracking"];

/// The **properties** there are, for the refusal that names them.
fn animator_properties() -> String {
    ANIMATOR_PROPERTIES.join(", ")
}

/// The **layer** a node is, if it is one.
fn the_layer<'a>(
    session: &'a craftkit_sdk::Session,
    command: &str,
    node: u64,
) -> Result<&'a Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{node}`"),
        });
    };
    if found.kind != "fx.layer" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a layer", found.kind),
        });
    }
    Ok(found)
}

/// The **words** of a layer's text, if it has a text.
fn words_of(node: &Node) -> Option<Vec<String>> {
    let words = node.data.get("props")?.get(CONTENTS)?.get("text")?.get("words")?.as_array()?;
    Some(words.iter().filter_map(|word| word.as_str().map(|word| word.to_string())).collect())
}

/// The number of characters in a text.
///
/// The words are the text with a **space** between them, and the spaces
/// are characters too: a range is counted in the characters of the
/// text, and a space is one of them.
fn length_of(words: &[String]) -> usize {
    words.iter().map(|word| word.chars().count()).sum::<usize>() + words.len().saturating_sub(1)
}

/// The **animators** of a layer's text.
fn animators_of(node: &Node) -> Vec<serde_json::Value> {
    node.data
        .get("props")
        .and_then(|props| props.get(CONTENTS))
        .and_then(|contents| contents.get("text"))
        .and_then(|text| text.get("animators"))
        .and_then(|animators| animators.as_array())
        .cloned()
        .unwrap_or_default()
}

/// The **character** a number is, if it is one.
fn character(value: f64) -> Option<usize> {
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 {
        return None;
    }
    Some(value as usize)
}

/// What a value of an animator's property may be.
///
/// The tree **refuses** a value of the wrong kind, and it does not
/// clamp: an opacity outside its range is an error and not a number
/// held at the edge.
fn check_value(property: &str, value: &serde_json::Value) -> Result<(), String> {
    match property {
        "position" => {
            let point = value.as_array().filter(|point| point.len() == 2);
            let Some(point) = point else {
                return Err("the position of an animator is a point of two numbers".to_string());
            };
            if point.iter().any(|item| item.as_f64().map(|number| !number.is_finite()).unwrap_or(true)) {
                return Err("the position of an animator is a point of two numbers".to_string());
            }
            Ok(())
        }
        "opacity" => match value.as_f64() {
            Some(number) if number.is_finite() && (0.0..=100.0).contains(&number) => Ok(()),
            _ => Err("the opacity of an animator is a percentage, and this is not one".to_string()),
        },
        "scale" => match value.as_f64() {
            Some(number) if number.is_finite() && number >= 0.0 => Ok(()),
            _ => Err("the scale of an animator is a number at or above zero".to_string()),
        },
        _ => match value.as_f64() {
            Some(number) if number.is_finite() => Ok(()),
            _ => Err(format!("the {property} of an animator is a number, and this is not one")),
        },
    }
}

commands! {
    /// Give a layer a **text**: the words are its content.
    ///
    /// The text is a group in the layer's property tree, so every word
    /// of it is addressable like any other property, and the text it
    /// was given before is **replaced**.
    ///
    /// A text of **no** words is refused: a text layer is made of
    /// words.
    ///
    /// The **animators** the layer carries are kept — they are the
    /// layer's own. But a text that is shorter than an animator's range
    /// is **refused**: the animator would reach past the end of the
    /// text, and the tree refuses and it does not cut.
    fx.layer.text {
        area: "fx",
        layer: "fx",
        icon: "text",
        mutates,
        undoable,
        params: {
            /// The layer the text goes on.
            layer: NodeRef,
            /// The text: the words are split on whitespace.
            text: Text,
        },
        run: {
            let id = "fx.layer.text".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let words: Vec<String> = self.text.0.split_whitespace().map(|word| word.to_string()).collect();
            if words.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a text layer is made of words, and this one is made of none".to_string(),
                });
            }
            let length = length_of(&words);
            let animators = animators_of(node);
            for animator in &animators {
                let name = animator.get("name").and_then(|name| name.as_str()).unwrap_or("the animator");
                let to = animator
                    .get("selector")
                    .and_then(|selector| selector.get("to"))
                    .and_then(|to| to.as_f64())
                    .unwrap_or(0.0);
                if to > length as f64 {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the animator `{name}` reaches to character {to} and the text is {length} characters long"
                        ),
                    });
                }
            }
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut contents = props.get(CONTENTS).cloned().unwrap_or(serde_json::json!({}));
            contents["text"] = serde_json::json!({ "words": words, "animators": animators });
            props[CONTENTS] = contents;
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the layer `{layer}` has a text of {} word/words", words.len()))
                .with_data(serde_json::json!({ "layer": layer, "words": words })))

        }
    }

    /// Put an **animator** on a text layer.
    ///
    /// The animator is a group in the layer's property tree, and it
    /// carries the **property** it drives, the **value** it drives it
    /// to, and its **selector**: the range of the layer's characters it
    /// applies to.
    ///
    /// The property is one of five — `position`, `scale`, `rotation`,
    /// `opacity` or `tracking` — and a property that is not one of them
    /// is refused by name. The value is checked against the property:
    /// a position is a point of two numbers and an opacity is a
    /// percentage.
    ///
    /// The range is in **characters**: the text's words with a space
    /// between them, and the spaces are characters too. A range that is
    /// not there is refused — a range past the end of the text, and a
    /// range that ends before it begins.
    fx.layer.text.animator {
        area: "fx",
        layer: "fx",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The layer the animator goes on.
            layer: NodeRef,
            /// What to call the animator.
            name: Text,
            /// The property it drives: `position`, `scale`, `rotation`, `opacity` or `tracking`.
            property: Text,
            /// The value it drives that property to.
            value: serde_json::Value,
            /// The character the range begins at.
            from: Number,
            /// The character the range ends at.
            to: Number,
        },
        run: {
            let id = "fx.layer.text.animator".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let Some(words) = words_of(node) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the layer `{layer}` has no text, and an animator is of a text"),
                });
            };
            let name = self.name.0.clone();
            if name.trim().is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "an animator has a name".to_string(),
                });
            }
            let wanted = self.property.0.trim().to_string();
            let property = ANIMATOR_PROPERTIES
                .iter()
                .find(|candidate| candidate.eq_ignore_ascii_case(&wanted))
                .copied()
                .unwrap_or("");
            if property.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "there is no property `{wanted}`: the properties are {}",
                        animator_properties()
                    ),
                });
            }
            check_value(property, &self.value).map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let Some(from) = character(self.from.0) else {
                return Err(EngineError::Failed {
                    id,
                    message: "a character is a whole number of characters".to_string(),
                });
            };
            let Some(to) = character(self.to.0) else {
                return Err(EngineError::Failed {
                    id,
                    message: "a character is a whole number of characters".to_string(),
                });
            };
            if from > to {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the range of `{name}` ends at {to} and begins at {from}"),
                });
            }
            let length = length_of(&words);
            if to > length {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the range of `{name}` ends at {to} and the text is {length} characters long"),
                });
            }
            let mut animators = animators_of(node);
            if animators
                .iter()
                .any(|animator| animator.get("name").and_then(|name| name.as_str()) == Some(name.as_str()))
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the layer `{layer}` already has an animator named `{name}`"),
                });
            }
            let animator = serde_json::json!({
                "name": name,
                "property": property,
                "value": self.value.clone(),
                "selector": { "from": from, "to": to },
            });
            let index = animators.len() + 1;
            animators.push(animator.clone());
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let mut contents = props.get(CONTENTS).cloned().unwrap_or(serde_json::json!({}));
            let mut text = contents.get("text").cloned().unwrap_or(serde_json::json!({}));
            text["animators"] = serde_json::json!(animators);
            contents["text"] = text;
            props[CONTENTS] = contents;
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!(
                "the animator `{name}` of the layer `{layer}` drives the {property} of its characters from {from} to {to}"
            ))
            .with_data(serde_json::json!({
                "layer": layer,
                "animator": index,
                "name": name,
                "property": property,
                "value": self.value.clone(),
                "selector": { "from": from, "to": to },
            })))

        }
    }
}
