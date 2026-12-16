//! The **nine commands** — a surface is a command, and nothing else.
//!
//! # What a surface is
//!
//! A **surface** is a node in the document that a component tree is
//! drawn into. Making one, drawing onto it, taking it away, writing a
//! value into it, typing a user's input into it and running one of its
//! actions are **six commands** — and the tree's rule is that every
//! change to the document is a command, so an a2ui agent has the same
//! undo, the same refusals and the same journal as a person.
//!
//! # The identifier rules are commands too
//!
//! The specification's identifier rules (UAX #31) and its reserved `@`
//! namespace are a rule about a name, and the house rule is that a rule
//! about a name is **a command like any other**: `a2ui.name.check`
//! checks one name and `a2ui.name.apply` checks every name an agent's
//! component list or extensions map supplies. They change nothing in the
//! document; they refuse a name that does not fit, and refuse it **by
//! name** and never by renaming it.
//!
//! And the catalogue's composition table is a command too:
//! `a2ui.catalog.parents` reports the `allowedParents` table or checks
//! one parent-child pair, so what may hold what is reachable from every
//! door through the same registry.
//!
//! # The model is **in the document**
//!
//! The surface's **data model** is held in the surface's own data, so
//! it is undone with the document and it is not shared with another
//! session or another surface. A value that is written is a value in
//! the document, and an undo takes it back.
//!
//! # The layout is **derived**, never stored
//!
//! The rectangles of a component tree are worked out **when the tree is
//! applied**, from the tree's own weights and the layout's rules. They
//! are the children's **places**, and a place is set by the command that
//! creates the node — so nothing about the arrangement is stored twice.
//!
//! # A value is **mirrored**, not written
//!
//! `a2ui.data.set` writes the model, and it **mirrors** the value into
//! craftkit **by issuing a command** — never by writing the document
//! behind the door's back.

use craftkit_sdk::serde_json::{Map as JsonMap, Value as Json, json};
use craftkit_sdk::{Node, Outcome, Rect, Session, Text};

/// The **kind** of a surface: a node the tree draws into.
pub const SURFACE_KIND: &str = "a2ui.surface";

/// The **kind** of a mirror: the node a value is mirrored into.
pub const MIRROR_KIND: &str = "a2ui.data";

/// The command's own id, in an error.
const COMMAND: &str = "a2ui";

/// The **width** of a surface, when nothing says.
const DEFAULT_WIDTH: f64 = 320.0;

/// The **height** of a surface, when nothing says.
const DEFAULT_HEIGHT: f64 = 200.0;

/// An **error** the command failed on purpose.
fn failed(message: String) -> craftkit_sdk::EngineError {
    craftkit_sdk::EngineError::Failed { id: COMMAND.to_string(), message }
}

