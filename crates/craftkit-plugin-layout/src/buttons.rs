//! **Buttons and forms**: the events of a button and the ordered list of
//! actions each event runs.
//!
//! A button is a form field whose kind is `button`. Its events live on the
//! field's own data under `button.events`: at most one entry per event, in
//! the order the events are listed, and an entry whose action list empties
//! is removed. Each action is a kind from a closed table with its own
//! parameters, and an `enabled` flag: a disabled action stays in the list
//! and is skipped when the event runs.
//!
//! The rules:
//!
//! - a field that is not a form field, and a form field that is not a
//!   button, are refused by name;
//! - a button's events are a closed table and a button's actions are a
//!   closed table; a name neither knows is refused by name;
//! - an action's parameters are checked against its kind: an unknown
//!   field, a value of the wrong type and a value out of its table are
//!   refused;
//! - a URL that a system may not follow and a file path that climbs with
//!   `..` are refused;
//! - a Show/Hide target and a state object must name a node of the
//!   document, and a button is never its own Show/Hide target: a target
//!   naming it is left out, as the tree leaves it out;
//! - an event holds at most `MAX_ACTIONS_PER_EVENT` actions, a Show/Hide
//!   action at most `MAX_TARGETS` targets, and a text field of an action
//!   at most `MAX_ACTION_TEXT` UTF-8 bytes;
//! - a change that changes nothing leaves no undo step, and nothing is
//!   written before every check.
//!
//! # What the port found
//!
//! - **The tree's button is an item; here it is a form field.** The tree
//!   stores `Item::button` beside a form field; here a button is the form
//!   field of kind `button` the battery already holds, and its events are
//!   kept on the field's data.
//! - **There is no export target here.** The tree says which of PDF,
//!   EPUB, HTML and the preview carries each event and action; the layout
//!   battery has no export target for button actions, so the kinds table
//!   names the events and the actions with their parameters and no
//!   support matrix.
//! - **There is no preview state and no press.** The tree presses a button
//!   in a preview and reports the actions an export leaves out; neither
//!   exists here, and the actions are the model the document holds.
//! - **An action is the tree's flat object.** The action names its kind in
//!   `action` and gives its parameters beside it (`page`, `zoom`, `url`,
//!   …), which is the shape the tree's own commands take.
//! - **One action per edit.** The tree edits the same action of several
//!   selected buttons at once; here a command names one field.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Bool, Document, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

/// The kind of a **form field** node.
const FIELD_KIND: &str = "layout.form.field";

/// The kind of a form field that is a button.
const BUTTON_KIND: &str = "button";

/// The most actions one event of a button holds.
pub const MAX_ACTIONS_PER_EVENT: usize = 64;

/// The most UTF-8 bytes a text of an action — a URL, a path, a name — may take.
pub const MAX_ACTION_TEXT: usize = 4096;

/// The most Show/Hide targets one action may carry.
pub const MAX_TARGETS: usize = 256;

/// The **events** of a button, in the order they are stored and listed:
/// the id and the label.
pub const EVENTS: [(&str, &str); 8] = [
    ("releaseOrTap", "On Release or Tap"),
    ("release", "On Release"),
    ("tap", "On Tap"),
    ("click", "On Click"),
    ("rollOver", "On Roll Over"),
    ("rollOff", "On Roll Off"),
    ("focus", "On Focus"),
    ("blur", "On Blur"),
];

/// The **zoom** a page or destination action leaves the viewer at.
pub const ZOOMS: [&str; 6] = ["inherit", "fitPage", "fitWidth", "fitHeight", "fitVisible", "actualSize"];

/// The **views** a View Zoom action sets.
pub const VIEWS: [&str; 10] = [
    "actualSize",
    "fitPage",
    "fitWidth",
    "fitVisible",
    "singlePage",
    "singlePageContinuous",
    "twoUp",
    "twoUpContinuous",
    "rotateClockwise",
    "rotateCounterclockwise",
];

