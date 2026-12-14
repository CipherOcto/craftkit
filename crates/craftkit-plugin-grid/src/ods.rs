//! The **OpenDocument workbook**: the office spreadsheet, read into the
//! tree's sheets.
//!
//! The **reader** of the file is the tree's own shared one — the
//! library that reads the office documents — and this module is the
//! battery's own **command** over it: the file becomes a workbook of
//! the tree, with a sheet for each sheet the file holds.
//!
//! What is **not** read is said: the **formulas** themselves — the
//! tree's formula language is its own, and a formula of another one is
//! not a formula here — and the **number formats**.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

use crate::formula::{CellRef, Value};

/// The most bytes of an OpenDocument workbook that are read.
const MAX_ODS_BYTES: u64 = 512 * 1024 * 1024;

commands! {
    /// **Read** an **OpenDocument workbook**: the office spreadsheet,
    /// with its sheets and their values.
    ///
    /// The file is a **package** of XML parts, and the values of the
    /// sheets are read from the one that holds them. The **formulas**
    /// of the file are not read — the tree's formula language is its
    /// own — and a formula keeps the **value** the file saved for it.
    ///
    /// A file that is not an OpenDocument workbook is refused by name.
    grid.import.ods {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The file to read.
            path: Text,
            /// What to call the workbook. Without it, the name of the
            /// file.
            name: Option<Text>,
        },
        run: {
            let id = "grid.import.ods".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed { id: id.clone(), message: "a file has a path".to_string() });
            }
            // The **bytes** are bounded before the file is read.
            let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), MAX_ODS_BYTES)
                .map_err(|message| {
                    EngineError::Failed { id: id.clone(), message: format!("the file cannot be read: {message}") }
                })?;
            let workbook = craftkit_ods::read(&bytes).map_err(|error| {
                // A file that is **not a package** is not a workbook,
                // and the refusal says so by name.
                let message = match error {
                    craftkit_ods::Error::Package(detail) => {
                        format!("the file is not an OpenDocument workbook: {detail}")
                    }
                    other => other.to_string(),
                };
                EngineError::Failed { id: id.clone(), message }
            })?;
            if workbook.sheets.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the file holds no sheet".to_string(),
                });
            }
            // The **name** of the workbook: the name of the file, unless
            // the caller names it.
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => std::path::Path::new(&path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "the workbook".to_string()),
            };
            if let Some(reason) = crate::sheetnames::why_not(&name, None) {
                return Err(EngineError::Failed { id: id.clone(), message: reason });
            }
            let workbook_id = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                "grid.workbook",
                None,
                json!({
                    "date_system": crate::dates::System::Y1900.name(),
                    "custom_lists": Vec::<String>::new(),
                    "styles": Vec::<String>::new(),
                    "properties": json!({}),
                    "theme": json!({}),
                    "calculation": json!({}),
                    "objects": "",
                    "protection": json!({ "structure": false }),
                }),
            );
            // The **sheets**: one for each sheet of the file, in the
            // order the file holds them.
            let mut filled = 0u64;
            for sheet in &workbook.sheets {
                if let Some(reason) = crate::sheetnames::why_not(&sheet.name, None) {
                    return Err(EngineError::Failed { id: id.clone(), message: reason });
                }
                let mut cells = craftkit_sdk::serde_json::Map::new();
                for cell in &sheet.cells {
                    let address = CellRef { col: cell.column, row: cell.row }.to_text();
                    let mut entry = craftkit_sdk::serde_json::Map::new();
                    entry.insert("value".to_string(), value_of(&cell.value).to_json());
                    cells.insert(address, craftkit_sdk::serde_json::Value::Object(entry));
                    filled += 1;
                }
                let data = json!({
                    "cells": craftkit_sdk::serde_json::Value::Object(cells),
                    "view": crate::view::SheetView::default().to_json(),
                    "zoom": 100,
                });
                session.document_mut()?.add_node_with_under(
                    Some(workbook_id),
                    sheet.name.clone(),
                    "grid.sheet",
                    None,
                    data,
                );
            }
            Ok(Outcome::changed(format!("the workbook `{name}` is read from {path}")).with_data(json!({
                "id": workbook_id,
                "name": name,
                "sheets": workbook.sheets.len(),
                "cells": filled,
                "unread_repeats": workbook.unread_repeats,
            })))

        }
    }
}

/// The **value of a cell** as the tree holds it.
///
/// A **date** and a **time** are held as the **text** the file gives
/// them: the tree counts its dates in days from a day, and the file
/// does not say which day it means.
fn value_of(value: &craftkit_ods::Value) -> Value {
    match value {
        craftkit_ods::Value::Empty => Value::Empty,
        craftkit_ods::Value::Number(number) => Value::Number(*number),
        craftkit_ods::Value::Text(text) => Value::Text(text.clone()),
        craftkit_ods::Value::Bool(flag) => Value::Bool(*flag),
        craftkit_ods::Value::Date(date) => Value::Text(date.clone()),
        craftkit_ods::Value::Time(time) => Value::Text(time.clone()),
    }
}
