//! The **views** of a sheet: the panes of it and the arrangements that
//! are saved.
//!
//! A **split** is the panes of a sheet: the rows above a cell and the
//! columns to its left, divided. It is not a **freeze**: a freeze holds
//! the panes still and a split lets them scroll, and the tree keeps them
//! apart. A cell that is the first one splits nothing, and a split of
//! no rows and no columns is no split.
//!
//! A **saved view** is an **arrangement** of a sheet under a name: the
//! view of the sheet and its zoom, kept so that they may be put back as
//! they were. The arrangement is **derived** from the sheet when it is
//! saved and **copied** into the document, so a sheet that changes after
//! the view was saved keeps the arrangement as it was saved.
//!
//! The tree's rules:
//!
//! - a **name** is not nothing, and a name that is already saved is
//!   refused: a view that replaced another one would say nothing about
//!   which is which;
//! - a saved view that is **not there** is refused by name;
//! - the arrangement of a sheet is the view of it and its zoom, and
//!   nothing else: the tree has no selection of its own.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Text};

use crate::view::{SheetView, view_of};

/// A **saved view**: an arrangement of a sheet under a name.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedView {
    /// The name of the view.
    pub name: String,
    /// The **view** of the sheet when it was saved: the gridlines, the
    /// headings, the zeros, the frozen panes, the split and the rest.
    pub view: SheetView,
    /// The **zoom** of the sheet when it was saved.
    pub zoom: Option<f64>,
}

impl SavedView {
    /// The saved view, as the sheet keeps it.
    fn to_json(&self) -> craftkit_sdk::serde_json::Value {
        json!({
            "name": self.name,
            "view": self.view.to_json(),
            "zoom": match self.zoom {
                Some(zoom) => json!(zoom),
                None => craftkit_sdk::serde_json::Value::Null,
            },
        })
    }

    /// The saved view, as the sheet keeps it.
    fn from_json(value: &craftkit_sdk::serde_json::Value) -> Option<SavedView> {
        let name = value.get("name")?.as_str()?.to_string();
        let view = value.get("view").map(SheetView::from_json).unwrap_or_default();
        let zoom = value.get("zoom").and_then(|zoom| zoom.as_f64());
        Some(SavedView { name, view, zoom })
    }
}

/// The **saved views** of a sheet, as they are kept.
pub fn saved_views_of(node: &Node) -> Vec<SavedView> {
    let Some(list) = node.data.get("views").and_then(|views| views.as_array()) else {
        return Vec::new();
    };
    list.iter().filter_map(SavedView::from_json).collect()
}

/// The **saved views** of a sheet, into the document.
fn saved_views_into(node: &mut Node, views: &[SavedView]) {
    node.data["views"] = json!(views.iter().map(|view| view.to_json()).collect::<Vec<_>>());
}

/// Whether a name may be **a view's name**, and if it may not, why.
fn why_not_name(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return Some("a view's name is not nothing".to_string());
    }
    None
}

/// The **zoom** of a sheet, as the sheet keeps it.
fn zoom_of(node: &Node) -> Option<f64> {
    node.data.get("zoom").and_then(|zoom| zoom.as_f64())
}

