//! The **character** of a style.
//!
//! A style is a name and what it applies to, and it carries the
//! **character** of the text it applies to: the font, the size, the
//! colour, and whether the text is bold, italic or underlined.
//!
//! A style may be **based on** another, and the character of a style is
//! the character of its base **with its own on top**: a style that
//! says nothing about the size has the size of its base, and a style
//! that says a size has its own.
//!
//! The rules:
//!
//! - a **colour** is the kit's colour, `#rrggbb`, and a text that is
//!   not one is refused;
//! - a **size** is a number that is finite and above zero, and one
//!   that is not is refused;
//! - a **font** is not nothing, and a font that is nothing is refused;
//! - the chain of styles is **bounded**, and a chain that comes back
//!   to itself stops: a cycle is not a hang.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome, Text};

/// The most a chain of styles may be **long**.
pub const MAX_STYLE_CHAIN: usize = 32;

/// The **character** a style carries.
pub fn character_of(style: &Node) -> Json {
    style.data.get("character").cloned().unwrap_or(Json::Object(craftkit_sdk::serde_json::Map::new()))
}

/// The **style** a block is on, if it is on one.
pub fn style_of_block(document: &craftkit_sdk::Document, block: u64) -> Option<Node> {
    let relation = document
        .relations
        .iter()
        .find(|relation| relation.kind == "prose.styled_by" && relation.from == block)?;
    document.node(relation.to).cloned()
}

/// The **chain** of a style, from the furthest base to the style
/// itself.
///
/// The walk is **bounded** and it stops at a style it has already
/// seen, so a cycle ends the chain instead of hanging the program.
pub(crate) fn chain_of(document: &craftkit_sdk::Document, style: u64) -> Vec<u64> {
    chain_of_with(document, style).0
}

/// The **chain** of a style, and whether the walk **stopped** at the
/// bound.
///
/// The walk stops at a style it has already seen as well, and that is
/// the end of the chain and not a cut: only the bound is a cut.
pub(crate) fn chain_of_with(document: &craftkit_sdk::Document, style: u64) -> (Vec<u64>, bool) {
    let mut chain: Vec<u64> = Vec::new();
    let mut seen: Vec<u64> = vec![style];
    let mut current = style;
    // Whether the walk stopped at the bound: the chain is shorter than
    // the styles it is made of, and the answer says so.
    let mut truncated = false;
    for _ in 0..MAX_STYLE_CHAIN {
        let Some(relation) = document
            .relations
            .iter()
            .find(|relation| relation.kind == "prose.based_on" && relation.from == current)
        else {
            break;
        };
        let base = relation.to;
        chain.push(base);
        if seen.contains(&base) {
            break;
        }
        seen.push(base);
        current = base;
    }
    if chain.len() >= MAX_STYLE_CHAIN
        && document
            .relations
            .iter()
            .any(|relation| relation.kind == "prose.based_on" && relation.from == current)
    {
        // The chain is **cut** at the bound: there is a base below it
        // that was not read, and the answer says so.
        truncated = true;
    }
    chain.reverse();
    chain.push(style);
    (chain, truncated)
}
/// The **character** of a style, with the character of its base under
/// it.
///
/// The chain is walked from the furthest base to the style itself, so
/// that the nearer style wins.
pub fn effective_character(document: &craftkit_sdk::Document, style: u64) -> Json {
    let mut character = craftkit_sdk::serde_json::Map::new();
    // The **theme** is under everything: the font a style does not
    // say of its own is the theme's, and so is the accent colour of
    // a heading.
    if let Some(theme) = crate::theme::character_of_theme(document, style).as_object().cloned() {
        for (key, value) in theme {
            character.insert(key, value);
        }
    }
    for id in chain_of(document, style) {
        let Some(node) = document.node(id) else { continue };
        let Some(map) = character_of(node).as_object().cloned() else { continue };
        for (key, value) in map {
            character.insert(key, value);
        }
    }
    Json::Object(character)
}

