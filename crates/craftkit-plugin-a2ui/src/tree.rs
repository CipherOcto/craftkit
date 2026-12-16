//! The **component tree** — a2ui's own shape, checked and read.
//!
//! # What a tree is
//!
//! a2ui's components are a **flat list with ids**: every component has
//! an `id`, and a container names its children **by id** — the
//! catalogue says so itself (*"Children cannot be defined inline, they
//! must be referred to by ID"*).
//!
//! So the tree is read in three steps:
//!
//! 1. the **list** is checked — every entry is a component, every
//!    component has an id, and no two have the same one;
//! 2. the **root** is found — a2ui says one of the components has the
//!    id `root`, and it is the root of the tree; and
//! 3. the **links** are followed — a container's children are named by
//!    id, and an id that names nothing is a name that is not known, and
//!    a name that is not known is **refused**.
//!
//! # What is refused
//!
//! - a payload that is not a list of components;
//! - a component with no `component`, or one the layer does not draw;
//! - a component with no `id`, or with an id another has;
//! - a tree with no root, or with two;
//! - a child id that names no component;
//! - a component that no container holds — a tree with a part that is
//!   not in it;
//! - a **template** child list that is not shaped `{ path, componentId }`
//!   or names a template component that is not in the tree; and
//! - a **reserved** `@` call that is not `@index`, or `@index` outside a
//!   template;
//! - a **name** that does not fit the specification's identifier rules
//!   (UAX #31) — a component id, a component type, a property, a
//!   function, an argument, a template's component id — refused by name,
//!   and never renamed ([`craftkit_a2ui::names`]); and
//! - a component placed under a **parent** the catalogue's `allowedParents`
//!   table does not allow: the tree keeps no parent list of its own, and
//!   reads what a parent holds and who may be its child from
//!   [`craftkit_a2ui::catalog`].
//!
//! A template child list (`{ "path": "/items", "componentId": "row" }`)
//! is the one branch that generates children: when the surface is
//! applied, the tree is expanded once per item of the model list at the
//! path, with relative bindings resolved in the item's scope and
//! `@index` replaced by the item's index.
//!
//! Nothing here is dropped silently: a component the tree does not use
//! is a mistake, and a mistake is refused.

use craftkit_a2ui::layout::{Align, Child, Direction, Justify, arrange};
use craftkit_sdk::document::Rect;
use craftkit_sdk::serde_json::Value as Json;

/// The id the **root** of a tree has.
///
/// a2ui says it: *"One of the components in one of the components lists
/// MUST have an 'id' of 'root' to serve as the root of the component
/// tree."*
pub const ROOT_ID: &str = "root";

/// One component of a tree.
#[derive(Debug, Clone)]
pub struct Component {
    /// The component's **id**: how a container names it.
    pub id: String,
    /// The **a2ui name** of the component: `Text`.
    pub kind: String,
    /// The component **as it was sent**: the props live in here.
    pub json: Json,
}

/// A **template** child list: the children are generated once per item of
/// the data model list at `path`, from the component `component_id`.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// The path to the list in the data model.
    pub path: String,
    /// The component used as the template for one item.
    pub component_id: String,
}

/// A **tree** of components: the flat list, checked.
#[derive(Debug, Clone)]
pub struct Tree {
    components: Vec<Component>,
}

impl Tree {
    /// Read a tree from a payload.
    ///
    /// The payload is a2ui's own `ComponentsList`: a list of components,
    /// with at least one in it.
    pub fn parse(payload: &Json) -> Result<Tree, String> {
        let Some(items) = payload.as_array() else {
            return Err("the component tree is not a list of components".to_string());
        };
        if items.is_empty() {
            return Err("the component tree is empty".to_string());
        }
        let mut components: Vec<Component> = Vec::with_capacity(items.len());
        for item in items {
            let Some(object) = item.as_object() else {
                return Err("a component is not a tree of its own".to_string());
            };
            let kind = object
                .get("component")
                .and_then(Json::as_str)
                .ok_or_else(|| "a component names no kind".to_string())?
                .to_string();
            craftkit_a2ui::names::check_component(&kind)?;
            if !craftkit_a2ui::defs::is_supported(&kind) {
                return Err(match craftkit_a2ui::defs::refusal_of(&kind) {
                    Some(reason) => format!("the component `{kind}` is refused: {reason}"),
                    None => format!("the component `{kind}` is not one this layer draws"),
                });
            }
            let id = object
                .get("id")
                .and_then(Json::as_str)
                .filter(|id| !id.is_empty())
                .ok_or_else(|| format!("the component `{kind}` has no id"))?
                .to_string();
            craftkit_a2ui::names::check(&id)?;
            if components.iter().any(|component| component.id == id) {
                return Err(format!("the id `{id}` is used by two components"));
            }
            components.push(Component { id, kind, json: item.clone() });
        }
        for component in &components {
            check_props(component)?;
        }
        let tree = Tree { components };
        tree.check_links()?;
        Ok(tree)
    }

