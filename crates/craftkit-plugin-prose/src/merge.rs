//! The **workflow** of a mail merge.
//!
//! A merge is a **workflow**, and it has three steps:
//!
//! 1. The **recipients** are chosen: the rows of the data source, and
//!    the names of the columns they hold.
//! 2. The **rules** are written: which of the rows merge, and in what
//!    order they merge.
//! 3. The merge is **run**, and it is finished into a **written
//!    document**: a new document holding the blocks of the source, with
//!    the merge fields filled in, once for every row the rules chose.
//!
//! # The rules
//!
//! - The recipients are a fact of the **document**, and the rules are a
//!   fact of the **document**: a merge belongs to the document it
//!   merges.
//! - The **rows** are the rows of the data source. A row is a list of
//!   values, and the **fields** name the columns; or a row is an
//!   object, and the fields are the names of its keys.
//! - A **rule** is a **field**, an **operation** and a **value**: the
//!   row merges when the rule holds of it. The operations are the
//!   tree's own: `equal`, `not_equal`, `less`, `greater`,
//!   `less_or_equal`, `greater_or_equal`, `blank`, `not_blank`,
//!   `contains` and `not_contains`.
//! - The rules of a record are joined by **and** unless a rule says
//!   **or**.
//! - The **sort** says the order the rows merge in: a list of fields,
//!   and whether each of them is descending.
//! - A rule or a sort on a **field that is not there** is refused: an
//!   unknown name is refused.
//! - A merge with **no recipients** is refused: there is nothing to
//!   merge.
//! - The **written document** holds the blocks of the source once for
//!   every row the rules chose, in the order the sort names. A block
//!   that has **no merge field** is copied as it is, with its runs; a
//!   block that **has** one is written with its text filled in.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Session};

/// The **most** rows a data source may hold.
pub const MAX_MERGE_ROWS: usize = 10_000;

/// The **operations** a rule may have: the tree's own.
pub const MERGE_OPS: [&str; 10] = [
    "equal",
    "not_equal",
    "less",
    "greater",
    "less_or_equal",
    "greater_or_equal",
    "blank",
    "not_blank",
    "contains",
    "not_contains",
];

/// The **recipients** of a merge, as they are kept.
pub fn recipients_of(node: &Node) -> Option<Json> {
    node.data.get("merge_recipients").cloned()
}

/// The **rules** of a merge, as they are kept.
pub fn rules_of(node: &Node) -> Option<Json> {
    node.data.get("merge_rules").cloned()
}

/// The **fields** of the recipients, as they are named.
fn fields_of(recipients: &Json) -> Vec<String> {
    recipients
        .get("fields")
        .and_then(|fields| fields.as_array())
        .map(|fields| fields.iter().filter_map(|field| field.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The **rows** of the recipients, as they are kept.
fn rows_of(recipients: &Json) -> Vec<Vec<Json>> {
    recipients
        .get("rows")
        .and_then(|rows| rows.as_array())
        .map(|rows| {
            rows.iter().map(|row| row.as_array().cloned().unwrap_or_default()).collect::<Vec<Vec<Json>>>()
        })
        .unwrap_or_default()
}

/// The **document** a merge belongs to.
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

/// The **operation** a name says, if it is one of the tree's.
fn op_of(name: &str, id: &str) -> Result<&'static str, EngineError> {
    let wanted = name.trim().to_ascii_lowercase().replace(' ', "_");
    MERGE_OPS.iter().find(|op| **op == wanted.as_str()).copied().ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!("there is no operation `{name}`: the operations are {}", MERGE_OPS.join(", ")),
    })
}

/// Whether a **rule** holds of a row.
fn holds(row: &[Json], fields: &[String], field: &str, op: &str, value: &Json) -> bool {
    let Some(index) = fields.iter().position(|held| held.eq_ignore_ascii_case(field)) else {
        return false;
    };
    let held = row.get(index).cloned().unwrap_or(Json::Null);
    let text = held.as_str().map(str::to_string);
    let number = held.as_f64();
    let wanted_text = value.as_str().map(str::to_string);
    let wanted_number = value.as_f64();
    match op {
        "blank" => held.is_null() || text.as_deref().map(str::is_empty).unwrap_or(false),
        "not_blank" => !(held.is_null() || text.as_deref().map(str::is_empty).unwrap_or(false)),
        "equal" => equal(&held, value),
        "not_equal" => !equal(&held, value),
        "contains" => match (&text, &wanted_text) {
            (Some(text), Some(wanted)) => text.to_lowercase().contains(&wanted.to_lowercase()),
            _ => false,
        },
        "not_contains" => match (&text, &wanted_text) {
            (Some(text), Some(wanted)) => !text.to_lowercase().contains(&wanted.to_lowercase()),
            _ => true,
        },
        "less" | "greater" | "less_or_equal" | "greater_or_equal" => {
            let (Some(left), Some(right)) = (number, wanted_number) else {
                return false;
            };
            match op {
                "less" => left < right,
                "greater" => left > right,
                "less_or_equal" => left <= right,
                _ => left >= right,
            }
        }
        _ => false,
    }
}