commands! {
    /// **Set** the character of a style.
    ///
    /// The character that is said is set, and the character that is not
    /// said stays as it was: a style that says the size and not the font
    /// has the font it had.
    prose.style.character {
        area: "prose",
        layer: "prose",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The style.
            style: NodeRef,
            /// The **font** of the text.
            font: Option<Text>,
            /// The **size** of the text.
            size: Option<Number>,
            /// The **colour** of the text, as `#rrggbb`.
            colour: Option<Text>,
            /// Whether the text is **bold**.
            bold: Option<Bool>,
            /// Whether the text is **italic**.
            italic: Option<Bool>,
            /// Whether the text is **underlined**.
            underline: Option<Bool>,
        },
        run: {
            let id = "prose.style.character".to_string();
            let style = self.style.0;
            let Some(node) = session.document().node(style) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no style `{style}`"),
                });
            };
            if node.kind != "prose.style" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{style}` is a `{}` and not a style", node.kind),
                });
            }
            // The **character** that is being put on.
            let mut character = match character_of(node).as_object().cloned() {
                Some(map) => map,
                None => craftkit_sdk::serde_json::Map::new(),
            };
            if let Some(font) = &self.font {
                let font = font.0.trim().to_string();
                if font.is_empty() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "a font is not nothing".to_string(),
                    });
                }
                character.insert("font".to_string(), Json::String(font));
            }
            if let Some(size) = &self.size {
                let size = size.0;
                if !size.is_finite() || size <= 0.0 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("{size} is not a size: a size is a number above zero"),
                    });
                }
                character.insert("size".to_string(), Json::from(size));
            }
            if let Some(colour) = &self.colour {
                let text = colour.0.trim().to_string();
                if let Err(why) = craftkit_sdk::Colour::from_hex(&text) {
                    return Err(EngineError::Failed { id: id.clone(), message: why });
                }
                character.insert("colour".to_string(), Json::String(text));
            }
            if let Some(bold) = &self.bold {
                character.insert("bold".to_string(), Json::Bool(bold.0));
            }
            if let Some(italic) = &self.italic {
                character.insert("italic".to_string(), Json::Bool(italic.0));
            }
            if let Some(underline) = &self.underline {
                character.insert("underline".to_string(), Json::Bool(underline.0));
            }
            if character.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            if let Some(node) = session.document_mut()?.node_mut(style) {
                node.data["character"] = Json::Object(character);
            }
            Ok(Outcome::changed(format!("the character of the style `{style}` is set"))
                .with_data(json!({ "style": style })))

        }
    }

    /// **Read** the character of a style, with the character of its base
    /// under it.
    prose.style.character.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The style.
            style: NodeRef,
        },
        run: {
            let id = "prose.style.character.read".to_string();
            let style = self.style.0;
            let Some(node) = session.document().node(style) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no style `{style}`"),
                });
            };
            if node.kind != "prose.style" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{style}` is a `{}` and not a style", node.kind),
                });
            }
            let character = effective_character(session.document(), style);
            let (chain, truncated) = chain_of_with(session.document(), style);
            Ok(Outcome::new(format!("the style `{style}` has a character")).with_data(json!({
                "style": style,
                "character": character,
                "chain": chain,
                // The chain of the style is **cut** at the bound, and
                // the answer says so.
                "chain_truncated": truncated,
            })))

        }
    }

    /// **Read** the character of a block: the character of the style it is
    /// on.
    prose.block.character {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The block.
            block: NodeRef,
        },
        run: {
            let id = "prose.block.character".to_string();
            let block = self.block.0;
            let Some(node) = session.document().node(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no block `{block}`"),
                });
            };
            if !node.kind.starts_with("prose.block.") {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{block}` is a `{}` and not a block", node.kind),
                });
            }
            let Some(style) = style_of_block(session.document(), block) else {
                return Ok(Outcome::new(format!("the block `{block}` is on no style")).with_data(json!({
                    "block": block,
                    "style": Json::Null,
                    "character": Json::Object(craftkit_sdk::serde_json::Map::new()),
                })));
            };
            let character = effective_character(session.document(), style.id);
            let (_, truncated) = chain_of_with(session.document(), style.id);
            Ok(Outcome::new(format!("the block `{block}` is on the style `{}`", style.name)).with_data(json!({
                "block": block,
                "style": style.id,
                "character": character,
                // The chain of the style is **cut** at the bound, and
                // the answer says so.
                "chain_truncated": truncated,
            })))

        }
    }

    /// **Delete** a **style**.
    ///
    /// A style is a name and what it applies to, and a style that is not
    /// used may be taken away. The blocks that were in it are **left as
    /// they are**: the edge that said which style they were in is taken
    /// away, so they have no style — and the tree's rule is the same, a
    /// block that was in a deleted style is in the default style
    /// afterwards.
    ///
    /// The rules:
    ///
    /// - a node that is **not a style** is refused, and so is a style
    ///   that is not there;
    /// - a style that **another style is based on** is refused: the other
    ///   style would lose the base it was based on, and a chain that
    ///   begins nowhere is not a chain.
    prose.style.delete {
        area: "prose",
        layer: "prose",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The style to delete.
            style: NodeRef,
        },
        run: {
            let id = "prose.style.delete".to_string();
            let style = self.style.0;
            let Some(node) = session.document().node(style) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no style `{style}`"),
                });
            };
            if node.kind != "prose.style" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{style}` is a `{}` and not a style", node.kind),
                });
            }
            let name = node.name.clone();
            // A style that another style is **based on** may not be
            // deleted.
            let based = session
                .document()
                .relations
                .iter()
                .find(|relation| relation.kind == "prose.based_on" && relation.to == style)
                .map(|relation| (relation.from, relation.payload.get("based_on").cloned().unwrap_or(Json::Null)));
            if let Some((other, other_name)) = based {
                let other_name = match other_name {
                    Json::String(text) => text,
                    _ => format!("the style `{other}`"),
                };
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the style `{other_name}` is based on the style `{name}`"),
                });
            }
            // The **blocks** that were in the style: the edge is taken
            // away, and the blocks are left as they are.
            let blocks: Vec<u64> = session
                .document()
                .relations
                .iter()
                .filter(|relation| relation.kind == "prose.styled_by" && relation.to == style)
                .map(|relation| relation.from)
                .collect();
            let document = session.document_mut()?;
            document.remove_relations(|relation| {
                (relation.kind == "prose.styled_by" || relation.kind == "prose.based_on") && relation.to == style
            });
            document.remove_node(style);
            Ok(Outcome::changed(format!("deleted the style `{name}`")).with_data(json!({
                "style": style,
                "name": name,
                "blocks": blocks.len(),
            })))

        }
    }

    /// **Read** the **styles** of a document.
    ///
    /// A query: it does not change the document. Each style is given with
    /// what it applies to, the style it is **based on**, and the blocks
    /// that are in it.
    prose.style.list {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The document to look in.
            document: NodeRef,
        },
        run: {
            let id = "prose.style.list".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "prose.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let styles: Vec<Json> = node
                .children
                .iter()
                .filter(|child| child.kind == "prose.style")
                .map(|style| {
                    let base = session
                        .document()
                        .relations
                        .iter()
                        .find(|relation| relation.kind == "prose.based_on" && relation.from == style.id)
                        .map(|relation| {
                            let name = session.document().node(relation.to).map(|node| node.name.clone());
                            json!({ "id": relation.to, "name": name })
                        })
                        .unwrap_or(Json::Null);
                    let blocks: Vec<Json> = session
                        .document()
                        .relations
                        .iter()
                        .filter(|relation| relation.kind == "prose.styled_by" && relation.to == style.id)
                        .map(|relation| json!(relation.from))
                        .collect();
                    json!({
                        "id": style.id,
                        "name": style.name.clone(),
                        "kind": style.data.get("style_kind").cloned().unwrap_or(Json::Null),
                        "based_on": base,
                        "blocks": blocks,
                    })
                })
                .collect();
            let count = styles.len();
            Ok(Outcome::new(format!("the document holds {count} style(s)")).with_data(json!({
                "document": document,
                "styles": styles,
                "count": count,
            })))

        }
    }

    /// **Set** the style of a table: a named set of facts kept by the table.
    ///
    /// A style is a name and the facts it holds, and the table refers to
    /// its style by name. A style the table already has keeps its facts
    /// unless the command gives new ones; an empty name takes the table's
    /// style away.
    prose.table.style.set {
        area: "prose",
        layer: "prose",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The name of the style; an empty name takes the style away.
            name: Text,
            /// The facts of the style, as an object; not given, the style
            /// keeps the facts it had.
            facts: Option<Json>,
        },
        run: {
            let id = "prose.table.style.set".to_string();
            let table = self.table.0;
            crate::tables::the_table(session, &id, table)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                if let Some(node) = session.document_mut()?.node_mut(table)
                    && let Some(map) = node.data.as_object_mut()
                {
                    map.remove("table_style");
                }
                return Ok(Outcome::changed(format!("the table `{table}` has no style"))
                    .with_data(json!({ "table": table, "name": Json::Null, "facts": Json::Null })));
            }
            let facts = match &self.facts {
                Some(facts) => {
                    if !facts.is_object() {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "{facts} is not a set of facts: a style's facts are an object"
                            ),
                        });
                    }
                    facts.clone()
                }
                None => {
                    let node = crate::tables::the_table(session, &id, table)?;
                    let styles = table_styles_of(node);
                    styles.get(name.as_str()).cloned().unwrap_or_else(|| json!({}))
                }
            };
            if let Some(node) = session.document_mut()?.node_mut(table)
                && let Some(map) = node.data.as_object_mut()
            {
                let mut styles = map
                    .get("table_styles")
                    .and_then(|styles| styles.as_object())
                    .cloned()
                    .unwrap_or_default();
                styles.insert(name.clone(), facts.clone());
                map.insert("table_styles".to_string(), Json::Object(styles));
                map.insert("table_style".to_string(), json!(name));
            }
            Ok(Outcome::changed(format!("the table `{table}` is in the style `{name}`"))
                .with_data(json!({ "table": table, "name": name, "facts": facts })))

        }
    }

    /// **Set** a cell's style: a named set of facts the table holds.
    ///
    /// A style the table does not have is refused by name, and an empty
    /// name takes the cell's style away.
    prose.table.cell.style.set {
        area: "prose",
        layer: "prose",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The table.
            table: NodeRef,
            /// The row the cell is in, counting from nothing.
            row: Number,
            /// The column the cell is in, counting from nothing.
            column: Number,
            /// The name of the style; an empty name takes the cell's style
            /// away.
            name: Text,
        },
        run: {
            let id = "prose.table.cell.style.set".to_string();
            let table = self.table.0;
            let row = crate::tables::index_of(&id, self.row, "row")?;
            let column = crate::tables::index_of(&id, self.column, "column")?;
            crate::tables::the_cell(session, &id, table, row, column)?;
            let name = self.name.0.trim().to_string();
            let node = crate::tables::the_table(session, &id, table)?;
            let shapes = crate::cellshapes::shapes_of(node);
            if name.is_empty() {
                let shapes = crate::cellshapes::with_style(&shapes, row, column, None);
                crate::cellshapes::write_shapes(session, &id, table, &shapes)?;
                return Ok(Outcome::changed(format!(
                    "the cell {row},{column} of the table `{table}` has no style"
                ))
                .with_data(json!({ "table": table, "row": row, "column": column, "style": Json::Null })));
            }
            let styles = table_styles_of(node);
            if !styles.as_object().is_some_and(|styles| styles.contains_key(&name)) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the table `{table}` has no style `{name}`"),
                });
            }
            let facts = styles.get(&name).cloned().unwrap_or_else(|| json!({}));
            let shapes = crate::cellshapes::with_style(&shapes, row, column, Some(name.clone()));
            crate::cellshapes::write_shapes(session, &id, table, &shapes)?;
            Ok(Outcome::changed(format!(
                "the cell {row},{column} of the table `{table}` is in the style `{name}`"
            ))
            .with_data(json!({
                "table": table,
                "row": row,
                "column": column,
                "style": name,
                "facts": facts,
            })))

        }
    }
}

