//! The **template child list** — children generated once per item of a
//! data-model list, with `@index` naming the item.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

// The plugin's anchor, held by the test: without it the linker drops the
// plugin's items and the registry is empty.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_a2ui::CRAFTKIT_PLUGIN_ANCHOR;

/// A session over the plugin's ecosystem.
fn session() -> Session {
    let ecosystem = Ecosystem::from_inventory().expect("the ecosystem is built");
    ecosystem.session()
}

/// A surface, made.
fn surface(session: &mut Session, id: &str) {
    session.execute("a2ui.surface.create", &json!({ "surface_id": id })).expect("the surface is made");
}

/// Give a surface an **initial model**.
fn seed(session: &mut Session, id: &str, model: Json) {
    session
        .execute("a2ui.data.set", &json!({ "surface_id": id, "path": "", "value": model }))
        .expect("the model is seeded");
}

/// The **model** of a surface, as the document holds it.
fn model_of(session: &Session, id: &str) -> Json {
    let document = session.document();
    let surface = document
        .walk()
        .find(|node| node.kind == "a2ui.surface" && node.name == id)
        .expect("the surface is there");
    craftkit_a2ui::model::Model::from_json(surface.data.get("model").cloned().unwrap_or(json!({})))
        .root()
        .clone()
}

/// A tree with a template child list, applied once.
fn templated_tree() -> Json {
    json!([
        { "component": "Column", "id": "root", "children": ["title", "employee_list"] },
        { "component": "Text", "id": "title", "text": "Team" },
        {
            "component": "List",
            "id": "employee_list",
            "children": { "componentId": "employee_card", "path": "/employees" },
        },
        { "component": "Column", "id": "employee_card", "children": ["name_text", "index_text", "company_text"] },
        { "component": "Text", "id": "name_text", "text": { "@path": "name" } },
        { "component": "Text", "id": "index_text", "text": { "@call": "@index", "args": { "offset": 1 } } },
        { "component": "Text", "id": "company_text", "text": { "@path": "/company" } },
    ])
}

/// A template child list is generated **once per item** of the bound
/// path, with relative bindings resolved in the item's scope and
/// `@index` naming the item.
#[test]
fn a_template_child_list_is_generated_once_per_item_with_its_index() {
    let mut session = session();
    surface(&mut session, "s1");
    seed(
        &mut session,
        "s1",
        json!({
            "company": "Acme",
            "employees": [{ "name": "Alice" }, { "name": "Bob" }],
        }),
    );
    session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s1", "components": templated_tree() }))
        .expect("the template tree is applied");
    let document = session.document();
    let texts: Vec<&craftkit_sdk::Node> = document.walk().filter(|node| node.kind == "a2ui.text").collect();
    assert_eq!(texts.len(), 7, "the title and three texts for each of two items: {texts:?}");
    let card = document.walk().find(|node| node.name == "employee_card#/employees/0").expect("item zero");
    assert_eq!(card.kind, "a2ui.column");
    assert!(card.rect.is_some(), "a generated instance has a place");
    assert_eq!(card.children.len(), 3, "and its template children are under it");
    // The relative binding is joined to the item's path; the absolute one
    // is left alone.
    let name_zero =
        document.walk().find(|node| node.name == "name_text#/employees/0").expect("item zero's name");
    assert_eq!(name_zero.data["text"], json!({ "@path": "/employees/0/name" }), "{name_zero:?}");
    let name_one =
        document.walk().find(|node| node.name == "name_text#/employees/1").expect("item one's name");
    assert_eq!(name_one.data["text"], json!({ "@path": "/employees/1/name" }), "{name_one:?}");
    let company =
        document.walk().find(|node| node.name == "company_text#/employees/1").expect("item one's company");
    assert_eq!(company.data["text"], json!({ "@path": "/company" }), "an absolute path stays absolute");
    // `@index` names the item, with its offset.
    let index_zero =
        document.walk().find(|node| node.name == "index_text#/employees/0").expect("item zero's index");
    assert_eq!(index_zero.data["text"], json!(1), "the first item is 0, plus the offset 1");
    let index_one =
        document.walk().find(|node| node.name == "index_text#/employees/1").expect("item one's index");
    assert_eq!(index_one.data["text"], json!(2), "the second item is 1, plus the offset 1");
    // And the generated values resolve against the surface's model.
    let model = craftkit_a2ui::model::Model::from_json(model_of(&session, "s1"));
    assert_eq!(craftkit_a2ui::bindings::resolve_text(&model, &name_zero.data["text"]), Ok("Alice".into()));
    assert_eq!(craftkit_a2ui::bindings::resolve_text(&model, &name_one.data["text"]), Ok("Bob".into()));
}