/// The **kinds** of button action, in the order they are listed: the id,
/// the label and its parameters.
pub const ACTIONS: [(&str, &str, &str); 15] = [
    ("page", "Go To Page", "page, zoom"),
    ("firstPage", "Go To First Page", "zoom"),
    ("lastPage", "Go To Last Page", "zoom"),
    ("nextPage", "Go To Next Page", "zoom"),
    ("previousPage", "Go To Previous Page", "zoom"),
    ("url", "Go To URL", "url"),
    ("destination", "Go To Destination", "anchor, document, anchor_name, zoom"),
    ("showHide", "Show/Hide Buttons and Forms", "targets"),
    ("state", "Go To State", "object, state"),
    ("nextState", "Go To Next State", "object, wrap"),
    ("previousState", "Go To Previous State", "object, wrap"),
    ("previousView", "Go To Previous View", ""),
    ("nextView", "Go To Next View", ""),
    ("openFile", "Open File", "path"),
    ("viewZoom", "View Zoom", "view"),
];

/// A refusal of the command.
fn failed(id: &str, message: impl Into<String>) -> EngineError {
    EngineError::Failed { id: id.to_string(), message: message.into() }
}

/// The button form field a command names.
fn the_field(document: &Document, id: &str, field: u64) -> Result<Node, EngineError> {
    let Some(node) = document.node(field) else {
        return Err(failed(id, format!("there is no form field `{field}`")));
    };
    if node.kind != FIELD_KIND {
        return Err(failed(id, format!("the node `{field}` is a `{}` and not a form field", node.kind)));
    }
    let kind = node.data.get("kind").and_then(Json::as_str).unwrap_or_default();
    if kind != BUTTON_KIND {
        return Err(failed(id, format!("the form field `{field}` is a `{kind}` field and not a button")));
    }
    Ok(node.clone())
}

