//! The **style** of a dimension: a named set of facts, and the
//! dimension that names it.
//!
//! A dimension says how much it measures and what it says. A **style**
//! is the **named set of facts** that says how the text is written: how
//! many decimals the number has, and what stands after it.
//!
//! # The rules
//!
//! - **A style is an entry in a library.** The styles are the
//!   drawing's own, and a dimension names one of them.
//! - **A style that is not in the library is refused by name.** The
//!   tree refuses a name it does not know.
//! - **The facts of a style are derived, never stored.** The dimension
//!   holds the **name** of its style and a **relation** to the entry;
//!   the decimals and the suffix live in the style.
//! - **A dimension with no style has the tree's own facts.** Three
//!   decimals, and nothing after the number.
//!
//! # What the port found
//!
//! - **The upstream's dimension style has twenty-odd facts**: an arrow
//!   size, a text height, a colour, a suffix, a prefix, a rounding, a
//!   scale, a zero suppression, a tick mark and more. Here a style is
//!   the **two facts the tree's text has** — the decimals and the
//!   suffix — and the rest of the upstream's style is not here.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

/// The **relation** a dimension holds to its style.
pub(crate) const STYLE: &str = "cad.style";

/// How many decimals a dimension has when it has **no style**: the
/// tree's own number.
pub(crate) const DECIMALS: usize = 3;

/// The **most** decimals a style may say: the tree's own bound.
const MOST_DECIMALS: usize = 6;

/// The **style** a dimension is written with, if it has one.
pub(crate) fn style_of<'a>(
    document: &'a craftkit_sdk::Document,
    dimension: &craftkit_sdk::Node,
) -> Option<&'a craftkit_sdk::Node> {
    let relations = document.relations_from(dimension.id, Some(STYLE));
    let relation = relations.first()?;
    document.node(relation.to)
}

/// The **decimals** of a style: how many the number in the text has.
pub(crate) fn decimals_of(style: &craftkit_sdk::Node) -> Option<usize> {
    style
        .data
        .get("decimals")
        .and_then(|decimals| decimals.as_u64())
        .map(|decimals| decimals as usize)
        .filter(|decimals| *decimals <= MOST_DECIMALS)
}

/// The **suffix** of a style: what stands after the number.
pub(crate) fn suffix_of(style: &craftkit_sdk::Node) -> Option<String> {
    style.data.get("suffix").and_then(|suffix| suffix.as_str()).map(|suffix| suffix.to_string())
}

/// The **style** of the drawing's library, by name.
pub(crate) fn style_named(
    document: &craftkit_sdk::Document,
    drawing: u64,
    name: &str,
) -> Option<std::sync::Arc<craftkit_sdk::Node>> {
    document.node(drawing).and_then(|drawing| {
        drawing
            .children
            .iter()
            .find(|child| child.kind == "cad.dimensionstyle" && child.name == name)
            .cloned()
    })
}

commands! {
    /// **Add** a **dimension style** to a drawing's library.
    ///
    /// The style is the **named set of facts** a dimension is written
    /// with: how many decimals the number has, and what stands after
    /// it.
    cad.dimension.style.add {
        area: "cad",
        layer: "cad",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The drawing whose library it goes in.
            drawing: NodeRef,
            /// The style's name.
            name: Text,
            /// How many decimals the number has: at most six.
            decimals: Option<Number>,
            /// What stands after the number.
            suffix: Option<Text>,
        },
        run: {
            let id = "cad.dimension.style.add".to_string();
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a style has a name".to_string(),
                });
            }
            let drawing = self.drawing.0;
            let Some(node) = session.document().node(drawing) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no drawing `{drawing}`"),
                });
            };
            if node.kind != "cad.drawing" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{drawing}` is a `{}` and not a drawing", node.kind),
                });
            }
            if node
                .children
                .iter()
                .any(|child| child.kind == "cad.dimensionstyle" && child.name == name)
            {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the library already has a style called `{name}`"),
                });
            }
            let decimals = match &self.decimals {
                Some(decimals) if decimals.0.is_finite() => {
                    let decimals = decimals.0.round();
                    if decimals < 0.0 || decimals > MOST_DECIMALS as f64 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("a style has at most {MOST_DECIMALS} decimals"),
                        });
                    }
                    decimals as usize
                }
                Some(_) => {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the decimals of a style are a whole number".to_string(),
                    });
                }
                None => DECIMALS,
            };
            let suffix = self.suffix.as_ref().map(|suffix| suffix.0.clone()).unwrap_or_default();
            let made = session.document_mut()?.add_node_with_under(
                Some(drawing),
                name.clone(),
                "cad.dimensionstyle",
                None,
                json!({ "decimals": decimals, "suffix": suffix }),
            );
            Ok(Outcome::changed(format!("added the style `{name}`"))
                .with_data(json!({ "id": made, "name": name, "decimals": decimals })))

        }
    }
}