craftkit_derive::commands! {
    /// Make a surface, and the node it draws into.
    a2ui.surface.create {
        label: "Create an a2ui surface",
        area: "a2ui",
        mutates,
        undoable,
        params: {
            /// The surface's name.
            surface_id: Text,
            /// The surface's `metadata.extensions`, if it carries any.
            extensions: Option<Json>,
        },
        run: {
            // A surface's id is **unique for the renderer's lifetime**,
            // and a second surface with the same name is a second
            // surface wearing the first one's name: it is refused.
            if find_surface(session, &self.surface_id.0).is_ok() {
                return Err(failed(format!(
                    "there is already a surface called `{}`",
                    self.surface_id.0
                )));
            }
            let mut data = crate::model::empty_data();
            if let Some(extensions) = &self.extensions {
                if !extensions.is_object() {
                    return Err(failed("the surface's `metadata.extensions` is not an object".to_string()));
                }
                if let Json::Object(map) = &mut data {
                    map.insert("metadata".to_string(), json!({ "extensions": extensions }));
                }
            }
            let id = session.document_mut()?.add_node_with_under(
                None,
                self.surface_id.0.clone(),
                SURFACE_KIND,
                Some(Rect::new(0.0, 0.0, DEFAULT_WIDTH, DEFAULT_HEIGHT)),
                data,
            );
            Ok(Outcome::changed(format!("the surface {} is {}", self.surface_id.0, id)))
        }
    }

    /// Draw a component tree onto a surface.
    ///
    /// The tree **replaces** what the surface held: a2ui says a tree may
    /// be sent again to update the surface, and an update that kept the
    /// old tree as well would draw it twice.
    a2ui.surface.apply {
        label: "Apply an a2ui component tree",
        area: "a2ui",
        mutates,
        undoable,
        params: {
            /// The surface the tree is drawn onto.
            surface_id: Text,
            /// The component tree.
            components: craftkit_sdk::serde_json::Value,
        },
        run: {
            let surface = find_surface(session, &self.surface_id.0)?;
            // The tree is **checked** before anything is changed: a tree
            // that does not fit is refused, and the surface keeps what
            // it had.
            let tree = crate::tree::Tree::parse(&self.components).map_err(failed)?;
            // And it is **expanded** against the surface's model before
            // anything changes: a template path that does not resolve to
            // a list is refused, and the surface keeps its old tree.
            let model = crate::model::model_of_surface(&surface);
            let expanded = expand(&tree, tree.root(), &model, None).map_err(failed)?;
            // The old tree goes first: the surface holds one tree.
            clear(session, &surface)?;
            let built = build(session, Some(surface.id), &expanded)?;
            let box_ = surface.rect.unwrap_or(Rect::new(0.0, 0.0, DEFAULT_WIDTH, DEFAULT_HEIGHT));
            if let Some(node) = session.document_mut()?.node_mut(built.id) {
                node.rect = Some(box_);
            }
            place(session, &tree, &built, box_)?;
            Ok(Outcome::changed(format!(
                "the surface {} holds {} component(s)",
                self.surface_id.0,
                count(&built)
            )))
        }
    }

    /// Remove a surface, and everything it holds.
    a2ui.surface.delete {
        label: "Delete an a2ui surface",
        area: "a2ui",
        mutates,
        undoable,
        params: {
            /// The surface to remove.
            surface_id: Text,
        },
        run: {
            let surface = find_surface(session, &self.surface_id.0)?;
            // The surface goes **with** what it holds: the surface's
            // node, its components and its model are one thing, and
            // taking the surface away takes them all.
            let removed = session.document_mut()?.remove_node(surface.id);
            Ok(Outcome::changed(format!(
                "the surface {} is {}",
                self.surface_id.0,
                if removed { "gone" } else { "not there" }
            )))
        }
    }

    /// Replace a value in the data model, and mirror it into craftkit.
    ///
    /// A path that is not already in the model is refused by name: the
    /// model is not re-shaped to fit a path. The empty path replaces the
    /// whole model.
    a2ui.data.set {
        label: "Set an a2ui data value",
        area: "a2ui",
        mutates,
        undoable,
        params: {
            /// The surface the value belongs to.
            surface_id: Text,
            /// Where the value goes. The empty path is the whole model; another path must already be there.
            path: Text,
            /// The value.
            value: craftkit_sdk::serde_json::Value,
        },
        run: {
            let surface = find_surface(session, &self.surface_id.0)?;
            // The model is the **surface's**, and it is in the document:
            // so an undo takes the value back with the rest.
            {
                let node = session
                    .document_mut()?
                    .node_mut(surface.id)
                    .ok_or_else(|| failed(format!("there is no surface called `{}`", self.surface_id.0)))?;
                crate::model::write(node, &self.path.0, self.value.clone()).map_err(failed)?;
            }
            // The **mirror**: the value is in craftkit as a node of its
            // own, and it is put there by a **command**.
            let mirrored = mirror(session, &surface, &self.path.0, &self.value)?;
            Ok(Outcome::changed(format!(
                "the value at `{}` is mirrored in {mirrored}",
                self.path.0
            )))
        }
    }

    /// Run a component's action.
    ///
    /// The action is a2ui's own shape: an **event** goes back to the
    /// agent, and a **function call** runs here — the layer's own
    /// functions, or the agent's.
    a2ui.component.invoke {
        label: "Invoke an a2ui component",
        area: "a2ui",
        mutates,
        undoable,
        params: {
            /// The surface the component is on.
            surface_id: Text,
            /// The component's name.
            component_id: Text,
            /// The action: an event, or a function call.
            action: craftkit_sdk::serde_json::Value,
        },
        run: {
            // The **surface** has to be there: an action on a surface that
            // is not there is an action on nothing.
            let surface = find_surface(session, &self.surface_id.0)?;
            // And so does the **component**: an action of a component
            // that is not on the surface is an action of nothing.
            let component = find_component(session, &surface, &self.component_id.0).ok_or_else(|| {
                failed(format!(
                    "there is no component called `{}` on the surface `{}`",
                    self.component_id.0, self.surface_id.0
                ))
            })?;
            let model = crate::model::model_of_surface(&surface);
            // A component with `@checks` is **enabled** only when every rule
            // holds: a failing rule disables it, and its action does not run.
            if let Some(failure) =
                craftkit_a2ui::checks::failure_of(&model, &component.data).map_err(failed)?
            {
                let reason = match failure.message {
                    Some(message) => format!(": {message}"),
                    None => String::new(),
                };
                return Err(failed(format!(
                    "the component `{}` is disabled — its checks do not pass{reason}",
                    self.component_id.0
                )));
            }
            match action_of(&self.action)? {
                Action::Event { name, user_message, context } => {
                    // An **event** is the agent's: the door puts it on
                    // the wire. And the **bindings** in it are
                    // resolved first — the protocol says the context
                    // that goes to the agent is the resolved one.
                    let user_message = match user_message {
                        Some(value) => Some(
                            crate::props::text_of(&model, &value).ok_or_else(|| {
                                failed("the user message of the action names a path that is not there".to_string())
                            })?,
                        ),
                        None => None,
                    };
                    let context = resolve_context(&model, &context)?;
                    let mut event = JsonMap::new();
                    event.insert("name".to_string(), json!(name));
                    if let Some(message) = user_message {
                        event.insert("userMessage".to_string(), json!(message));
                    }
                    event.insert("context".to_string(), context);
                    event.insert("surfaceId".to_string(), json!(self.surface_id.0));
                    event.insert("sourceComponentId".to_string(), json!(self.component_id.0));
                    return Ok(Outcome::new(format!(
                        "the action of the component {} is the agent's",
                        self.component_id.0
                    ))
                    .with_data(json!({ "action": Json::Object(event) })));
                }
                Action::Call { name, args } => {
                    if let Some(command) = craftkit_a2ui::functions::command_of(&name) {
                        // The **local** function: it is a craftkit
                        // command, and the arguments are translated
                        // from a2ui's names to craftkit's.
                        let translated = translate(&name, &args)?;
                        // And it is **one undo step**: the action and
                        // the command it runs are one thing to undo.
                        session.batch(|session| session.execute(command, &translated))?;
                        return Ok(Outcome::changed(format!(
                            "the action `{name}` of the component {} ran",
                            self.component_id.0
                        )));
                    }
                    if craftkit_a2ui::functions::by_name(&name).is_some() {
                        // An **agent-side** function: the layer does not
                        // implement it, and the door asks the agent to.
                        // The **call**, in a2ui's own shape: the name and
                        // the arguments, as the protocol carries them.
                        let mut function = JsonMap::new();
                        function.insert("@call".to_string(), json!(name));
                        function.insert("args".to_string(), args);
                        let mut call = JsonMap::new();
                        call.insert("surfaceId".to_string(), json!(self.surface_id.0));
                        call.insert("callFunction".to_string(), Json::Object(function));
                        return Ok(Outcome::new(format!(
                            "the function `{name}` of the component {} is the agent's",
                            self.component_id.0
                        ))
                        .with_data(json!({ "callAgentFunction": Json::Object(call) })));
                    }
                    Err(failed(format!(
                        "the function `{name}` is in neither the layer's table nor the agent-side table"
                    )))
                }
            }
        }
    }

    /// Type a user's input into an input component.
    ///
    /// The component's `value` is a **two-way binding** — `{"@path": …}` —
    /// and the input is written into the surface's local model at that
    /// path, creating the path when it is not there yet. The write is
    /// local: it does not go to the agent until an action carries it.
    a2ui.component.type {
        label: "Type into an a2ui input component",
        area: "a2ui",
        mutates,
        undoable,
        params: {
            /// The surface the component is on.
            surface_id: Text,
            /// The component's name: a TextField or a CheckBox.
            component_id: Text,
            /// What the user typed or toggled: text for a TextField, a boolean for a CheckBox.
            value: craftkit_sdk::serde_json::Value,
        },
        run: {
            let surface = find_surface(session, &self.surface_id.0)?;
            let component = find_component(session, &surface, &self.component_id.0).ok_or_else(|| {
                failed(format!(
                    "there is no component called `{}` on the surface `{}`",
                    self.component_id.0, self.surface_id.0
                ))
            })?;
            // Only an **input** carries a user's input, and of the layer's
            // components exactly two are inputs: a text field and a check
            // box.
            let kind = component.data.get("component").and_then(Json::as_str).unwrap_or_default();
            match kind {
                "TextField" if !self.value.is_string() => {
                    return Err(failed(format!(
                        "the TextField `{}` takes text, and the value is {}",
                        self.component_id.0,
                        kind_of(&self.value)
                    )));
                }
                "CheckBox" if !self.value.is_boolean() => {
                    return Err(failed(format!(
                        "the CheckBox `{}` takes a boolean, and the value is {}",
                        self.component_id.0,
                        kind_of(&self.value)
                    )));
                }
                "TextField" | "CheckBox" => {}
                other => {
                    return Err(failed(format!(
                        "the component `{}` is a {other}, and not an input that carries a user's input",
                        self.component_id.0
                    )));
                }
            }
            // The **binding** is the component's own `value` prop. A value
            // that is not bound is not two-way: there is nowhere to write,
            // and the layer refuses it by name.
            let Some(binding) = component.data.get("value").cloned() else {
                return Err(failed(format!(
                    "the component `{}` has no value binding to type into",
                    self.component_id.0
                )));
            };
            // The model is the **surface's**, so the write goes into the
            // surface's own data — where undo takes it back with the rest
            // of the document.
            {
                let node = session
                    .document_mut()?
                    .node_mut(surface.id)
                    .ok_or_else(|| failed(format!("the surface `{}` is not there", self.surface_id.0)))?;
                crate::model::write_input(node, &binding, self.value.clone()).map_err(failed)?;
            }
            let path = binding.get("@path").and_then(Json::as_str).unwrap_or_default().to_string();
            let mirrored = mirror(session, &surface, &path, &self.value)?;
            Ok(Outcome::changed(format!(
                "the user's input at `{path}` is mirrored in {mirrored}"
            )))
        }
    }

    /// Check one name against the a2ui identifier rules.
    ///
    /// A name that fits UAX #31 is accepted; a name that does not is
    /// refused **by name**, and the refusal is an error and not a renamed
    /// thing. The `kind` says what sort of name it is: `name` (the
    /// default), `component` (which also refuses the reserved `Surface`),
    /// `function` (which accepts the one reserved function `@index`) or
    /// `key` (the single-`@` directive rule).
    a2ui.name.check {
        label: "Check an a2ui name",
        area: "a2ui",
        params: {
            /// The name to check.
            name: Text,
            /// What kind of name it is: name, component, function or key.
            kind: Option<Text>,
        },
        run: {
            let kind = self.kind.as_ref().map_or("name", |kind| kind.0.as_str());
            let checked = match kind {
                "name" => craftkit_a2ui::names::check(&self.name.0),
                "component" => craftkit_a2ui::names::check_component(&self.name.0),
                "function" => craftkit_a2ui::names::check_function(&self.name.0),
                "key" => craftkit_a2ui::names::check_key(&self.name.0),
                other => {
                    return Err(failed(format!(
                        "the kind `{other}` is not one of name, component, function or key"
                    )));
                }
            };
            checked.map_err(failed)?;
            Ok(Outcome::new(format!(
                "the {kind} `{}` fits the a2ui identifier rules",
                self.name.0
            )))
        }
    }

    /// Apply the a2ui identifier rules to the names an agent supplies.
    ///
    /// The agent's **component list** and its **extensions map** are
    /// walked and every name in them is checked: a component's id and
    /// type, its properties, the functions and arguments its calls name,
    /// a template's component id, and every key in the reserved `@`
    /// namespace. The first name that does not fit is refused **by
    /// name**, and nothing is renamed.
    a2ui.name.apply {
        label: "Apply the a2ui identifier rules",
        area: "a2ui",
        params: {
            /// The agent's component list, if it supplies one.
            components: Option<craftkit_sdk::serde_json::Value>,
            /// The agent's extensions map, if it supplies one.
            extensions: Option<craftkit_sdk::serde_json::Value>,
        },
        run: {
            if self.components.is_none() && self.extensions.is_none() {
                return Err(failed(
                    "there is nothing to check: give `components`, `extensions` or both".to_string(),
                ));
            }
            if let Some(components) = &self.components {
                craftkit_a2ui::names::check_components(components).map_err(failed)?;
            }
            if let Some(extensions) = &self.extensions {
                craftkit_a2ui::names::check_extensions(extensions).map_err(failed)?;
            }
            Ok(Outcome::new("the names fit the a2ui identifier rules"))
        }
    }

    /// Report the catalogue's composition table, or check one pair.
    ///
    /// The table is the catalogue's own `allowedParents` table
    /// (`craftkit_a2ui::catalog::ALLOWED_PARENTS`): what each parent
    /// component type may hold. With no parameters the command reports
    /// the whole table; with `parent` and `child` it checks that pair and
    /// refuses a child its parent does not allow.
    a2ui.catalog.parents {
        label: "Report the a2ui parent table",
        area: "a2ui",
        params: {
            /// The parent component type to check; pairs with `child`.
            parent: Option<Text>,
            /// The child component type to check; pairs with `parent`.
            child: Option<Text>,
        },
        run: {
            match (&self.parent, &self.child) {
                (Some(parent), Some(child)) => {
                    craftkit_a2ui::catalog::check_parent(&parent.0, &child.0).map_err(failed)?;
                    Ok(Outcome::new(format!(
                        "the `{}` may hold the `{}`",
                        parent.0, child.0
                    )))
                }
                (None, None) => {
                    let mut rows = JsonMap::new();
                    for (parent, holds, children) in craftkit_a2ui::catalog::ALLOWED_PARENTS {
                        let holds = match holds {
                            craftkit_a2ui::catalog::Holds::List => "list",
                            craftkit_a2ui::catalog::Holds::One => "one",
                        };
                        let children = match children {
                            None => json!("*"),
                            Some(children) => json!(children),
                        };
                        rows.insert(parent.to_string(), json!({ "holds": holds, "children": children }));
                    }
                    Ok(Outcome::new("the catalogue's allowedParents table")
                        .with_data(json!({ "parents": Json::Object(rows) })))
                }
                _ => Err(failed(
                    "give both `parent` and `child`, or neither".to_string(),
                )),
            }
        }
    }
}