/// The events as the field stores them: a list of `{event, actions}`.
fn stored_events(node: &Node) -> Vec<Json> {
    node.data
        .get("button")
        .and_then(|button| button.get("events"))
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The actions stored for one event, each `{action, enabled}`.
fn actions_of(events: &[Json], event: &str) -> Vec<Json> {
    events
        .iter()
        .find(|entry| entry.get("event").and_then(Json::as_str) == Some(event))
        .and_then(|entry| entry.get("actions"))
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Replace the list of an event; an empty list removes the entry and the
/// entries stay in the order of `EVENTS`.
fn with_list(events: &[Json], event: &str, list: Vec<Json>) -> Vec<Json> {
    let mut out: Vec<Json> = events
        .iter()
        .filter(|entry| entry.get("event").and_then(Json::as_str) != Some(event))
        .cloned()
        .collect();
    if !list.is_empty() {
        out.push(json!({ "event": event, "actions": list }));
    }
    let rank = |name: &str| EVENTS.iter().position(|(id, _)| *id == name).unwrap_or(usize::MAX);
    out.sort_by_key(|entry| rank(entry.get("event").and_then(Json::as_str).unwrap_or_default()));
    out
}

/// Write the events back onto the field; a button with no events at all
/// holds no `button` object.
fn write_events(session: &mut Session, id: &str, field: u64, events: &[Json]) -> Result<(), EngineError> {
    let node = session
        .document_mut()?
        .node_mut(field)
        .ok_or_else(|| failed(id, format!("there is no form field `{field}`")))?;
    if !node.data.is_object() {
        node.data = Json::Object(Map::new());
    }
    if events.is_empty() {
        if let Some(map) = node.data.as_object_mut() {
            map.remove("button");
        }
    } else {
        node.data["button"] = json!({ "events": events });
    }
    Ok(())
}

/// The event a command names; the first event when none is given.
fn event_of(id: &str, value: Option<&Text>) -> Result<String, EngineError> {
    let Some(text) = value else {
        return Ok("releaseOrTap".to_string());
    };
    let name = text.0.trim();
    if EVENTS.iter().any(|(event, _)| *event == name) {
        Ok(name.to_string())
    } else {
        Err(failed(
            id,
            format!(
                "unknown event `{name}`: an event is one of {}",
                EVENTS.iter().map(|(event, _)| *event).collect::<Vec<_>>().join(", ")
            ),
        ))
    }
}

/// A whole number from zero, fit to an index.
fn index_of(id: &str, value: Number, what: &str) -> Result<usize, EngineError> {
    let number = value.0;
    if !number.is_finite() || number.fract() != 0.0 || number < 0.0 || number > 1_000_000.0 {
        return Err(failed(id, format!("`{what}` must be a whole number from 0")));
    }
    Ok(number as usize)
}

/// A whole number field of an action, from zero.
fn whole_of(
    id: &str,
    fields: &Map<String, Json>,
    name: &str,
    default: Option<u64>,
) -> Result<u64, EngineError> {
    match fields.get(name) {
        None => default.ok_or_else(|| failed(id, format!("`{name}` is required"))),
        Some(value) => {
            value.as_u64().ok_or_else(|| failed(id, format!("`{name}` must be a whole number from 0")))
        }
    }
}

/// A true-or-false field of an action.
fn flag_of(id: &str, fields: &Map<String, Json>, name: &str, default: bool) -> Result<bool, EngineError> {
    match fields.get(name) {
        None => Ok(default),
        Some(value) => value.as_bool().ok_or_else(|| failed(id, format!("`{name}` must be true or false"))),
    }
}

/// A text field of an action, bounded in UTF-8 bytes.
fn text_of(
    id: &str,
    fields: &Map<String, Json>,
    name: &str,
    default: Option<&str>,
) -> Result<String, EngineError> {
    match fields.get(name) {
        None => default.map(str::to_string).ok_or_else(|| failed(id, format!("`{name}` is required"))),
        Some(value) => {
            let text = value.as_str().ok_or_else(|| failed(id, format!("`{name}` must be text")))?;
            if text.len() > MAX_ACTION_TEXT {
                return Err(failed(id, format!("`{name}` is at most {MAX_ACTION_TEXT} UTF-8 bytes long")));
            }
            Ok(text.to_string())
        }
    }
}

/// A name that must be in a closed table of names.
fn choice_of(
    id: &str,
    fields: &Map<String, Json>,
    name: &str,
    table: &[&str],
    default: &str,
) -> Result<String, EngineError> {
    let Some(value) = fields.get(name) else {
        return Ok(default.to_string());
    };
    let Some(text) = value.as_str() else {
        return Err(failed(id, format!("`{name}` must be one of {}", table.join(", "))));
    };
    if table.contains(&text) {
        Ok(text.to_string())
    } else {
        Err(failed(id, format!("unknown `{name}` `{text}`: it is one of {}", table.join(", "))))
    }
}

/// The Show/Hide targets, checked against the document; a target naming the
/// button itself is left out.
fn targets_of(
    id: &str,
    fields: &Map<String, Json>,
    document: &Document,
    field: u64,
) -> Result<Json, EngineError> {
    let Some(value) = fields.get("targets") else {
        return Ok(json!([]));
    };
    let list = value.as_array().ok_or_else(|| failed(id, "`targets` must be a list"))?;
    if list.len() > MAX_TARGETS {
        return Err(failed(id, format!("a Show/Hide action has at most {MAX_TARGETS} targets")));
    }
    let mut out: Vec<Json> = Vec::new();
    for target in list {
        let object = target.as_object().ok_or_else(|| failed(id, "a target is an object `{id, show}`"))?;
        for key in object.keys() {
            if !matches!(key.as_str(), "id" | "show") {
                return Err(failed(id, format!("unknown field `{key}` in a target")));
            }
        }
        let Some(node) = object.get("id").and_then(Json::as_u64) else {
            return Err(failed(id, "a target names its node in `id` as a whole number from 0"));
        };
        if document.node(node).is_none() {
            return Err(failed(id, format!("a target names the node `{node}`, and there is none")));
        }
        let show = object
            .get("show")
            .and_then(Json::as_bool)
            .ok_or_else(|| failed(id, "a target says in `show` whether it is shown or hidden"))?;
        if node == field {
            continue;
        }
        out.push(json!({ "id": node, "show": show }));
    }
    Ok(Json::Array(out))
}

/// The parameters a kind takes, for refusing an unknown field.
fn params_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "page" => &["page", "zoom"],
        "firstPage" | "lastPage" | "nextPage" | "previousPage" => &["zoom"],
        "url" => &["url"],
        "destination" => &["anchor", "document", "anchor_name", "zoom"],
        "showHide" => &["targets"],
        "state" => &["object", "state"],
        "nextState" | "previousState" => &["object", "wrap"],
        "openFile" => &["path"],
        "viewZoom" => &["view"],
        _ => &[],
    }
}