/// A template path that does **not** resolve to a list is refused, and a
/// malformed template is refused when the tree is read.
#[test]
fn a_template_path_that_does_not_resolve_to_a_list_is_refused() {
    let mut session = session();
    surface(&mut session, "s2");
    seed(&mut session, "s2", json!({ "employees": { "name": "Alice" } }));
    let error = session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s2", "components": templated_tree() }))
        .expect_err("a path that is not a list is refused");
    let message = error.to_string();
    assert!(message.contains("/employees"), "{message}");
    assert!(message.contains("not a list"), "{message}");
    // A path that is not in the model is refused too.
    let missing = json!([
        { "component": "List", "id": "root", "children": { "componentId": "card", "path": "/missing" } },
        { "component": "Column", "id": "card", "children": ["t"] },
        { "component": "Text", "id": "t", "text": "x" },
    ]);
    let error = session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s2", "components": missing }))
        .expect_err("a path that is not there is refused");
    assert!(error.to_string().contains("/missing"), "{error}");
    // A template shape the schema does not allow is refused when read.
    for (children, expected) in [
        (json!({ "componentId": "card", "path": "not/a/pointer" }), "not a path"),
        (json!({ "componentId": "card" }), "name no path"),
        (json!({ "path": "/employees" }), "no template component"),
        (json!({ "componentId": "card", "path": "/employees", "extra": 1 }), "extra"),
        (json!({ "componentId": "nope", "path": "/employees" }), "nope"),
    ] {
        let tree = json!([
            { "component": "List", "id": "root", "children": children },
            { "component": "Column", "id": "card", "children": ["t"] },
            { "component": "Text", "id": "t", "text": "x" },
        ]);
        let error = session
            .execute("a2ui.surface.apply", &json!({ "surface_id": "s2", "components": tree }))
            .expect_err("a malformed template is refused");
        assert!(error.to_string().contains(expected), "{expected}: {error}");
    }
}

/// The reserved `@` names are **still refused**: `@index` only works
/// inside a template, and any other `@` call is refused everywhere.
#[test]
fn the_reserved_at_names_are_still_refused() {
    let mut session = session();
    surface(&mut session, "s3");
    seed(&mut session, "s3", json!({ "employees": [{ "name": "Alice" }] }));
    // `@index` outside a template is refused.
    let outside = json!([
        { "component": "Column", "id": "root", "children": ["t"] },
        { "component": "Text", "id": "t", "text": { "@call": "@index" } },
    ]);
    let error = session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s3", "components": outside }))
        .expect_err("@index outside a template is refused");
    let message = error.to_string();
    assert!(message.contains("@index"), "{message}");
    assert!(message.contains("outside a template"), "{message}");
    // Another reserved name inside a template is refused too.
    let other = json!([
        { "component": "List", "id": "root", "children": { "componentId": "card", "path": "/employees" } },
        { "component": "Column", "id": "card", "children": ["t"] },
        { "component": "Text", "id": "t", "text": { "@call": "@other" } },
    ]);
    let error = session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s3", "components": other }))
        .expect_err("another reserved name is refused");
    let message = error.to_string();
    assert!(message.contains("reserved"), "{message}");
    assert!(message.contains("@other"), "{message}");
}

/// The tree applies the identifier rules to the names it reads: an id, a
/// component type, a property, a function call and a reserved `@` key are
/// refused **by name**, and never renamed.
#[test]
fn the_identifier_rules_are_applied_to_the_trees_names() {
    let mut session = session();
    surface(&mut session, "s4");
    for (expected, tree) in [
        ("user-card", json!([{ "component": "Text", "id": "user-card", "text": "x" }])),
        ("Text-Card", json!([{ "component": "Text-Card", "id": "root", "text": "x" }])),
        ("Surface", json!([{ "component": "Surface", "id": "root" }])),
        ("user-card", json!([{ "component": "Text", "id": "root", "user-card": "x", "text": "x" }])),
        ("@foo", json!([{ "component": "Text", "id": "root", "@foo": 1, "text": "x" }])),
        (
            "format-string",
            json!([{ "component": "Text", "id": "root", "text": { "@call": "format-string", "args": {} } }]),
        ),
    ] {
        let error = session
            .execute("a2ui.surface.apply", &json!({ "surface_id": "s4", "components": tree }))
            .expect_err("a name that does not fit is refused");
        let message = error.to_string();
        assert!(message.contains(expected), "the refusal names `{expected}`: {message}");
    }
}

/// The composition is the **catalogue's** table: a component placed under
/// a parent the `allowedParents` table does not allow is refused, by name.
#[test]
fn a_component_under_an_unallowed_parent_is_refused() {
    let mut session = session();
    surface(&mut session, "s5");
    // A `Button`'s one child is its label — a Text or an Icon — and a
    // Column is not one.
    let bad = json!([
        { "component": "Button", "id": "root", "child": "c1" },
        { "component": "Column", "id": "c1", "children": [] },
    ]);
    let error = session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s5", "components": bad }))
        .expect_err("a Column is not allowed under a Button");
    let message = error.to_string();
    assert!(message.contains("c1"), "the refusal names the component: {message}");
    assert!(message.contains("Column"), "{message}");
    assert!(message.contains("Button"), "{message}");
    // The label is allowed, and the old rules still hold: a Text under a
    // Button is drawn.
    let good = json!([
        { "component": "Button", "id": "root", "child": "t1" },
        { "component": "Text", "id": "t1", "text": "press" },
    ]);
    session
        .execute("a2ui.surface.apply", &json!({ "surface_id": "s5", "components": good }))
        .expect("a Text is the Button's child");
}