commands! {
    /// **Split** the panes of a sheet at a cell.
    ///
    /// The rows above the cell and the columns to its left are the panes
    /// of the split, and a cell that is the first one splits nothing: a
    /// split of no rows and no columns is no split.
    ///
    /// A split is not a **freeze**: a freeze holds the panes still and a
    /// split lets them scroll.
    grid.view.split {
        area: "grid",
        layer: "grid",
        icon: "split",
        mutates,
        undoable,
        params: {
            /// The sheet.
            sheet: NodeRef,
            /// The cell the panes split at: `B2` splits at the row above
            /// it and the column to its left.
            cell: Text,
        },
        run: {
            let id = "grid.view.split".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let cell = crate::cell_at(&self.cell.0, &id)?;
            let mut view = view_of(node);
            let split = if cell.row == 0 && cell.col == 0 { None } else { Some((cell.row, cell.col)) };
            view.split = split;
            let data = view.to_json();
            if let Some(node) = session.document_mut()?.node_mut(sheet) {
                node.data["view"] = data;
            }
            Ok(Outcome::changed(format!("the panes of the sheet `{sheet}` are split")).with_data(
                json!({ "sheet": sheet, "split": match split {
                    Some((rows, cols)) => json!([rows, cols]),
                    None => json!(null),
                } }),
            ))

        }
    }

    /// **Take** the **split** of a sheet away.
    ///
    /// A sheet with no split is one pane, and that is the tree's own.
    grid.view.split.delete {
        area: "grid",
        layer: "grid",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The sheet.
            sheet: NodeRef,
        },
        run: {
            let id = "grid.view.split.delete".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let mut view = view_of(node);
            view.split = None;
            let data = view.to_json();
            if let Some(node) = session.document_mut()?.node_mut(sheet) {
                node.data["view"] = data;
            }
            Ok(Outcome::changed(format!("the panes of the sheet `{sheet}` are not split"))
                .with_data(json!({ "sheet": sheet, "split": json!(null) })))

        }
    }

    /// **Save** the **arrangement** of a sheet under a name.
    ///
    /// The arrangement is the view of the sheet and its zoom, and it is
    /// kept as it is at the moment it is saved: a sheet that changes
    /// afterwards keeps the arrangement as it was saved.
    ///
    /// A name that is not there is refused, and a name that is already
    /// saved is refused too: a view that replaced another one would say
    /// nothing about which is which.
    grid.view.save {
        area: "grid",
        layer: "grid",
        icon: "save",
        mutates,
        undoable,
        params: {
            /// The sheet.
            sheet: NodeRef,
            /// The name of the view.
            name: Text,
        },
        run: {
            let id = "grid.view.save".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let name = self.name.0.trim().to_string();
            if let Some(why) = why_not_name(&name) {
                return Err(EngineError::Failed { id: id.clone(), message: why });
            }
            let mut views = saved_views_of(node);
            if views.iter().any(|view| view.name == name) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the sheet already has a view called `{name}`"),
                });
            }
            let saved = SavedView { name: name.clone(), view: view_of(node), zoom: zoom_of(node) };
            views.push(saved.clone());
            if let Some(node) = session.document_mut()?.node_mut(sheet) {
                saved_views_into(node, &views);
            }
            Ok(Outcome::changed(format!("the arrangement of the sheet `{sheet}` is saved as `{name}`"))
                .with_data(json!({ "sheet": sheet, "name": name, "view": saved.to_json() })))

        }
    }

    /// **Read** the **saved views** of a sheet.
    grid.view.list {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The sheet.
            sheet: NodeRef,
        },
        run: {
            let id = "grid.view.list".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let views = saved_views_of(node);
            Ok(Outcome::new(format!("the sheet holds {} saved views", views.len())).with_data(json!({
                "sheet": sheet,
                "views": views.iter().map(|view| view.to_json()).collect::<Vec<_>>(),
            })))

        }
    }

    /// **Put back** a **saved view** of a sheet.
    ///
    /// The view of the sheet and its zoom are the ones that were saved,
    /// and the sheet is as it was when the view was saved.
    grid.view.show {
        area: "grid",
        layer: "grid",
        icon: "view",
        mutates,
        undoable,
        params: {
            /// The sheet.
            sheet: NodeRef,
            /// The name of the view.
            name: Text,
        },
        run: {
            let id = "grid.view.show".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let name = self.name.0.trim().to_string();
            let views = saved_views_of(node);
            let Some(view) = views.iter().find(|view| view.name == name) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the sheet has no view called `{name}`"),
                });
            };
            let data = view.view.to_json();
            let zoom = view.zoom;
            if let Some(node) = session.document_mut()?.node_mut(sheet) {
                node.data["view"] = data;
                if let Some(zoom) = zoom {
                    node.data["zoom"] = json!(zoom);
                }
            }
            Ok(Outcome::changed(format!("the sheet `{sheet}` is as the view `{name}` says"))
                .with_data(json!({ "sheet": sheet, "name": name, "view": view.to_json() })))

        }
    }

    /// **Take** a **saved view** of a sheet away.
    grid.view.delete {
        area: "grid",
        layer: "grid",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The sheet.
            sheet: NodeRef,
            /// The name of the view.
            name: Text,
        },
        run: {
            let id = "grid.view.delete".to_string();
            let sheet = self.sheet.0;
            let Some(node) = session.document().node(sheet) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no sheet `{sheet}`"),
                });
            };
            if node.kind != "grid.sheet" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{sheet}` is a `{}` and not a sheet", node.kind),
                });
            }
            let name = self.name.0.trim().to_string();
            let mut views = saved_views_of(node);
            if !views.iter().any(|view| view.name == name) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the sheet has no view called `{name}`"),
                });
            }
            views.retain(|view| view.name != name);
            if let Some(node) = session.document_mut()?.node_mut(sheet) {
                saved_views_into(node, &views);
            }
            Ok(Outcome::changed(format!("the view `{name}` is taken away"))
                .with_data(json!({ "sheet": sheet, "name": name })))

        }
    }
}