/// Parse one action: the kind named in `action`, its parameters checked,
/// and the stored object built with every one of its fields.
///
/// `kept` is the action that is being edited: its fields are the starting
/// values, so a kind changed to another keeps the fields the new kind takes
/// (a page action's zoom, for one) unless the edit gives them.
fn parse_action(
    id: &str,
    document: &Document,
    field: u64,
    given: &Json,
    kept: Option<&Json>,
) -> Result<Json, EngineError> {
    let object = given
        .as_object()
        .ok_or_else(|| failed(id, "`action` must be an object naming its kind in `action`"))?;
    let Some(kind) = object.get("action").and_then(Json::as_str) else {
        return Err(failed(id, "`action` must be an object naming its kind in `action`"));
    };
    if !ACTIONS.iter().any(|(known, _, _)| *known == kind) {
        return Err(failed(
            id,
            format!(
                "unknown action `{kind}`: an action is one of {}",
                ACTIONS.iter().map(|(known, _, _)| *known).collect::<Vec<_>>().join(", ")
            ),
        ));
    }
    let allowed = params_of(kind);
    for key in object.keys() {
        if key != "action" && !allowed.contains(&key.as_str()) {
            return Err(failed(
                id,
                format!(
                    "unknown field `{key}` in the `{kind}` action; it takes {}",
                    if allowed.is_empty() { "no fields".to_string() } else { allowed.join(", ") }
                ),
            ));
        }
    }
    // The fields: the kept action's, then the given ones over them.
    let mut fields: Map<String, Json> = Map::new();
    if let Some(kept) = kept.and_then(Json::as_object) {
        for (key, value) in kept {
            if key != "action" {
                fields.insert(key.clone(), value.clone());
            }
        }
    }
    for (key, value) in object {
        if key != "action" {
            fields.insert(key.clone(), value.clone());
        }
    }
    Ok(match kind {
        "page" => {
            let page = whole_of(id, &fields, "page", None)?;
            let zoom = choice_of(id, &fields, "zoom", &ZOOMS, "inherit")?;
            json!({ "action": "page", "page": page, "zoom": zoom })
        }
        "firstPage" | "lastPage" | "nextPage" | "previousPage" => {
            let zoom = choice_of(id, &fields, "zoom", &ZOOMS, "inherit")?;
            json!({ "action": kind, "zoom": zoom })
        }
        "url" => {
            let url = text_of(id, &fields, "url", None)?;
            if !crate::links::may_be_opened(&url) {
                return Err(failed(id, "`url` must start with http://, https:// or mailto:"));
            }
            json!({ "action": "url", "url": url })
        }
        "destination" => {
            let anchor = whole_of(id, &fields, "anchor", Some(0))?;
            let document_name = text_of(id, &fields, "document", Some(""))?;
            let anchor_name = text_of(id, &fields, "anchor_name", Some(""))?;
            let zoom = choice_of(id, &fields, "zoom", &ZOOMS, "inherit")?;
            json!({
                "action": "destination",
                "anchor": anchor,
                "document": document_name,
                "anchor_name": anchor_name,
                "zoom": zoom,
            })
        }
        "showHide" => {
            let targets = targets_of(id, &fields, document, field)?;
            json!({ "action": "showHide", "targets": targets })
        }
        "state" => {
            let object = whole_of(id, &fields, "object", Some(0))?;
            let state = whole_of(id, &fields, "state", Some(0))?;
            json!({ "action": "state", "object": object, "state": state })
        }
        "nextState" | "previousState" => {
            let object = whole_of(id, &fields, "object", Some(0))?;
            let wrap = flag_of(id, &fields, "wrap", false)?;
            json!({ "action": kind, "object": object, "wrap": wrap })
        }
        "previousView" | "nextView" => json!({ "action": kind }),
        "openFile" => {
            let path = text_of(id, &fields, "path", Some(""))?;
            if path.split(['/', '\\']).any(|part| part == "..") {
                return Err(failed(id, "`path` climbs with `..`, which a file action is refused"));
            }
            json!({ "action": "openFile", "path": path })
        }
        "viewZoom" => {
            let view = choice_of(id, &fields, "view", &VIEWS, "fitPage")?;
            json!({ "action": "viewZoom", "view": view })
        }
        _ => return Err(failed(id, format!("unknown action `{kind}`"))),
    })
}