/// What a JSON value **is**, for a message.
fn kind_of(value: &Json) -> &'static str {
    match value {
        Json::Null => "nothing",
        Json::Bool(_) => "a boolean",
        Json::Number(_) => "a number",
        Json::String(_) => "a text",
        Json::Array(_) => "a list",
        Json::Object(_) => "a tree",
    }
}

/// An **action**: an event, or a function call.
///
/// a2ui's own shape: `{"event": {...}}` or `{"functionCall": {...}}`.
enum Action {
    /// An **event**: the agent's.
    Event {
        /// The name of the event.
        name: String,
        /// What the user did, in a line.
        user_message: Option<Json>,
        /// The context that goes with it.
        context: Json,
    },
    /// A **function call**: the layer's, or the agent's.
    Call {
        /// The name of the function.
        name: String,
        /// The arguments, as they were sent.
        args: Json,
    },
}

/// Read an **action**, in a2ui's own shape.
fn action_of(action: &Json) -> Result<Action, craftkit_sdk::EngineError> {
    // An action is **one** of the two: an event or a function call. An
    // action that is both says two things, and the one that is read
    // first would swallow the other — so it is refused.
    if action.get("event").is_some() && action.get("functionCall").is_some() {
        return Err(failed("the action is both an event and a function call".to_string()));
    }
    if let Some(event) = action.get("event") {
        let name = event
            .get("name")
            .and_then(Json::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| failed("the event names nothing".to_string()))?
            .to_string();
        let user_message = event.get("userMessage").cloned();
        let context = event.get("context").cloned().unwrap_or(Json::Object(JsonMap::new()));
        return Ok(Action::Event { name, user_message, context });
    }
    if let Some(call) = action.get("functionCall") {
        let name = call
            .get("@call")
            .and_then(Json::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| failed("the function call names no function".to_string()))?
            .to_string();
        let args = call.get("args").cloned().unwrap_or(Json::Object(JsonMap::new()));
        return Ok(Action::Call { name, args });
    }
    Err(failed("the action is neither an event nor a function call".to_string()))
}