/// The **named styles** a table holds: each a name and its set of facts.
pub fn table_styles_of(table: &Node) -> Json {
    table
        .data
        .get("table_styles")
        .cloned()
        .filter(|styles| styles.is_object())
        .unwrap_or_else(|| Json::Object(craftkit_sdk::serde_json::Map::new()))
}

/// The **style** of a table, as it is reported: its name and the facts it
/// holds, or none.
pub fn table_style_json(table: &Node) -> Json {
    let Some(name) = table.data.get("table_style").and_then(|name| name.as_str()) else {
        return Json::Null;
    };
    let facts = table_styles_of(table).get(name).cloned().unwrap_or_else(|| json!({}));
    json!({ "name": name, "facts": facts })
}

/// The **styles of the cells** of a table, as they are reported: the cells
/// that have a style, in row and column order.
pub fn cell_styles_of(table: &Node) -> Json {
    let shapes = crate::cellshapes::shapes_of(table);
    let mut cells: Vec<Json> = shapes
        .iter()
        .filter_map(|shape| {
            let style = shape.get("style").and_then(|style| style.as_str())?;
            Some(json!({
                "row": shape.get("row").cloned().unwrap_or(Json::from(0u64)),
                "column": shape.get("column").cloned().unwrap_or(Json::from(0u64)),
                "style": style,
            }))
        })
        .collect();
    cells.sort_by_key(|cell| {
        (
            cell.get("row").and_then(|row| row.as_u64()).unwrap_or(0),
            cell.get("column").and_then(|column| column.as_u64()).unwrap_or(0),
        )
    });
    json!(cells)
}