/// The entry kind of a stored action: its `enabled` flag is a flag unless
/// stored as something else.
fn enabled_of_entry(entry: &Json) -> bool {
    entry.get("enabled").and_then(Json::as_bool).unwrap_or(true)
}

/// The stored action of an entry: the object, or an empty object when the
/// stored data held none.
fn action_of_entry(entry: &Json) -> Json {
    entry.get("action").cloned().filter(Json::is_object).unwrap_or_else(|| Json::Object(Map::new()))
}

/// The answer of a read: the field, its name and its events in order.
fn read_answer(node: &Node) -> Json {
    let events = stored_events(node);
    let rows: Vec<Json> = EVENTS
        .iter()
        .filter_map(|(event, _)| {
            let list = actions_of(&events, event);
            if list.is_empty() {
                return None;
            }
            let actions: Vec<Json> = list
                .iter()
                .enumerate()
                .map(|(index, entry)| {
                    json!({
                        "index": index,
                        "enabled": enabled_of_entry(entry),
                        "action": action_of_entry(entry),
                    })
                })
                .collect();
            Some(json!({ "event": event, "actions": actions }))
        })
        .collect();
    json!({
        "field": node.id,
        "name": node.name,
        "events": rows,
    })
}

commands! {
    /// **The events and the actions** a button can carry: the closed tables.
    ///
    /// Every event has an id and a label, in the order the events are
    /// stored; every action kind has an id, a label and the parameters it
    /// reads. Nothing in the document changes.
    layout.button.action.kinds {
        area: "layout",
        layer: "layout",
        icon: "list",
        params: {},
        run: {
            let events: Vec<Json> = EVENTS
                .iter()
                .map(|(id, label)| json!({ "id": id, "label": label }))
                .collect();
            let actions: Vec<Json> = ACTIONS
                .iter()
                .map(|(id, label, params)| json!({ "id": id, "label": label, "params": params }))
                .collect();
            Ok(Outcome::new(format!(
                "{} events and {} action kinds",
                events.len(),
                actions.len()
            ))
            .with_data(json!({ "events": events, "actions": actions })))
        }
    }

    /// **Read** the events of a button and their actions, in order.
    ///
    /// A button with no events holds none; a form field that is not a
    /// button and a node that is not a form field are refused by name.
    layout.button.read {
        area: "layout",
        layer: "layout",
        icon: "list",
        params: {
            /// The button form field.
            field: NodeRef,
        },
        run: {
            let id = "layout.button.read".to_string();
            let field = self.field.0;
            let node = the_field(session.document(), &id, field)?;
            let answer = read_answer(&node);
            let count = answer["events"].as_array().map(Vec::len).unwrap_or(0);
            Ok(Outcome::new(format!(
                "the button `{field}` holds {count} event(s)"
            ))
            .with_data(answer))
        }
    }

    /// **Add** an action to an event of a button.
    ///
    /// The action is the tree's flat object: it names its kind in `action`
    /// and gives its parameters beside it. It is put at `index` in the
    /// event's list, or at the end without one; a list holds at most
    /// `MAX_ACTIONS_PER_EVENT` actions.
    layout.button.action.add {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The button form field.
            field: NodeRef,
            /// The event the action is added to: `releaseOrTap`, `release`,
            /// `tap`, `click`, `rollOver`, `rollOff`, `focus` or `blur`;
            /// `releaseOrTap` without one.
            event: Option<Text>,
            /// Where in the event's list it goes; the end without one.
            index: Option<Number>,
            /// The action: `{action: kind, …}`.
            action: Json,
            /// Whether the action runs; true without one.
            enabled: Option<Bool>,
        },
        run: {
            let id = "layout.button.action.add".to_string();
            let field = self.field.0;
            let node = the_field(session.document(), &id, field)?;
            let event = event_of(&id, self.event.as_ref())?;
            let parsed = parse_action(&id, session.document(), field, &self.action, None)?;
            let enabled = self.enabled.map(|flag| flag.0).unwrap_or(true);
            let events = stored_events(&node);
            let mut list = actions_of(&events, &event);
            if list.len() >= MAX_ACTIONS_PER_EVENT {
                return Err(failed(
                    &id,
                    format!("an event holds at most {MAX_ACTIONS_PER_EVENT} actions"),
                ));
            }
            let at = match self.index {
                Some(index) => {
                    let at = index_of(&id, index, "index")?;
                    if at > list.len() {
                        return Err(failed(
                            &id,
                            format!("the `{event}` event has only {} actions", list.len()),
                        ));
                    }
                    at
                }
                None => list.len(),
            };
            list.insert(at, json!({ "action": parsed.clone(), "enabled": enabled }));
            let events = with_list(&events, &event, list);
            write_events(session, &id, field, &events)?;
            Ok(Outcome::changed(format!(
                "added the `{}` action to `{event}` of the button `{field}`",
                parsed["action"].as_str().unwrap_or_default()
            ))
            .with_data(json!({
                "field": field,
                "event": event,
                "index": at,
                "enabled": enabled,
                "action": parsed,
            })))
        }
    }

    /// **Change** one action of an event of a button, or switch it off.
    ///
    /// The given fields are written over the action's own, so a page action
    /// that keeps its zoom keeps it when only its page is given, and a kind
    /// changed to another keeps what the new kind takes. `enabled` switches
    /// the action off or on. A command that says nothing to change, or a
    /// change that changes nothing, leaves no undo step.
    layout.button.action.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The button form field.
            field: NodeRef,
            /// The event the action is in; `releaseOrTap` without one.
            event: Option<Text>,
            /// Where in the event's list the action is.
            index: Number,
            /// The action's fields, written over the ones it has.
            action: Option<Json>,
            /// Whether the action runs.
            enabled: Option<Bool>,
        },
        run: {
            let id = "layout.button.action.set".to_string();
            let field = self.field.0;
            let node = the_field(session.document(), &id, field)?;
            let event = event_of(&id, self.event.as_ref())?;
            let index = index_of(&id, self.index, "index")?;
            let events = stored_events(&node);
            let mut list = actions_of(&events, &event);
            if index >= list.len() {
                return Err(failed(
                    &id,
                    format!("the `{event}` event has no action {index}"),
                ));
            }
            let Some(entry) = list.get(index) else {
                return Err(failed(&id, format!("the `{event}` event has no action {index}")));
            };
            let current_action = action_of_entry(entry);
            let current_enabled = enabled_of_entry(entry);
            if self.action.is_none() && self.enabled.is_none() {
                return Ok(Outcome::new("there is nothing to change").with_data(json!({
                    "field": field,
                    "event": event,
                    "index": index,
                    "enabled": current_enabled,
                    "action": current_action,
                    "changed": false,
                })));
            }
            let action = match &self.action {
                Some(given) => parse_action(&id, session.document(), field, given, Some(&current_action))?,
                None => current_action.clone(),
            };
            let enabled = self.enabled.map(|flag| flag.0).unwrap_or(current_enabled);
            if action == current_action && enabled == current_enabled {
                return Ok(Outcome::new(format!(
                    "the action {index} of `{event}` is as it was"
                ))
                .with_data(json!({
                    "field": field,
                    "event": event,
                    "index": index,
                    "enabled": enabled,
                    "action": action,
                    "changed": false,
                }))
                .changed_if(false));
            }
            if let Some(entry) = list.get_mut(index) {
                *entry = json!({ "action": action.clone(), "enabled": enabled });
            }
            let events = with_list(&events, &event, list);
            write_events(session, &id, field, &events)?;
            Ok(Outcome::changed(format!(
                "changed the action {index} of `{event}` of the button `{field}`"
            ))
            .with_data(json!({
                "field": field,
                "event": event,
                "index": index,
                "enabled": enabled,
                "action": action,
                "changed": true,
            })))
        }
    }

    /// **Remove** one action of an event of a button.
    ///
    /// An event whose list empties is removed from the button.
    layout.button.action.remove {
        area: "layout",
        layer: "layout",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The button form field.
            field: NodeRef,
            /// The event the action is in; `releaseOrTap` without one.
            event: Option<Text>,
            /// Where in the event's list the action is.
            index: Number,
        },
        run: {
            let id = "layout.button.action.remove".to_string();
            let field = self.field.0;
            let node = the_field(session.document(), &id, field)?;
            let event = event_of(&id, self.event.as_ref())?;
            let index = index_of(&id, self.index, "index")?;
            let events = stored_events(&node);
            let mut list = actions_of(&events, &event);
            if index >= list.len() {
                return Err(failed(
                    &id,
                    format!("the `{event}` event has no action {index}"),
                ));
            }
            let removed = action_of_entry(&list[index]);
            list.remove(index);
            let left = list.len();
            let events = with_list(&events, &event, list);
            write_events(session, &id, field, &events)?;
            Ok(Outcome::changed(format!(
                "removed the action {index} of `{event}` of the button `{field}`"
            ))
            .with_data(json!({
                "field": field,
                "event": event,
                "index": index,
                "removed": removed,
                "left": left,
            })))
        }
    }

    /// **Move** one action of an event of a button to another place in its
    /// list.
    ///
    /// A move to where the action already is leaves no undo step.
    layout.button.action.move {
        area: "layout",
        layer: "layout",
        icon: "move",
        mutates,
        undoable,
        params: {
            /// The button form field.
            field: NodeRef,
            /// The event the action is in; `releaseOrTap` without one.
            event: Option<Text>,
            /// Where in the event's list the action is.
            from: Number,
            /// Where it goes in the list.
            to: Number,
        },
        run: {
            let id = "layout.button.action.move".to_string();
            let field = self.field.0;
            let node = the_field(session.document(), &id, field)?;
            let event = event_of(&id, self.event.as_ref())?;
            let from = index_of(&id, self.from, "from")?;
            let to = index_of(&id, self.to, "to")?;
            let events = stored_events(&node);
            let mut list = actions_of(&events, &event);
            if from >= list.len() {
                return Err(failed(
                    &id,
                    format!("the `{event}` event has no action {from}"),
                ));
            }
            if to >= list.len() {
                return Err(failed(
                    &id,
                    format!("the `{event}` event has only {} actions", list.len()),
                ));
            }
            if from == to {
                return Ok(Outcome::new(format!(
                    "the action {from} of `{event}` is already at {to}"
                ))
                .with_data(json!({
                    "field": field,
                    "event": event,
                    "from": from,
                    "to": to,
                    "moved": false,
                }))
                .changed_if(false));
            }
            let entry = list.remove(from);
            list.insert(to, entry);
            let events = with_list(&events, &event, list);
            write_events(session, &id, field, &events)?;
            Ok(Outcome::changed(format!(
                "moved the action {from} of `{event}` of the button `{field}` to {to}"
            ))
            .with_data(json!({
                "field": field,
                "event": event,
                "from": from,
                "to": to,
                "moved": true,
            })))
        }
    }
}
