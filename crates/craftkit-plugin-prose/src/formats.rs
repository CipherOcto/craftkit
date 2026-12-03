//! The **office formats**: a document read from a file, and written to
//! one, through **one door**.
//!
//! The **readers and the writers** are the tree's own shared library
//! (`craftkit-word`, §1354): the package, the XML and the model are
//! theirs, and this module is the **door** — the one place where a
//! file of an office format becomes a document of the tree, and the one
//! place where a document of the tree becomes a file.
//!
//! # The rules
//!
//! - The **format** is named, or it is taken from what the path ends
//!   with. A format the library does not hold is **refused by name**.
//! - A file is read within a **bound**, and the bound is the tree's
//!   own: the file's own length is checked before it is read.
//! - A document that is read is a **new document** of the tree: the
//!   paragraphs and the tables of the file become the blocks of a
//!   document, and the runs of a paragraph become the runs of a block.
//! - A document that is written is the document of the tree: its
//!   blocks, its paragraphs and its tables, and nothing else.
//! - The **answers** of the two doors are the tree's own: what was
//!   read, and what was written.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Session, Text};

use craftkit_word::{
    Align as WordAlign, Block as WordBlock, Cell as WordCell, Document as WordDocument, Format,
    Paragraph as WordParagraph, Run as WordRun, Table as WordTable, Word,
};

/// The **most** a document file may hold, in bytes.
pub const MAX_DOCUMENT_FILE: u64 = 64 * 1024 * 1024;

/// The **format** a caller names, or the one the path says.
fn format_of(name: Option<&str>, path: &std::path::Path, id: &str) -> Result<Format, EngineError> {
    match name {
        Some(name) => craftkit_word::format_of(name)
            .map_err(|why| EngineError::Failed { id: id.to_string(), message: why.to_string() }),
        None => Format::of_path(path).ok_or_else(|| EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "the format of `{}` is not known: name it, or end the path with one of {}",
                path.display(),
                Format::all().iter().map(|format| format.name()).collect::<Vec<&str>>().join(", ")
            ),
        }),
    }
}