/// The **context** of an event, with its **bindings** resolved.
///
/// The protocol says the context that goes to the agent is the
/// resolved one. A binding that names a path that is not there is
/// **refused**: an event with a hole in it is not an event.
fn resolve_context(
    model: &craftkit_a2ui::model::Model,
    context: &Json,
) -> Result<Json, craftkit_sdk::EngineError> {
    let Some(object) = context.as_object() else {
        return Err(failed("the context of an action is not an object".to_string()));
    };
    let mut out = JsonMap::new();
    for (key, value) in object {
        let resolved = if craftkit_a2ui::bindings::Dynamic::is_binding(value) {
            match craftkit_a2ui::bindings::resolve(model, value) {
                Ok(craftkit_a2ui::bindings::Resolved::Value(value)) => value,
                Ok(craftkit_a2ui::bindings::Resolved::Call { name, .. }) => {
                    return Err(failed(format!("the context of the action calls `{name}`")));
                }
                Err(error) => return Err(failed(error)),
            }
        } else {
            value.clone()
        };
        out.insert(key.clone(), resolved);
    }
    Ok(Json::Object(out))
}

/// The **arguments** of a call, in craftkit's own names.
///
/// a2ui says `surfaceId` and craftkit says `surface_id`, and the
/// layer's table says which is which — so the names are **translated**,
/// not guessed. An argument the table does not name is **refused**.
fn translate(name: &str, args: &Json) -> Result<Json, craftkit_sdk::EngineError> {
    let Some(pairs) = craftkit_a2ui::functions::arguments_of(name) else {
        return Err(failed(format!("the function `{name}` takes no arguments")));
    };
    let Some(object) = args.as_object() else {
        return Err(failed(format!("the arguments of `{name}` are not an object")));
    };
    let mut out = JsonMap::new();
    for (key, value) in object {
        let Some((_, craftkit_name)) = pairs.iter().find(|(a2ui, _)| a2ui == key) else {
            return Err(failed(format!("`{key}` is not an argument of `{name}`")));
        };
        out.insert((*craftkit_name).to_string(), value.clone());
    }
    Ok(Json::Object(out))
}

