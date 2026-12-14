//! The **equation**: a floating thing on a sheet that holds a source
//! and the layout of it.
//!
//! The **source** is written in a small TeX, and the **maths engine**
//! lays it out: the engine is a battery of its own
//! (`craftkit-maths`), and the battery's command asks it through the
//! session, so the same answer does not live in two places.
//!
//! The **layout** is held beside the source, and it is a **cache**: the
//! engine may lay the same source out again, and the answer is the
//! same.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

/// The **command** of the maths engine: the source, laid out.
const LAYOUT: &str = "maths.equation.layout";

commands! {
    /// **Put** an **equation** on a sheet: a thing that holds a source
    /// and the layout of it.
    ///
    /// The **maths engine** lays the source out, and the layout is held
    /// beside the source. A program without the engine linked in has
    /// no equations: the refusal says so.
    ///
    /// The equation is a **node** of its own under the sheet, and it may
    /// stand nowhere: a node with no place is not an error.
    grid.equation.add {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The sheet it goes on.
            sheet: NodeRef,
            /// The source of the equation.
            source: Text,
            /// The size of it, in points. Without it, the engine's own.
            size: Option<Number>,
            /// What to call it. Without it, the source.
            name: Option<Text>,
        },
        run: {
            let id = "grid.equation.add".to_string();
            let sheet = self.sheet.0;
            let source = self.source.0.clone();
            if source.trim().is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "an equation has a source".to_string(),
                });
            }
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is not a sheet"),
                });
            }
            // The **layout**: the maths engine lays the source out.
            let mut params = json!({ "source": source });
            if let Some(size) = &self.size {
                params["size"] = json!(size.0);
            }
            let layout = session.execute(LAYOUT, &params).map_err(|error| {
                EngineError::Failed {
                    id: id.clone(),
                    message: match error {
                        EngineError::Unknown(name) => {
                            format!("the maths engine is not in this program: `{name}` is not a command")
                        }
                        other => format!("the source cannot be laid out: {other}"),
                    },
                }
            })?;
            // The **name** of the equation: what the caller names it, or
            // the source.
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => source.trim().to_string(),
            };
            let equation = session.document_mut()?.add_node_with_under(
                Some(sheet),
                name.clone(),
                "grid.equation",
                None,
                json!({
                    "source": source,
                    "layout": layout.data,
                }),
            );
            Ok(Outcome::changed(format!("added the equation `{name}`")).with_data(json!({
                "id": equation,
                "sheet": sheet,
                "name": name,
            })))

        }
    }
}

/// The **layout** of an equation, as the node holds it.
pub fn layout_of(node: &craftkit_sdk::Node) -> Json {
    node.data.get("layout").cloned().unwrap_or(Json::Null)
}