/// The **document** a command is about, and its node.
fn the_document(session: &Session, id: &str, document: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(document) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no document `{document}`"),
        });
    };
    if node.kind != "prose.document" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{document}` is a `{}` and not a document", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **blocks** of a document, in order.
fn blocks_of(document: &Node) -> Vec<Node> {
    document
        .children
        .iter()
        .filter(|child| child.kind.starts_with("prose.block."))
        .map(|child| child.as_ref().clone())
        .collect()
}

/// The **paragraph** of the tree, as the **model** holds it.
fn paragraph_to_model(node: &Node) -> WordParagraph {
    let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default();
    let characters: Vec<char> = text.chars().collect();
    let runs = node.data.get("runs").and_then(|runs| runs.as_array());
    let mut out: Vec<WordRun> = Vec::new();
    match runs {
        Some(runs) if !runs.is_empty() => {
            let mut at = 0usize;
            for run in runs {
                let len = run.get("len").and_then(|len| len.as_u64()).unwrap_or(0) as usize;
                let end = (at + len).min(characters.len());
                let slice: String = characters[at.min(characters.len())..end].iter().collect();
                out.push(WordRun {
                    text: slice,
                    bold: run.get("bold").and_then(|bold| bold.as_bool()).unwrap_or(false),
                    italic: run.get("italic").and_then(|italic| italic.as_bool()).unwrap_or(false),
                });
                at = end;
            }
        }
        _ => out.push(WordRun { text: text.to_string(), bold: false, italic: false }),
    }
    let align = node.data.get("align").and_then(|align| align.as_str()).and_then(WordAlign::of_name);
    WordParagraph { runs: out, align }
}

/// The **model's paragraph**, as the tree holds it.
fn paragraph_to_tree(paragraph: &WordParagraph) -> Json {
    let text: String = paragraph.runs.iter().map(|run| run.text.as_str()).collect();
    let mut runs: Vec<Json> = Vec::new();
    for run in &paragraph.runs {
        let len = run.text.chars().count();
        let mut map = craftkit_sdk::serde_json::Map::new();
        map.insert("len".to_string(), Json::from(len));
        if run.bold {
            map.insert("bold".to_string(), Json::Bool(true));
        }
        if run.italic {
            map.insert("italic".to_string(), Json::Bool(true));
        }
        runs.push(Json::Object(map));
    }
    json!({ "text": text, "runs": runs })
}

/// The **table** of the tree, as the **model** holds it.
fn table_to_model(node: &Node) -> WordTable {
    let rows = node.data.get("rows").and_then(|rows| rows.as_array());
    let mut out: Vec<Vec<WordCell>> = Vec::new();
    if let Some(rows) = rows {
        for row in rows {
            let mut cells: Vec<WordCell> = Vec::new();
            if let Some(values) = row.as_array() {
                for value in values {
                    let text = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
                    cells.push(WordCell {
                        blocks: vec![WordBlock::Paragraph(WordParagraph {
                            runs: vec![WordRun { text, bold: false, italic: false }],
                            align: None,
                        })],
                    });
                }
            }
            out.push(cells);
        }
    }
    WordTable { rows: out }
}

/// The **model's table**, as the tree holds it.
fn table_to_tree(table: &WordTable) -> Json {
    let rows: Vec<Json> = table
        .rows
        .iter()
        .map(|row| {
            Json::Array(
                row.iter()
                    .map(|cell| {
                        let text: String = cell
                            .blocks
                            .iter()
                            .map(|block| match block {
                                WordBlock::Paragraph(paragraph) => {
                                    paragraph.runs.iter().map(|run| run.text.as_str()).collect::<String>()
                                }
                                WordBlock::Table(_) => String::new(),
                            })
                            .collect::<Vec<String>>()
                            .join(" ");
                        Json::String(text)
                    })
                    .collect(),
            )
        })
        .collect();
    json!(rows)
}

commands! {
    /// **Read** a document of an office **format** from a file.
    ///
    /// The file is read within a bound, and the document it holds
    /// becomes a **new document** of the tree: its paragraphs and its
    /// tables become blocks, and the runs of a paragraph become the runs
    /// of a block.
    prose.document.read {
        area: "prose",
        layer: "prose",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// Where the file is.
            path: Text,
            /// The format of the file: `docx`, `markdown` or `text`.
            ///
            /// Without it the format is taken from what the path ends
            /// with.
            format: Option<Text>,
            /// What to call the document that is read.
            ///
            /// Without it the name of the file is the name.
            name: Option<Text>,
        },
        run: {
            let id = "prose.document.read".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a file has a path".to_string(),
                });
            }
            let file = std::path::Path::new(&path);
            let format = format_of(self.format.as_ref().map(|format| format.0.as_str()), file, &id)?;
            let bytes = craftkit_sdk::files::read_bounded(file, MAX_DOCUMENT_FILE).map_err(|why| {
                EngineError::Failed { id: id.clone(), message: why }
            })?;
            let document = Word::read(&bytes, format).map_err(|why| EngineError::Failed {
                id: id.clone(),
                message: why.to_string(),
            })?;
            // The **document** that is read: a new document of the tree.
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| "the document".to_string()),
            };
            let written = crate::add_document(session, &name, &id)?;
            let mut blocks = 0usize;
            for block in &document.blocks {
                match block {
                    WordBlock::Paragraph(paragraph) => {
                        crate::add_block_to(session, written, "prose.block.paragraph", paragraph_to_tree(paragraph), &id)?;
                        blocks += 1;
                    }
                    WordBlock::Table(table) => {
                        crate::add_block_to(session, written, "prose.block.table", table_to_tree(table), &id)?;
                        blocks += 1;
                    }
                }
            }
            Ok(Outcome::changed(format!("the document `{written}` is read from `{path}`")).with_data(json!({
                "document": written,
                "path": path,
                "format": format.name(),
                "blocks": blocks,
            })))

        }
    }

    /// **Write** a document of the tree to a file of an office
    /// **format**.
    ///
    /// The document's blocks, its paragraphs and its tables are what is
    /// written, and nothing else.
    prose.document.write {
        area: "prose",
        layer: "prose",
        icon: "file",
        params: {
            /// The document.
            document: NodeRef,
            /// Where to write the file.
            path: Text,
            /// The format of the file: `docx`, `markdown` or `text`.
            ///
            /// Without it the format is taken from what the path ends
            /// with.
            format: Option<Text>,
        },
        run: {
            let id = "prose.document.write".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a file has a path".to_string(),
                });
            }
            let file = std::path::Path::new(&path);
            let format = format_of(self.format.as_ref().map(|format| format.0.as_str()), file, &id)?;
            let node = the_document(session, &id, self.document.0)?;
            // The **model**: the document of the tree, as the model holds
            // it.
            let mut blocks: Vec<WordBlock> = Vec::new();
            for block in blocks_of(&node) {
                match block.kind.as_str() {
                    "prose.block.paragraph" => blocks.push(WordBlock::Paragraph(paragraph_to_model(&block))),
                    "prose.block.table" => blocks.push(WordBlock::Table(table_to_model(&block))),
                    _ => {}
                }
            }
            let document = WordDocument { blocks };
            let bytes = Word::write(&document, format).map_err(|why| EngineError::Failed {
                id: id.clone(),
                message: why.to_string(),
            })?;
            std::fs::write(file, &bytes).map_err(|why| EngineError::Failed {
                id: id.clone(),
                message: format!("`{path}` could not be written: {why}"),
            })?;
            Ok(Outcome::new(format!("the document `{}` is written to `{path}`", node.id)).with_data(json!({
                "document": node.id,
                "path": path,
                "format": format.name(),
                "bytes": bytes.len(),
                "blocks": document.blocks.len(),
            })))

        }
    }
}