    /// The **root** of the tree.
    pub fn root(&self) -> &Component {
        // The check has refused a tree with no root, so there is one.
        self.components
            .iter()
            .find(|component| component.id == ROOT_ID)
            .unwrap_or_else(|| &self.components[0])
    }

    /// The component with an **id**, if the tree has one.
    pub fn by_id(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|component| component.id == id)
    }

    /// Every component of the tree.
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The **children** of a component, in the order it names them.
    ///
    /// A component that holds no children has none, and that is not an
    /// error: a `Text` holds nothing.
    pub fn children_of(&self, component: &Component) -> Result<Vec<&Component>, String> {
        if craftkit_a2ui::catalog::holds(&component.kind) == Some(craftkit_a2ui::catalog::Holds::List) {
            let children = component
                .json
                .get("children")
                .ok_or_else(|| format!("the {} `{}` names no children", component.kind, component.id))?;
            if children.is_object() {
                let template = template_of_value(children, &component.id)?.ok_or_else(|| {
                    format!(
                        "the children of the {} `{}` are a template, and not a list",
                        component.kind, component.id
                    )
                })?;
                let child = self.by_id(&template.component_id).ok_or_else(|| {
                    format!(
                        "the template component `{}` of the {} `{}` is not a component of this tree",
                        template.component_id, component.kind, component.id
                    )
                })?;
                return Ok(vec![child]);
            }
            let Some(ids) = children.as_array() else {
                return Err(format!(
                    "the children of the {} `{}` are not a list of ids",
                    component.kind, component.id
                ));
            };
            let mut out: Vec<&Component> = Vec::with_capacity(ids.len());
            for id in ids {
                let Some(id) = id.as_str() else {
                    return Err(format!(
                        "the children of the {} `{}` are not a list of ids",
                        component.kind, component.id
                    ));
                };
                let child = self
                    .by_id(id)
                    .ok_or_else(|| format!("the child `{id}` is not a component of this tree"))?;
                out.push(child);
            }
            return Ok(out);
        }
        if craftkit_a2ui::catalog::holds(&component.kind) == Some(craftkit_a2ui::catalog::Holds::One) {
            let id = component
                .json
                .get("child")
                .and_then(Json::as_str)
                .ok_or_else(|| format!("the {} `{}` names no child", component.kind, component.id))?;
            let child =
                self.by_id(id).ok_or_else(|| format!("the child `{id}` is not a component of this tree"))?;
            return Ok(vec![child]);
        }
        Ok(Vec::new())
    }

    /// The **template** of a container's children, if they are one.
    ///
    /// A template is `{ "path": "/items", "componentId": "row" }`: a
    /// JSON Pointer to a list in the data model and the component that is
    /// instantiated once per item.
    pub fn template_of(&self, component: &Component) -> Result<Option<Template>, String> {
        if craftkit_a2ui::catalog::holds(&component.kind) != Some(craftkit_a2ui::catalog::Holds::List) {
            return Ok(None);
        }
        match component.json.get("children") {
            Some(children) if children.is_object() => template_of_value(children, &component.id),
            _ => Ok(None),
        }
    }

    /// The **weight** of a component: how much of the row it takes.
    ///
    /// A component with no weight takes an equal share — the box is
    /// divided, and a child that asked for nothing does not get
    /// nothing.
    pub fn weight_of(&self, component: &Component) -> Result<f64, String> {
        let Some(weight) = component.json.get("weight") else { return Ok(1.0) };
        let number = match weight {
            Json::Number(number) => number.as_f64(),
            Json::String(text) => text.parse::<f64>().ok(),
            _ => None,
        };
        match number {
            Some(number) if number.is_finite() && number > 0.0 => Ok(number),
            _ => Err(format!("the weight of the component `{}` is not a weight", component.id)),
        }
    }

    /// The **direction** a container lays its children out in.
    pub fn direction_of(&self, component: &Component) -> Result<Direction, String> {
        match component.kind.as_str() {
            "Row" => Ok(Direction::Horizontal),
            "Column" => Ok(Direction::Vertical),
            "List" => {
                let name = component.json.get("direction").and_then(Json::as_str).unwrap_or("vertical");
                Direction::of(name).ok_or_else(|| {
                    format!("the direction `{name}` of the list `{}` is not a direction", component.id)
                })
            }
            _ => Ok(Direction::Vertical),
        }
    }

    /// The **justification** a container packs its children with.
    pub fn justify_of(&self, component: &Component) -> Result<Justify, String> {
        let name = component.json.get("justify").and_then(Json::as_str).unwrap_or("");
        Justify::of(name).ok_or_else(|| {
            format!(
                "the justification `{name}` of the {} `{}` is not a justification",
                component.kind, component.id
            )
        })
    }

    /// The **alignment** a container aligns its children with.
    pub fn align_of(&self, component: &Component) -> Result<Align, String> {
        let name = component.json.get("align").and_then(Json::as_str).unwrap_or("");
        Align::of(name).ok_or_else(|| {
            format!("the alignment `{name}` of the {} `{}` is not an alignment", component.kind, component.id)
        })
    }

    /// The **links** of the tree: every child is there, every component
    /// is in the tree, and the tree is a tree.
    ///
    /// The last one is the one that matters most: a component that is
    /// reached **twice** is a **cycle**, and a cycle is not a tree that
    /// can be drawn — it is a loop that never ends. So the walk from
    /// the root carries the components it has seen, and a component
    /// that is seen again is refused.
    ///
    /// Without this the root could be held by its own descendant, and
    /// the walk that draws the tree would go round for ever.
    fn check_links(&self) -> Result<(), String> {
        if !self.components.iter().any(|component| component.id == ROOT_ID) {
            return Err(format!("the tree has no component with the id `{ROOT_ID}`"));
        }
        // The **composition** is the catalogue's table, not the tree's own:
        // the root is the child of the reserved `Surface` container, and
        // every other link is one parent type holding one child type.
        let root = self.root();
        craftkit_a2ui::catalog::check_parent(craftkit_a2ui::catalog::SURFACE, &root.kind)
            .map_err(|why| format!("the component `{}` is refused: {why}", root.id))?;
        // Every component that is not the root is somebody's child.
        let mut held: Vec<&str> = Vec::new();
        for component in &self.components {
            for child in self.children_of(component)? {
                craftkit_a2ui::catalog::check_parent(&component.kind, &child.kind)
                    .map_err(|why| format!("the component `{}` is refused: {why}", child.id))?;
                if held.contains(&child.id.as_str()) {
                    return Err(format!("the component `{}` is held by two parents", child.id));
                }
                held.push(&child.id);
            }
        }
        for component in &self.components {
            if component.id == ROOT_ID {
                continue;
            }
            if !held.contains(&component.id.as_str()) {
                return Err(format!("the component `{}` is in no parent", component.id));
            }
        }
        // And the tree is a **tree**: the walk from the root reaches
        // every component once and once only. The walk also checks the
        // **reserved** `@` calls, and knows whether it is inside a
        // template: `@index` is available there and nowhere else.
        let mut seen: Vec<String> = Vec::new();
        self.walk(root, false, &mut seen)?;
        Ok(())
    }

    /// Walk the tree from a component, refusing a **cycle**.
    ///
    /// The components seen are carried along, and a component that is
    /// seen twice is a cycle — and a cycle is refused, because a tree
    /// that is not a tree cannot be drawn and must not be walked.
    ///
    /// `in_template` is whether this component is inside a template's
    /// scope: the template component and everything under it are, and
    /// the rest of the tree is not.
    fn walk(&self, component: &Component, in_template: bool, seen: &mut Vec<String>) -> Result<(), String> {
        if seen.iter().any(|id| id == &component.id) {
            return Err(format!(
                "the component `{}` is in a cycle: a tree is a tree and not a loop",
                component.id
            ));
        }
        seen.push(component.id.clone());
        scan_reserved(&component.json, in_template, &component.id)?;
        let template_here = self.template_of(component)?.is_some();
        for child in self.children_of(component)? {
            self.walk(child, in_template || template_here, seen)?;
        }
        Ok(())
    }
}