/// The surface with a name, if the document has one.
fn find_surface(session: &mut Session, name: &str) -> Result<Node, craftkit_sdk::EngineError> {
    let document = session.document();
    let found = document.nodes().find(|node| node.kind == SURFACE_KIND && node.name == name).cloned();
    match found {
        Some(node) => Ok(node),
        None => Err(failed(format!("there is no surface called `{name}`"))),
    }
}

/// The **component** of a surface with a name, if the surface holds one.
fn find_component(session: &mut Session, surface: &Node, id: &str) -> Option<Node> {
    let document = session.document();
    document
        .walk()
        .find(|node| {
            crate::tree::is_component_kind(&node.kind)
                && node.name == id
                && under(document, node.id, surface.id)
        })
        .cloned()
}

/// Whether a node is **under** another one.
fn under(document: &craftkit_sdk::Document, id: u64, parent: u64) -> bool {
    let mut current = document.parent_of(id).flatten();
    while let Some(id) = current {
        if id == parent {
            return true;
        }
        current = document.parent_of(id).flatten();
    }
    false
}

/// Take the surface's **components** away, and leave the rest.
///
/// The surface's **mirrors** stay: a value is not part of the tree, and
/// an update of the tree does not unwrite a value.
fn clear(session: &mut Session, surface: &Node) -> Result<usize, craftkit_sdk::EngineError> {
    let children: Vec<u64> = surface
        .children
        .iter()
        .filter(|child| crate::tree::is_component_kind(&child.kind))
        .map(|child| child.id)
        .collect();
    let mut removed = 0;
    for id in children {
        if session.document_mut()?.remove_node(id) {
            removed += 1;
        }
    }
    Ok(removed)
}

