//! The **shapes** — the layer's re-derived schemas.
//!
//! The two narrowings are visible here: a branch the layer cannot
//! execute is a branch it must not publish.

use craftkit_a2ui::schema;
use craftkit_a2ui::serde_json::json;

/// The **two** narrowings are visible in the published schema, and the
/// branches the layer now executes are published.
#[test]
fn the_two_narrowings_are_visible() {
    // One: the `Icon` enum of built-in names is gone.
    let icon = schema::published("Icon", &["name", "weight"], &[None, None]);
    let branches = icon["properties"]["name"]["oneOf"].as_array().expect("it is a oneOf");
    assert_eq!(branches.len(), 2, "the 59-name branch is gone: {branches:?}");

    // The `ChildList` template branch is published: the plugin expands a
    // template once per item of the bound list.
    let child_list = schema::definition("ChildList").expect("the definition is there");
    let branches = child_list["oneOf"].as_array().expect("it is a oneOf");
    assert_eq!(branches.len(), 2, "the static and the template branch: {branches:?}");
    assert_eq!(branches[0]["type"], json!("array"));
    assert_eq!(branches[1]["type"], json!("object"));
    assert!(branches[1]["properties"].get("componentId").is_some(), "{branches:?}");
    assert!(branches[1]["properties"].get("path").is_some(), "{branches:?}");

    // The reserved `@index` branch is published too.
    let call = schema::definition("FunctionCall").expect("the definition is there");
    let text = call.to_string();
    assert!(text.contains("IndexSystemFunction"), "the reserved function is published: {text}");
    let index = schema::definition("IndexSystemFunction").expect("the definition is there");
    assert_eq!(index["properties"]["@call"]["const"], json!("@index"));

    // And `Checkable` publishes its `@checks`, because the layer evaluates
    // the check rules now.
    let checkable = schema::definition("Checkable").expect("the definition is there");
    assert!(
        checkable["properties"]["@checks"]["items"]["$ref"].as_str().is_some(),
        "the check rule is published: {checkable}"
    );

    // Two: the `TextField`'s `value` keeps only the binding branch.
    let field = schema::published(
        "TextField",
        &["label", "value", "placeholder", "variant", "weight"],
        &[Some("DynamicString"), Some("DynamicString"), Some("DynamicString"), None, None],
    );
    assert_eq!(
        field["allOf"][1]["properties"]["value"],
        json!({ "$ref": "#/$defs/DataBinding" }),
        "only the binding branch is published"
    );
}

/// The **discriminator** is stamped, and the **required** list holds it.
#[test]
fn the_discriminator_is_stamped() {
    let published = schema::published("Text", &["text"], &[Some("DynamicString")]);
    assert_eq!(published["properties"]["component"], json!({ "const": "Text" }));
    let required = published["required"].as_array().expect("there is a required list");
    assert_eq!(required[0], json!("component"));
}

/// The **row** decides the `required` list too: a prop the row calls
/// optional is optional, and the layer's own rule still holds.
#[test]
fn the_row_decides_what_is_required() {
    // The row says `variant` is optional — and the published schema
    // says so.
    let published = schema::published_with(
        "Text",
        &["text", "variant"],
        &[Some("DynamicString"), None],
        &[false, true],
        &[None, None],
    );
    let required = published["required"].as_array().expect("there is a required list");
    assert!(required.contains(&json!("text")), "{required:?}");
    assert!(!required.contains(&json!("variant")), "{required:?}");
}

/// And the layer's own rule still holds: a prop the layer calls
/// optional is optional whatever the row says.
#[test]
fn the_layers_own_rule_still_holds() {
    let published =
        schema::published_with("Text", &["text", "weight"], &[None, None], &[true, true], &[None, None]);
    let required = published["required"].as_array().expect("there is a required list");
    assert!(!required.contains(&json!("weight")), "the weight is optional: {required:?}");
}

/// The three **checkable** components keep their `allOf`, so that
/// `Checkable` is a definition the closure reaches.
#[test]
fn the_checkable_components_keep_their_all_of() {
    for component in ["Button", "CheckBox", "TextField"] {
        let published = schema::published(component, &["weight"], &[None]);
        let parts = published["allOf"].as_array().expect("it is an allOf");
        assert_eq!(parts.len(), 2, "{component} has two parts");
        assert_eq!(parts[0], json!({ "$ref": "#/$defs/Checkable" }));
    }
    // And the others do not.
    let published = schema::published("Text", &["text"], &[None]);
    assert!(published.get("allOf").is_none(), "Text has no allOf");
}

/// The properties of a published schema are found **wherever** they are.
#[test]
fn the_properties_are_found_wherever_they_are() {
    let published = schema::published("Button", &["child", "weight"], &[Some("Child"), None]);
    let properties = schema::properties_of(&published);
    assert!(properties.contains(&"child".to_string()), "the own part's properties");
    assert!(properties.contains(&"component".to_string()), "and the discriminator");
}

/// A prop with a **definition** is a `$ref`, and a plain prop is the
/// layer's own shape.
#[test]
fn a_prop_with_a_definition_is_a_ref() {
    let published = schema::published("Text", &["text", "variant"], &[Some("DynamicString"), None]);
    assert_eq!(published["properties"]["text"], json!({ "$ref": "#/$defs/DynamicString" }));
    assert_eq!(published["properties"]["variant"]["type"], json!("string"));
    assert_eq!(published["properties"]["variant"]["enum"], json!(["caption", "body"]));
}

/// The definitions the layer publishes are **fifteen**, and the
/// catalogue's own two are not among them.
#[test]
fn the_definitions_are_fifteen() {
    assert_eq!(schema::DEFINITIONS.len(), 15);
    // `anyFunction` is on the list, but the projection writes it.
    assert!(schema::definition("anyFunction").is_none(), "the projection writes it");
}

/// Every definition the layer publishes is **buildable**.
#[test]
fn every_definition_is_buildable() {
    for name in schema::DEFINITIONS {
        if *name == "anyFunction" {
            continue;
        }
        assert!(schema::definition(name).is_some(), "{name} is buildable");
    }
}