/// Whether a path is a **relative** path: a non-empty path with no
/// leading `/` whose steps are a valid JSON Pointer once an item's path
/// is put in front of it. A relative path is only valid inside a
/// template's scope.
fn is_relative_path(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && craftkit_a2ui::model::is_path(&format!("/{path}"))
}

/// Read one **template** child list, or nothing if the value is not an
/// object.
///
/// A template is `{ "path": …, "componentId": … }` and nothing else: an
/// unknown member, a missing or non-string member and a path that is not
/// a JSON Pointer are all refused by name.
fn template_of_value(value: &Json, id: &str) -> Result<Option<Template>, String> {
    let Some(object) = value.as_object() else {
        return Ok(None);
    };
    for key in object.keys() {
        if key != "path" && key != "componentId" {
            return Err(format!(
                "the template children of the component `{id}` have a member `{key}` that is not one of theirs"
            ));
        }
    }
    let path = object
        .get("path")
        .and_then(Json::as_str)
        .ok_or_else(|| format!("the template children of the component `{id}` name no path"))?;
    let component_id =
        object.get("componentId").and_then(Json::as_str).filter(|name| !name.is_empty()).ok_or_else(
            || format!("the template children of the component `{id}` name no template component"),
        )?;
    if !craftkit_a2ui::model::is_path(path) {
        return Err(format!("the template path `{path}` of the component `{id}` is not a path"));
    }
    craftkit_a2ui::names::check(component_id)?;
    Ok(Some(Template { path: path.to_string(), component_id: component_id.to_string() }))
}