/// One **expanded** component of a tree: the data has its relative
/// bindings resolved in the item's scope and `@index` replaced by the
/// item's index, and a template list's children are generated once per
/// item of the model list.
struct Instance {
    /// The node's name: the component id, with the item's path when it is
    /// generated by a template.
    name: String,
    /// The a2ui name of the component.
    kind: String,
    /// The component as it is applied.
    data: Json,
    /// How much of its parent it takes.
    weight: f64,
    /// Its children, expanded.
    children: Vec<Instance>,
}

/// A **built** instance: the node it made, with its built children.
struct Built {
    /// The node's id in the document.
    id: u64,
    /// The node's name.
    name: String,
    /// The a2ui name of the component.
    kind: String,
    /// The component as it is applied.
    data: Json,
    /// How much of its parent it takes.
    weight: f64,
    /// Its built children.
    children: Vec<Built>,
}

/// How many instances a built tree holds.
fn count(built: &Built) -> usize {
    1 + built.children.iter().map(count).sum::<usize>()
}

/// **Expand** a component into instances against the surface's model.
///
/// A container with a **template** child list generates the template
/// component once per item of the list at the template's path, and every
/// component inside a template item has its relative bindings joined to
/// the item's path and its `@index` calls replaced by the item's index.
/// A template path that does not resolve to a list is **refused**.
fn expand(
    tree: &crate::tree::Tree,
    component: &crate::tree::Component,
    model: &craftkit_a2ui::model::Model,
    scope: Option<(&str, usize)>,
) -> Result<Instance, String> {
    let name = match scope {
        Some((item_path, _)) => format!("{}#{item_path}", component.id),
        None => component.id.clone(),
    };
    let data = match scope {
        Some((item_path, index)) => resolve_dynamic(&component.json, item_path, index)?,
        None => component.json.clone(),
    };
    let weight = tree.weight_of(component)?;
    let mut children = Vec::new();
    if let Some(template) = tree.template_of(component)? {
        let list = match model.get(&template.path) {
            Some(Json::Array(items)) => items.len(),
            Some(_) => {
                return Err(format!(
                    "the template path `{}` of the {} `{}` is not a list",
                    template.path, component.kind, component.id
                ));
            }
            None => {
                return Err(format!(
                    "the template path `{}` of the {} `{}` is not in the model",
                    template.path, component.kind, component.id
                ));
            }
        };
        let template_component = tree.by_id(&template.component_id).ok_or_else(|| {
            format!(
                "the template component `{}` of the {} `{}` is not a component of this tree",
                template.component_id, component.kind, component.id
            )
        })?;
        let base = template.path.trim_end_matches('/');
        for index in 0..list {
            let item_path = format!("{base}/{index}");
            children.push(expand(tree, template_component, model, Some((&item_path, index)))?);
        }
    } else {
        for child in tree.children_of(component)? {
            children.push(expand(tree, child, model, scope)?);
        }
    }
    Ok(Instance { name, kind: component.kind.clone(), data, weight, children })
}