/// Whether a row **equals** a value.
fn equal(held: &Json, wanted: &Json) -> bool {
    if let (Some(left), Some(right)) = (held.as_f64(), wanted.as_f64()) {
        return left == right;
    }
    held.as_str().map(str::to_string) == wanted.as_str().map(str::to_string)
}

/// The **rows** the rules choose, in the order the sort names.
fn chosen(recipients: &Json, rules: &Json) -> Vec<usize> {
    let fields = fields_of(recipients);
    let rows = rows_of(recipients);
    let empty: Vec<Json> = Vec::new();
    let list = rules.get("rules").and_then(|rules| rules.as_array()).unwrap_or(&empty);
    let sort = rules.get("sort").and_then(|sort| sort.as_array()).unwrap_or(&empty);

    let mut kept: Vec<usize> = (0..rows.len())
        .filter(|index| {
            let row = &rows[*index];
            // The rules of a record are joined by **and** unless a rule
            // says **or**.
            let mut holds_all = true;
            let mut holds_any = false;
            for (number, rule) in list.iter().enumerate() {
                let field = rule.get("field").and_then(|field| field.as_str()).unwrap_or_default();
                let op = rule.get("op").and_then(|op| op.as_str()).unwrap_or_default();
                let value = rule.get("value").cloned().unwrap_or(Json::Null);
                let holds = holds_row(row, &fields, field, op, &value);
                if number == 0 {
                    holds_all = holds;
                    holds_any = holds;
                    continue;
                }
                let join = rule.get("join").and_then(|join| join.as_str()).unwrap_or("and");
                if join == "or" {
                    holds_any = holds_any || holds;
                } else {
                    holds_all = holds_all && holds;
                }
            }
            if list.is_empty() {
                true
            } else if list
                .iter()
                .any(|rule| rule.get("join").and_then(|join| join.as_str()).unwrap_or("and") == "or")
            {
                holds_any
            } else {
                holds_all
            }
        })
        .collect();

    // The **sort**: the order the rows merge in.
    if !sort.is_empty() {
        kept.sort_by(|left, right| {
            for rule in sort {
                let field = rule.get("field").and_then(|field| field.as_str()).unwrap_or_default();
                let descending = rule.get("descending").and_then(|down| down.as_bool()).unwrap_or(false);
                let Some(index) = fields.iter().position(|held| held.eq_ignore_ascii_case(field)) else {
                    continue;
                };
                let one = rows[*left].get(index).cloned().unwrap_or(Json::Null);
                let other = rows[*right].get(index).cloned().unwrap_or(Json::Null);
                let ordering = compare(&one, &other);
                if ordering != std::cmp::Ordering::Equal {
                    return if descending { ordering.reverse() } else { ordering };
                }
            }
            std::cmp::Ordering::Equal
        });
    }
    kept
}

/// Whether a **rule** holds of a row, by its names.
fn holds_row(row: &[Json], fields: &[String], field: &str, op: &str, value: &Json) -> bool {
    holds(row, fields, field, op, value)
}