/// Scan a component's json for a **reserved** `@` call.
///
/// The `@` namespace is the protocol's: `@index` is its one function
/// here, and it is only available inside a template. Any other `@` call
/// is refused, and so is `@index` outside a template.
fn scan_reserved(value: &Json, in_template: bool, component: &str) -> Result<(), String> {
    match value {
        Json::Object(map) => {
            if let Some(Json::String(path)) = map.get("@path") {
                let valid = craftkit_a2ui::model::is_path(path) || (in_template && is_relative_path(path));
                if !valid {
                    return Err(format!(
                        "the component `{component}` is a binding to a path that is not a path: `{path}`"
                    ));
                }
            }
            if let Some(Json::String(name)) = map.get("@call")
                && name.starts_with('@')
            {
                if name != "@index" {
                    return Err(format!(
                        "the component `{component}` calls the reserved function `{name}`, and the layer implements no such function"
                    ));
                }
                if !in_template {
                    return Err(format!(
                        "the component `{component}` calls the reserved function `@index` outside a template"
                    ));
                }
            }
            for value in map.values() {
                scan_reserved(value, in_template, component)?;
            }
            Ok(())
        }
        Json::Array(items) => {
            for value in items {
                scan_reserved(value, in_template, component)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// What a **prop** must be.
///
/// The props are a2ui's own, and the catalogue says what each one is.
/// The plugin checks them **when the tree is applied**, so that a
/// payload that does not fit is **refused** — and not drawn as nothing.
#[derive(Debug, Clone, Copy)]
enum Prop {
    /// A dynamic value: a literal, a binding or a call.
    Dynamic,
    /// A dynamic **boolean**: a boolean literal, a binding or a call.
    DynamicBool,
    /// An **icon's name**: a path, a shape, a binding or a call.
    IconName,
    /// A dynamic value that must be a **binding**.
    ///
    /// The layer narrows `TextField`'s value to a binding: a literal has
    /// nowhere to live, and the tree does not hold a second copy of it.
    Binding,
    /// A text, and the **names** it may be.
    OneOf(&'static [&'static str]),
    /// A number: the weight.
    Number,
    /// The **children** of a container.
    Children,
    /// The **one child** of a container.
    Child,
    /// An **action**: an event, or a function call.
    Action,
}

/// The props of every component the layer draws.
///
/// The names are the layer's table (`craftkit_a2ui::defs`), and this is
/// what each one must be. A property a component does not have is
/// **refused**: the published schema says `additionalProperties: false`,
/// and a schema the tree does not keep is a schema that lies.
const PROPS: &[(&str, &[(&str, Prop)])] = &[
    (
        "Text",
        &[("text", Prop::Dynamic), ("variant", Prop::OneOf(&["caption", "body"])), ("weight", Prop::Number)],
    ),
    (
        "Image",
        &[
            ("url", Prop::Dynamic),
            ("description", Prop::Dynamic),
            ("fit", Prop::OneOf(&["contain", "cover", "fill", "none", "scaleDown"])),
            (
                "variant",
                Prop::OneOf(&["icon", "avatar", "smallFeature", "mediumFeature", "largeFeature", "header"]),
            ),
            ("weight", Prop::Number),
        ],
    ),
    ("Icon", &[("name", Prop::IconName), ("weight", Prop::Number)]),
    (
        "Row",
        &[
            ("children", Prop::Children),
            (
                "justify",
                Prop::OneOf(&[
                    "center",
                    "end",
                    "spaceAround",
                    "spaceBetween",
                    "spaceEvenly",
                    "start",
                    "stretch",
                ]),
            ),
            ("align", Prop::OneOf(&["start", "center", "end", "stretch"])),
            ("weight", Prop::Number),
        ],
    ),
    (
        "Column",
        &[
            ("children", Prop::Children),
            (
                "justify",
                Prop::OneOf(&[
                    "center",
                    "end",
                    "spaceAround",
                    "spaceBetween",
                    "spaceEvenly",
                    "start",
                    "stretch",
                ]),
            ),
            ("align", Prop::OneOf(&["start", "center", "end", "stretch"])),
            ("weight", Prop::Number),
        ],
    ),
    (
        "List",
        &[
            ("children", Prop::Children),
            ("direction", Prop::OneOf(&["vertical", "horizontal"])),
            ("align", Prop::OneOf(&["start", "center", "end", "stretch"])),
            ("weight", Prop::Number),
        ],
    ),
    ("Card", &[("child", Prop::Child), ("weight", Prop::Number)]),
    ("Divider", &[("axis", Prop::OneOf(&["horizontal", "vertical"])), ("weight", Prop::Number)]),
    (
        "Button",
        &[
            ("child", Prop::Child),
            ("variant", Prop::OneOf(&["default", "primary", "borderless"])),
            ("action", Prop::Action),
            ("weight", Prop::Number),
        ],
    ),
    ("CheckBox", &[("label", Prop::Dynamic), ("value", Prop::DynamicBool), ("weight", Prop::Number)]),
    (
        "TextField",
        &[
            ("label", Prop::Dynamic),
            ("value", Prop::Binding),
            ("placeholder", Prop::Dynamic),
            ("variant", Prop::OneOf(&["longText", "number", "shortText", "obscured"])),
            ("weight", Prop::Number),
        ],
    ),
];

/// The names of a2ui's own **components**: the discriminator and the
/// id are not props.
const OWN: &[&str] = &["component", "id"];

/// The props a component **must** be given.
///
/// The published schema says which they are, and the tree keeps what
/// it publishes: a component that is missing one is **refused**, and
/// not drawn as nothing. The list here is the row's own — and the
/// plugin's own test says that it agrees with the published schema.
const REQUIRED: &[(&str, &[&str])] = &[
    ("Text", &["text"]),
    ("Image", &["url"]),
    ("Icon", &["name"]),
    ("Row", &["children"]),
    ("Column", &["children"]),
    ("List", &["children"]),
    ("Card", &["child"]),
    ("Button", &["child"]),
    ("Divider", &[]),
    ("CheckBox", &["label"]),
    ("TextField", &["label"]),
];

/// Check the **props** of a component.
///
/// Every prop is checked against what the catalogue says it is, and a
/// prop the component does not have is refused.
fn check_props(component: &Component) -> Result<(), String> {
    let Some((_, props)) = PROPS.iter().find(|(kind, _)| *kind == component.kind) else {
        return Err(format!("the component `{}` is not one this layer draws", component.kind));
    };
    let Some(object) = component.json.as_object() else {
        return Err(format!("the component `{}` is not a tree of its own", component.id));
    };
    // The props it **must** be given: the tree keeps what it publishes.
    let required = REQUIRED
        .iter()
        .find(|(kind, _)| *kind == component.kind)
        .map(|(_, required)| *required)
        .unwrap_or(&[]);
    for prop in required {
        if !object.contains_key(*prop) {
            return Err(format!(
                "the component `{}` has no `{prop}`, and the published schema says it must",
                component.id
            ));
        }
    }
    for (name, value) in object {
        if OWN.contains(&name.as_str()) {
            continue;
        }
        // Every property name an agent supplies is a name, and a key in
        // the reserved `@` namespace is one the protocol recognizes.
        if name.starts_with('@') {
            craftkit_a2ui::names::check_key(name)?;
        } else {
            craftkit_a2ui::names::check(name)?;
        }
        // `@checks` is the `Checkable` definition's property, and only the
        // three checkable components carry it. The rules are read here, so
        // a malformed rule is refused when the tree is applied rather than
        // ignored.
        if name == "@checks" {
            if !matches!(component.kind.as_str(), "Button" | "CheckBox" | "TextField") {
                return Err(format!("the component `{}` has no property `{name}`", component.kind));
            }
            craftkit_a2ui::checks::rules(value).map_err(|error| {
                format!("the `@checks` of the component `{}` is malformed: {error}", component.id)
            })?;
            continue;
        }
        let Some((_, prop)) = props.iter().find(|(prop, _)| prop == name) else {
            return Err(format!("the component `{}` has no property `{name}`", component.kind));
        };
        check_prop(component, name, *prop, value)?;
    }
    Ok(())
}

/// Check one **prop** against what it must be.
fn check_prop(component: &Component, name: &str, prop: Prop, value: &Json) -> Result<(), String> {
    let refused = |what: &str| format!("the `{name}` of the component `{}` is {what}", component.id);
    match prop {
        Prop::Dynamic | Prop::DynamicBool | Prop::IconName => {
            let object = match value {
                Json::Object(object) => object,
                Json::String(text) if !matches!(prop, Prop::DynamicBool) => {
                    // An icon's name is a **path** and not a name: the
                    // fifty-nine built-in names are a narrowing, and a
                    // name the tree cannot draw is drawn as nothing.
                    if matches!(prop, Prop::IconName) && craftkit_sdk::svgpath::read_path(text).is_err() {
                        return Err(refused("a name that is not a path"));
                    }
                    return Ok(());
                }
                Json::Bool(_) if matches!(prop, Prop::DynamicBool) => return Ok(()),
                _ => return Err(refused("not a dynamic value")),
            };
            // An icon's name may be a **shape**: an object with an
            // `svgPath` in it, which is what a2ui's catalogue
            // publishes — and the shape must be a path, because a name
            // the tree cannot draw is a name that would be drawn as
            // nothing.
            if matches!(prop, Prop::IconName) && object.contains_key("svgPath") {
                let path = object.get("svgPath").and_then(Json::as_str).unwrap_or_default();
                if craftkit_sdk::svgpath::read_path(path).is_err() {
                    return Err(refused("a shape that is not a path"));
                }
                return Ok(());
            }
            let has_path = object.contains_key("@path");
            let has_call = object.contains_key("@call");
            match (has_path, has_call) {
                (true, false) => {
                    let path = object.get("@path").and_then(Json::as_str).unwrap_or_default();
                    // A **relative** path is allowed inside a template and
                    // refused outside it; `scan_reserved` does the
                    // scope-aware check, so here it only has to be a path
                    // of one of the two shapes.
                    if !craftkit_a2ui::model::is_path(path) && !is_relative_path(path) {
                        return Err(refused("a binding to a path that is not a path"));
                    }
                    Ok(())
                }
                (false, true) => {
                    let call = object.get("@call").and_then(Json::as_str).unwrap_or_default();
                    // A call's function name is a name, and the one
                    // reserved function is `@index`.
                    craftkit_a2ui::names::check_function(call)?;
                    if let Some(args) = object.get("args").and_then(Json::as_object) {
                        for argument in args.keys() {
                            craftkit_a2ui::names::check(argument)?;
                        }
                    }
                    // A **reserved** `@` call is checked by `scan_reserved`,
                    // which knows whether the component is inside a
                    // template; a catalog call must be in the table.
                    if !call.starts_with('@') && craftkit_a2ui::functions::by_name(call).is_none() {
                        return Err(refused("a call to a function that is not in the table"));
                    }
                    Ok(())
                }
                _ => Err(refused("neither a binding nor a call")),
            }
        }
        Prop::Binding => {
            let Some(object) = value.as_object() else { return Err(refused("not a binding")) };
            let Some(path) = object.get("@path").and_then(Json::as_str) else {
                return Err(refused("not a binding"));
            };
            if !craftkit_a2ui::model::is_path(path) && !is_relative_path(path) {
                return Err(refused("a binding to a path that is not a path"));
            }
            Ok(())
        }
        Prop::OneOf(names) => {
            let Some(text) = value.as_str() else { return Err(refused("not a text")) };
            if !names.contains(&text) {
                return Err(refused(&format!("a `{text}` that is not one of its names")));
            }
            Ok(())
        }
        Prop::Number => match value {
            Json::Number(number) => match number.as_f64() {
                // A weight of **nothing** is a child that is not drawn:
                // and a child that is not drawn is a child the tree
                // does not show and does not say.
                Some(number) if number.is_finite() && number > 0.0 => Ok(()),
                _ => Err(refused("not a weight")),
            },
            Json::String(text) => match text.parse::<f64>() {
                Ok(number) if number.is_finite() && number > 0.0 => Ok(()),
                _ => Err(refused("not a weight")),
            },
            _ => Err(refused("not a weight")),
        },
        Prop::Children => {
            if value.is_object() {
                template_of_value(value, &component.id)?;
                return Ok(());
            }
            let Some(items) = value.as_array() else { return Err(refused("not a list of ids")) };
            for item in items {
                if item.as_str().is_none() {
                    return Err(refused("not a list of ids"));
                }
            }
            Ok(())
        }
        Prop::Child => {
            if value.as_str().is_none() {
                return Err(refused("not the id of a child"));
            }
            Ok(())
        }
        Prop::Action => {
            let Some(object) = value.as_object() else { return Err(refused("not an action")) };
            let event = object.get("event");
            let call = object.get("functionCall");
            match (event, call) {
                (Some(event), None) => {
                    // An **event** names what happened.
                    let name = event
                        .get("name")
                        .and_then(Json::as_str)
                        .filter(|name| !name.is_empty())
                        .ok_or_else(|| refused("an event that names nothing"))?;
                    let _ = name;
                    Ok(())
                }
                (None, Some(call)) => {
                    // A **call** names a function in the layer's table.
                    let name = call
                        .get("@call")
                        .and_then(Json::as_str)
                        .filter(|name| !name.is_empty())
                        .ok_or_else(|| refused("a call that names no function"))?;
                    craftkit_a2ui::names::check_function(name)?;
                    if let Some(args) = call.get("args").and_then(Json::as_object) {
                        for argument in args.keys() {
                            craftkit_a2ui::names::check(argument)?;
                        }
                    }
                    if !name.starts_with('@') && craftkit_a2ui::functions::by_name(name).is_none() {
                        return Err(refused("a call to a function that is in neither table"));
                    }
                    Ok(())
                }
                _ => Err(refused("neither an event nor a function call")),
            }
        }
    }
}

/// The **kind** a component is drawn as.
///
/// The a2ui name is `Text`, and a craftkit kind is dotted and lower
/// case: so the kind is `a2ui.text`.
pub fn component_kind(a2ui_name: &str) -> String {
    format!("a2ui.{}", a2ui_name.to_lowercase())
}

/// Whether a **kind** is a component's kind.
///
/// The surface's own kind is not one, and neither is a mirror's: the
/// surface's children are the tree, and a mirror is a value.
pub fn is_component_kind(kind: &str) -> bool {
    PROPS.iter().any(|(name, _)| component_kind(name) == kind)
}

/// The **height** of a line of text, in the world's units.
///
/// The tree's own text is drawn at twelve units, and a caption at
/// eight: so a line of text is as tall as the text in it.
const TEXT_HEIGHT: f64 = 12.0;

/// The **cross size** a child asks for, across the axis it is stacked
/// on.
///
/// A child has no size of its own in this tree, except for the two
/// whose size the tree knows: a **text** is as tall as the text in it,
/// and a **divider** is a line. So a child asks for the whole cross
/// axis — and a text in a row asks for its own height, and the
/// alignment then has something to align.
///
/// The size is never larger than the box: the box is the room there
/// is, and a child that asks for more room than there is takes what
/// there is.
fn cross_of(direction: Direction, kind: &str, cross: f64) -> f64 {
    match (direction, kind) {
        (Direction::Horizontal, "Text") => TEXT_HEIGHT.min(cross),
        (Direction::Horizontal, "Divider") => 1.0_f64.min(cross),
        _ => cross,
    }
}

/// The props a component **must** be given, by their a2ui names.
///
/// The list the tree refuses a component without — and the plugin's own
/// test says that it agrees with the published schema.
pub fn required_of(component: &str) -> Vec<String> {
    REQUIRED
        .iter()
        .find(|(kind, _)| *kind == component)
        .map(|(_, required)| required.iter().map(|prop| prop.to_string()).collect())
        .unwrap_or_default()
}

/// The **places** of a container's children, inside the container's own
/// box.
///
/// The box is divided by **weight**: every child takes a share of the
/// space, in proportion to the weight it asks for, and a child that
/// asks for nothing takes an equal share. The division fills the box,
/// so no child overflows it and none is left out.
///
/// The **direction** says which way the box runs, and the
/// **justification** and the **alignment** are the container's own —
/// the layer refuses a name it does not know.
///
/// And there is one **narrowing**, and it is written down: the box is
/// divided exactly, so there is no spare space for the justification
/// to distribute — a child that grew took it all. The alignment still
/// has something to align: a child has no size of its own here, except
/// for the two whose size the tree knows, and the alignment moves those
/// along the cross axis.
pub fn places(
    tree: &Tree,
    container: &Component,
    box_: Rect,
    children: &[&Component],
) -> Result<Vec<Rect>, String> {
    let mut laid: Vec<(f64, String)> = Vec::with_capacity(children.len());
    for child in children {
        laid.push((tree.weight_of(child)?, child.kind.clone()));
    }
    places_for(tree, container, box_, &laid)
}

/// The **places** of a set of children, each given by its weight and its
/// a2ui kind.
///
/// This is the expansion's own layout: a template generates instances of
/// the same template component, and the layout needs their weights and
/// kinds, not the tree's single definition.
pub fn places_for(
    tree: &Tree,
    container: &Component,
    box_: Rect,
    children: &[(f64, String)],
) -> Result<Vec<Rect>, String> {
    let direction = tree.direction_of(container)?;
    let justify = tree.justify_of(container)?;
    let align = tree.align_of(container)?;
    let (size, cross) = match direction {
        Direction::Horizontal => (box_.w, box_.h),
        Direction::Vertical => (box_.h, box_.w),
    };
    let mut laid: Vec<Child> = Vec::with_capacity(children.len());
    for (weight, kind) in children {
        laid.push(Child { weight: Some(*weight), size: 0.0, cross: cross_of(direction, kind, cross) });
    }
    let arrangement = arrange(direction, justify, align, size, cross, &laid)?;
    // The arrangement is in the box's **own** coordinates, and the box
    // has a place of its own: the places are the box's, moved to where
    // the box is.
    Ok(arrangement
        .rects
        .iter()
        .map(|rect| Rect::new(box_.x + rect.x, box_.y + rect.y, rect.w, rect.h))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftkit_sdk::serde_json::json;

    /// A tree of two components: a root column and a text.
    fn tree() -> Json {
        json!([
            { "component": "Column", "id": "root", "children": ["t1"] },
            { "component": "Text", "id": "t1", "text": "hello" },
        ])
    }

    /// A tree is read.
    #[test]
    fn a_tree_is_read() {
        let tree = Tree::parse(&tree()).expect("the tree is read");
        assert_eq!(tree.components().len(), 2);
        assert_eq!(tree.root().id, ROOT_ID);
        assert_eq!(tree.root().kind, "Column");
    }

    /// A payload that is not a list is **refused**.
    #[test]
    fn a_payload_that_is_not_a_list_is_refused() {
        let error = Tree::parse(&json!({ "component": "Text" })).expect_err("the payload is refused");
        assert!(error.contains("not a list"), "{error}");
    }

    /// A component with no id is **refused**.
    #[test]
    fn a_component_with_no_id_is_refused() {
        let error =
            Tree::parse(&json!([{ "component": "Text", "text": "hello" }])).expect_err("it is refused");
        assert!(error.contains("no id"), "{error}");
    }

    /// Two components with one id are **refused**.
    #[test]
    fn two_components_with_one_id_are_refused() {
        let payload = json!([
            { "component": "Column", "id": "root", "children": ["t1"] },
            { "component": "Text", "id": "t1", "text": "a" },
            { "component": "Text", "id": "t1", "text": "b" },
        ]);
        let error = Tree::parse(&payload).expect_err("it is refused");
        assert!(error.contains("used by two"), "{error}");
    }

    /// A tree with no root is **refused**.
    #[test]
    fn a_tree_with_no_root_is_refused() {
        let payload = json!([{ "component": "Text", "id": "t1", "text": "a" }]);
        let error = Tree::parse(&payload).expect_err("it is refused");
        assert!(error.contains("root"), "{error}");
    }

    /// A child that names nothing is **refused**.
    #[test]
    fn a_child_that_names_nothing_is_refused() {
        let payload = json!([{ "component": "Column", "id": "root", "children": ["nope"] }]);
        let error = Tree::parse(&payload).expect_err("it is refused");
        assert!(error.contains("nope"), "{error}");
    }

    /// A component that no parent holds is **refused**.
    #[test]
    fn a_component_that_no_parent_holds_is_refused() {
        let payload = json!([
            { "component": "Column", "id": "root", "children": [] },
            { "component": "Text", "id": "t1", "text": "a" },
        ]);
        let error = Tree::parse(&payload).expect_err("it is refused");
        assert!(error.contains("no parent"), "{error}");
    }

    /// A component the layer refuses is **refused**, and says why.
    #[test]
    fn a_component_the_layer_refuses_is_refused() {
        let payload = json!([{ "component": "Video", "id": "root" }]);
        let error = Tree::parse(&payload).expect_err("it is refused");
        assert!(error.contains("media"), "{error}");
    }

    /// A **template** child list is **read**: its path and its template
    /// component are kept.
    #[test]
    fn a_template_child_list_is_read() {
        let payload = json!([
            { "component": "Column", "id": "root", "children": { "componentId": "t1", "path": "/x" } },
            { "component": "Text", "id": "t1", "text": "a" },
        ]);
        let tree = Tree::parse(&payload).expect("the template is read");
        let template = tree.template_of(tree.root()).expect("it is read").expect("it is a template");
        assert_eq!(template.path, "/x");
        assert_eq!(template.component_id, "t1");
    }

    /// A **malformed weight** is **refused**.
    #[test]
    fn a_malformed_weight_is_refused() {
        let payload = json!([
            { "component": "Column", "id": "root", "children": ["t1"] },
            { "component": "Text", "id": "t1", "text": "a", "weight": "heavy" },
        ]);
        let error = Tree::parse(&payload).expect_err("the weight is refused");
        assert!(error.contains("weight"), "{error}");
    }

    /// A **weight** that is a number is read.
    #[test]
    fn a_weight_that_is_a_number_is_read() {
        let payload = json!([
            { "component": "Column", "id": "root", "children": ["t1"] },
            { "component": "Text", "id": "t1", "text": "a", "weight": 2 },
        ]);
        let tree = Tree::parse(&payload).expect("the tree is read");
        let child = tree.by_id("t1").expect("the child is there");
        assert_eq!(tree.weight_of(child).expect("the weight is read"), 2.0);
    }

    /// The **places** divide the box, and no child overflows it.
    #[test]
    fn the_places_divide_the_box() {
        let tree = Tree::parse(&tree()).expect("the tree is read");
        let root = tree.root();
        let children = tree.children_of(root).expect("the children are there");
        let box_ = Rect::new(10.0, 20.0, 100.0, 50.0);
        let places = places(&tree, root, box_, &children).expect("the places are worked out");
        assert_eq!(places.len(), 1);
        assert_eq!(places[0], Rect::new(10.0, 20.0, 100.0, 50.0));
    }

    /// Two children **share** the box, and neither overflows it.
    #[test]
    fn two_children_share_the_box() {
        let payload = json!([
            { "component": "Row", "id": "root", "children": ["t1", "t2"] },
            { "component": "Text", "id": "t1", "text": "a" },
            { "component": "Text", "id": "t2", "text": "b" },
        ]);
        let tree = Tree::parse(&payload).expect("the tree is read");
        let root = tree.root();
        let children = tree.children_of(root).expect("the children are there");
        let places = places(&tree, root, Rect::new(0.0, 0.0, 100.0, 20.0), &children)
            .expect("the places are worked out");
        assert!((places[0].w - 50.0).abs() < 0.001, "{}", places[0].w);
        assert!((places[1].w - 50.0).abs() < 0.001, "{}", places[1].w);
        assert_eq!(places[1].x, 50.0);
    }
}