/// Resolve one dynamic value inside a **template item**: a relative path
/// is joined to the item's path, and the reserved `@index` is the item's
/// index (plus its optional `offset`).
fn resolve_dynamic(value: &Json, item_path: &str, index: usize) -> Result<Json, String> {
    match value {
        Json::Object(map) => {
            if let Some(Json::String(path)) = map.get("@path") {
                let mut out = map.clone();
                if !path.starts_with('/') {
                    let resolved =
                        if path.is_empty() { item_path.to_string() } else { format!("{item_path}/{path}") };
                    out.insert("@path".to_string(), Json::String(resolved));
                }
                return Ok(Json::Object(out));
            }
            if let Some(Json::String(name)) = map.get("@call") {
                if name == "@index" {
                    let offset = map
                        .get("args")
                        .and_then(|args| args.get("offset"))
                        .map(|offset| {
                            offset
                                .as_f64()
                                .ok_or_else(|| "the `offset` of `@index` is not a number".to_string())
                        })
                        .transpose()?
                        .unwrap_or(0.0);
                    if !offset.is_finite() {
                        return Err("the `offset` of `@index` is not a number".to_string());
                    }
                    let total = index as f64 + offset;
                    if total.fract() == 0.0 && total >= i64::MIN as f64 && total <= i64::MAX as f64 {
                        return Ok(json!(total as i64));
                    }
                    return match craftkit_sdk::serde_json::Number::from_f64(total) {
                        Some(number) => Ok(Json::Number(number)),
                        None => Err("the value of `@index` is not a number".to_string()),
                    };
                }
                if name.starts_with('@') {
                    return Err(format!("the reserved function `{name}` is not one this layer implements"));
                }
            }
            let mut out = JsonMap::new();
            for (key, value) in map {
                out.insert(key.clone(), resolve_dynamic(value, item_path, index)?);
            }
            Ok(Json::Object(out))
        }
        Json::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(resolve_dynamic(item, item_path, index)?);
            }
            Ok(Json::Array(out))
        }
        other => Ok(other.clone()),
    }
}