/// The order of two values: numbers by their number, texts by their
/// text, and a value that is nothing before a value that is
/// something.
fn compare(one: &Json, other: &Json) -> std::cmp::Ordering {
    match (one.as_f64(), other.as_f64()) {
        (Some(left), Some(right)) => left.total_cmp(&right),
        _ => {
            let left = one.as_str().unwrap_or_default().to_lowercase();
            let right = other.as_str().unwrap_or_default().to_lowercase();
            left.cmp(&right)
        }
    }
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

commands! {
    /// **Choose** the **recipients** of a merge.
    ///
    /// The rows are the rows of the data source. A row is a list of
    /// values, and the **fields** name the columns; or a row is an
    /// object, and the fields are the names of its keys.
    ///
    /// The recipients of a merge are a fact of the document, and
    /// choosing them again replaces them.
    prose.merge.recipients {
        area: "prose",
        layer: "prose",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The names of the columns of the data source.
            fields: Option<Json>,
            /// The rows of the data source.
            rows: Json,
        },
        run: {
            let id = "prose.merge.recipients".to_string();
            let document = self.document.0;
            the_document(session, &id, document)?;
            let Some(rows) = self.rows.as_array() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the rows of the data source are a list".to_string(),
                });
            };
            if rows.len() > MAX_MERGE_ROWS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a data source holds at most {MAX_MERGE_ROWS} rows"),
                });
            }
            // The **fields**: the names of the columns, given or worked
            // out from the rows.
            let given: Option<Vec<String>> = match &self.fields {
                Some(fields) => {
                    let Some(list) = fields.as_array() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the names of the columns are a list".to_string(),
                        });
                    };
                    let mut names: Vec<String> = Vec::new();
                    for field in list {
                        let Some(name) = field.as_str() else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "the name of a column is a name".to_string(),
                            });
                        };
                        let name = name.trim().to_string();
                        if name.is_empty() {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "a column has a name".to_string(),
                            });
                        }
                        if names.iter().any(|held| held.eq_ignore_ascii_case(&name)) {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!("the column `{name}` is named twice"),
                            });
                        }
                        names.push(name);
                    }
                    Some(names)
                }
                None => None,
            };
            let mut names: Vec<String> = given.clone().unwrap_or_default();
            let mut records: Vec<Vec<Json>> = Vec::with_capacity(rows.len());
            for row in rows {
                match row {
                    Json::Array(values) => {
                        if given.is_some() && values.len() != names.len() {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!(
                                    "a row holds {} value(s) and there are {} column(s)",
                                    values.len(),
                                    names.len()
                                ),
                            });
                        }
                        records.push(values.clone());
                    }
                    Json::Object(map) => {
                        if given.is_some() {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "a row is a list of values or an object of them, and not both".to_string(),
                            });
                        }
                        for key in map.keys() {
                            if !names.iter().any(|held| held == key) {
                                names.push(key.clone());
                            }
                        }
                        let values = names
                            .iter()
                            .map(|name| map.get(name).cloned().unwrap_or(Json::Null))
                            .collect::<Vec<Json>>();
                        records.push(values);
                    }
                    _ => {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a row of a data source is a list of values or an object of them"
                                .to_string(),
                        });
                    }
                }
            }
            if names.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the data source has no columns".to_string(),
                });
            }
            let recipients = json!({ "fields": names, "rows": records });
            let Some(node) = session.document_mut()?.node_mut(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            node.data["merge_recipients"] = recipients.clone();
            Ok(Outcome::changed(format!("the document `{document}` has {} recipient(s)", records.len()))
                .with_data(json!({ "document": document, "recipients": recipients })))

        }
    }

    /// **Read** the **recipients** of a merge.
    ///
    /// The recipients are read back as they were written: the names of
    /// the columns and the rows of the data source.
    prose.merge.recipients.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The document.
            document: NodeRef,
        },
        run: {
            let id = "prose.merge.recipients.read".to_string();
            let document = self.document.0;
            let node = the_document(session, &id, document)?;
            let recipients = recipients_of(&node).unwrap_or_else(|| json!({ "fields": [], "rows": [] }));
            let count = rows_of(&recipients).len();
            Ok(Outcome::new(format!("the document `{document}` has {count} recipient(s)"))
                .with_data(json!({ "document": document, "recipients": recipients })))

        }
    }

    /// **Write** the **rules** of a merge.
    ///
    /// A rule is a **field**, an **operation** and a **value**: the row
    /// merges when the rule holds of it. The rules of a record are
    /// joined by **and** unless a rule says **or**. The **sort** says
    /// the order the rows merge in.
    ///
    /// A rule or a sort on a field that is not there is refused.
    prose.merge.rules {
        area: "prose",
        layer: "prose",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The rules: `[{"field": "…", "op": "…", "value": …, "join": "and"}]`.
            rules: Option<Json>,
            /// The sort: `[{"field": "…", "descending": false}]`.
            sort: Option<Json>,
        },
        run: {
            let id = "prose.merge.rules".to_string();
            let document = self.document.0;
            let node = the_document(session, &id, document)?;
            let recipients = recipients_of(&node).unwrap_or_else(|| json!({ "fields": [], "rows": [] }));
            let fields = fields_of(&recipients);
            // The **rules**.
            let mut rules: Vec<Json> = Vec::new();
            if let Some(given) = &self.rules {
                let Some(list) = given.as_array() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the rules are a list".to_string(),
                    });
                };
                for rule in list {
                    let Some(map) = rule.as_object() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a rule is a field, an operation and a value".to_string(),
                        });
                    };
                    let field = map.get("field").and_then(|field| field.as_str()).unwrap_or_default().trim().to_string();
                    if field.is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a rule has a field".to_string(),
                        });
                    }
                    if !fields.iter().any(|held| held.eq_ignore_ascii_case(&field)) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("there is no field `{field}` among the recipients"),
                        });
                    }
                    let op = op_of(map.get("op").and_then(|op| op.as_str()).unwrap_or_default(), &id)?;
                    let join = match map.get("join").and_then(|join| join.as_str()) {
                        Some(join) if join.eq_ignore_ascii_case("or") => "or",
                        Some(join) if join.eq_ignore_ascii_case("and") => "and",
                        Some(join) => {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!("the join `{join}` is not `and` and not `or`"),
                            });
                        }
                        None => "and",
                    };
                    rules.push(json!({
                        "field": field,
                        "op": op,
                        "value": map.get("value").cloned().unwrap_or(Json::Null),
                        "join": join,
                    }));
                }
            }
            // The **sort**.
            let mut sort: Vec<Json> = Vec::new();
            if let Some(given) = &self.sort {
                let Some(list) = given.as_array() else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: "the sort is a list".to_string(),
                    });
                };
                for rule in list {
                    let Some(map) = rule.as_object() else {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a sort is a field and whether it descends".to_string(),
                        });
                    };
                    let field = map.get("field").and_then(|field| field.as_str()).unwrap_or_default().trim().to_string();
                    if field.is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a sort has a field".to_string(),
                        });
                    }
                    if !fields.iter().any(|held| held.eq_ignore_ascii_case(&field)) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("there is no field `{field}` among the recipients"),
                        });
                    }
                    let descending = map.get("descending").and_then(|down| down.as_bool()).unwrap_or(false);
                    sort.push(json!({ "field": field, "descending": descending }));
                }
            }
            let rules = json!({ "rules": rules, "sort": sort });
            let Some(node) = session.document_mut()?.node_mut(document) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            node.data["merge_rules"] = rules.clone();
            Ok(Outcome::changed(format!("the document `{document}` has the rules of its merge"))
                .with_data(json!({ "document": document, "rules": rules })))

        }
    }

    /// **Read** the **rules** of a merge.
    ///
    /// The rules are read back as they were written: the rules that say
    /// which rows merge, and the sort that says the order they merge
    /// in.
    prose.merge.rules.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The document.
            document: NodeRef,
        },
        run: {
            let id = "prose.merge.rules.read".to_string();
            let document = self.document.0;
            let node = the_document(session, &id, document)?;
            let rules = rules_of(&node).unwrap_or_else(|| json!({ "rules": [], "sort": [] }));
            Ok(Outcome::new(format!("the document `{document}` has the rules of its merge"))
                .with_data(json!({ "document": document, "rules": rules })))

        }
    }

    /// **Run** the merge, and finish it into a **written document**.
    ///
    /// The written document holds the blocks of the source once for
    /// every row the rules chose, in the order the sort names. A block
    /// that has no merge field is copied as it is; a block that has one
    /// is written with its text filled in.
    prose.merge.run {
        area: "prose",
        layer: "prose",
        icon: "play",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
        },
        run: {
            let id = "prose.merge.run".to_string();
            let document = self.document.0;
            let node = the_document(session, &id, document)?;
            let Some(recipients) = recipients_of(&node) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the document `{document}` has no recipients to merge"),
                });
            };
            let fields = fields_of(&recipients);
            let rows = rows_of(&recipients);
            let rules = rules_of(&node).unwrap_or_else(|| json!({ "rules": [], "sort": [] }));
            let chosen = chosen(&recipients, &rules);
            // The **written document**.
            let name = format!("the merge of {}", node.name);
            let written = crate::add_document(session, &name, &id)?;
            let blocks = blocks_of(&node);
            for index in &chosen {
                let row = rows.get(*index).cloned().unwrap_or_default();
                for block in &blocks {
                    match block.kind.as_str() {
                        "prose.block.paragraph" => {
                            let fields_in = crate::fields::fields_of(block);
                            let data = if fields_in.is_empty() {
                                block.data.clone()
                            } else {
                                json!({
                                    "text": crate::mailmerge::merged_text(block, &fields, &row),
                                    "runs": [],
                                })
                            };
                            crate::add_block_to(session, written, "prose.block.paragraph", data, &id)?;
                        }
                        "prose.block.table" => {
                            let rows = block.data.get("rows").cloned().unwrap_or_else(|| json!([]));
                            crate::add_block_to(session, written, "prose.block.table", json!({ "text": "", "runs": [], "rows": rows }), &id)?;
                        }
                        _ => {}
                    }
                }
            }
            Ok(Outcome::changed(format!("the merge of the document `{document}` is written"))
                .with_data(json!({
                    "document": document,
                    "written": written,
                    "records": chosen,
                    "count": chosen.len(),
                })))

        }
    }
}