/// Make the **nodes** of an expanded tree: a node for each instance, and
/// its children under it.
fn build(
    session: &mut Session,
    parent: Option<u64>,
    instance: &Instance,
) -> Result<Built, craftkit_sdk::EngineError> {
    let kind = crate::tree::component_kind(&instance.kind);
    let id = session.document_mut()?.add_node_with_under(
        parent,
        instance.name.clone(),
        kind,
        None,
        instance.data.clone(),
    );
    let mut children = Vec::with_capacity(instance.children.len());
    for child in &instance.children {
        children.push(build(session, Some(id), child)?);
    }
    Ok(Built {
        id,
        name: instance.name.clone(),
        kind: instance.kind.clone(),
        data: instance.data.clone(),
        weight: instance.weight,
        children,
    })
}

/// **Place** the children of a built instance, inside its own place.
///
/// The places are worked out by the layer's layout, from the tree's
/// own weights — and they are **derived**, never stored: a place is
/// set on the node, and it is worked out again the next time the tree
/// is applied.
fn place(
    session: &mut Session,
    tree: &crate::tree::Tree,
    built: &Built,
    box_: Rect,
) -> Result<(), craftkit_sdk::EngineError> {
    if built.children.is_empty() {
        return Ok(());
    }
    let container =
        crate::tree::Component { id: built.name.clone(), kind: built.kind.clone(), json: built.data.clone() };
    let laid: Vec<(f64, String)> =
        built.children.iter().map(|child| (child.weight, child.kind.clone())).collect();
    let rects = crate::tree::places_for(tree, &container, box_, &laid).map_err(failed)?;
    for (child, rect) in built.children.iter().zip(rects.iter()) {
        if let Some(node) = session.document_mut()?.node_mut(child.id) {
            node.rect = Some(*rect);
        }
        place(session, tree, child, *rect)?;
    }
    Ok(())
}

/// The **mirror** of a value: a node of its own, holding the value.
///
/// One node per path: the mirror is the value **now**, and not a
/// history of the values that were.
fn mirror(
    session: &mut Session,
    surface: &Node,
    path: &str,
    value: &Json,
) -> Result<u64, craftkit_sdk::EngineError> {
    let name = if path.is_empty() { surface.name.clone() } else { path.to_string() };
    let data = json!({ "path": path, "value": value });
    // The mirror is the **surface's**: two surfaces may hold a value at
    // the same path, and each has its own mirror — so the search is
    // within the surface's own nodes and not across the document.
    let existing = surface
        .children
        .iter()
        .find(|node| node.kind == MIRROR_KIND && node.name == name)
        .map(|node| node.id);
    match existing {
        Some(id) => {
            if let Some(node) = session.document_mut()?.node_mut(id) {
                node.data = data;
            }
            Ok(id)
        }
        None => {
            Ok(session.document_mut()?.add_node_with_under(Some(surface.id), name, MIRROR_KIND, None, data))
        }
    }
}
