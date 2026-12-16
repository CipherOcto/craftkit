//! The **identifier rules** — UAX #31, and the reserved `@` namespace.
//!
//! # What the specification says
//!
//! The protocol's *Catalog Entity Naming Rules*
//! (`specification/v1_0/docs/a2ui_protocol.md:550`) say that every catalog
//! entity identifier — a **component name**, a **function name**, an
//! **argument or property name** — and every **component instance id**
//! (`ComponentId`) follows [Unicode Standard Annex #31][uax31]:
//!
//! 1. a name begins with a character in `XID_Start` or an underscore;
//! 2. a name does not begin with a decimal digit;
//! 3. a name contains no whitespace and no `Pattern_Syntax` or
//!    `Pattern_White_Space` character, other than an underscore;
//! 4. the component type name `Surface` is reserved for the canonical
//!    surface container, and a catalog does not define one.
//!
//! The same text reserves the **single-`@` namespace** for the protocol's
//! own keys (`a2ui_protocol.md:1258`): a key that begins with one `@` and
//! is not one the protocol recognizes is refused, and a literal key that
//! begins with `@` is written with the prefix **doubled** (`@@path`). A
//! catalog does not define a function whose name begins with `@`: the
//! one reserved system function is `@index`.
//!
//! # What is not renamed
//!
//! A name that does not fit is **refused by name**, and never rewritten
//! into a name that fits: `user-card` is an error, and not `user_card`.
//!
//! # The property classes, without a table
//!
//! The crate has no dependency to carry the Unicode tables, so the
//! property classes are the standard library's closest predicates: a
//! starting character is `_` or one the standard library calls
//! alphabetic, and a continuing character is `_` or one it calls
//! alphanumeric. That covers every ASCII name, refuses every whitespace
//! and symbol by construction, and leaves the exact Unicode `XID_Start`
//! boundary to the open question the plan names.
//!
//! [uax31]: https://www.unicode.org/reports/tr31/

use craftkit_sdk::serde_json::Value as Json;

/// The most characters a name may have.
pub const MAX_IDENTIFIER_CHARS: usize = 256;

/// The component type name the protocol reserves for the canonical
/// surface container.
pub const RESERVED_COMPONENT: &str = "Surface";

/// The **single-`@` keys** the protocol recognizes: the component
/// envelope mixins and the dynamic-value directives.
pub const DIRECTIVES: &[&str] = &["@catalogId", "@accessibility", "@metadata", "@checks", "@path", "@call"];

/// Whether a name fits the specification's identifier rules.
pub fn is_name(name: &str) -> bool {
    check(name).is_ok()
}

/// Check a **name** against the specification's identifier rules.
///
/// A refusal names the offending name and the rule it broke.
pub fn check(name: &str) -> Result<(), String> {
    let count = name.chars().count();
    if count == 0 {
        return Err("the empty string is not a name".to_string());
    }
    if count > MAX_IDENTIFIER_CHARS {
        return Err(format!(
            "the name is {count} characters long, and the most a name may have is {MAX_IDENTIFIER_CHARS}"
        ));
    }
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return Err("the empty string is not a name".to_string());
    };
    if first == '@' {
        return Err(format!("the name `{name}` is in the reserved `@` namespace"));
    }
    if first.is_numeric() {
        return Err(format!(
            "the name `{name}` begins with the digit `{first}`, and a name may not begin with a decimal digit"
        ));
    }
    if first != '_' && !first.is_alphabetic() {
        return Err(format!(
            "the name `{name}` begins with `{first}`, and a name begins with an XID_Start character or `_`"
        ));
    }
    for character in characters {
        if character == '_' || character.is_alphanumeric() {
            continue;
        }
        return Err(format!(
            "the name `{name}` contains `{character}`, and a name contains only XID_Continue characters"
        ));
    }
    Ok(())
}

/// Check a **component type name**: a name, and not the reserved
/// `Surface`.
pub fn check_component(name: &str) -> Result<(), String> {
    check(name)?;
    if name == RESERVED_COMPONENT {
        return Err(format!("the component name `{name}` is reserved for the canonical surface container"));
    }
    Ok(())
}

/// Check a **function name**: a name, or the one reserved system
/// function, `@index`.
pub fn check_function(name: &str) -> Result<(), String> {
    if name == "@index" {
        return Ok(());
    }
    if name.starts_with('@') {
        return Err(format!(
            "the function name `{name}` is in the reserved `@` namespace, and the one reserved function is `@index`"
        ));
    }
    check(name)
}

/// Check a **key** against the single-`@` directive rule.
///
/// A key that begins with one `@` is one of the protocol's own keys
/// ([`DIRECTIVES`]); a key that begins with `@@` is the escaped literal of
/// a key that begins with `@`; any other single-`@` key is refused by
/// name.
pub fn check_key(key: &str) -> Result<(), String> {
    if !key.starts_with('@') || key.starts_with("@@") {
        return Ok(());
    }
    if DIRECTIVES.contains(&key) {
        return Ok(());
    }
    Err(format!("the key `{key}` is in the reserved `@` namespace, and it is not one of the protocol's keys"))
}

/// Check every **name** an agent's component list supplies.
///
/// The names are: each component's `id` and its `component` type; the
/// name of each of its properties; the name of each function a call
/// names and each argument a call passes; the component a template points
/// at; and every `@` key, which must be one the protocol recognizes. A
/// nested plain object's keys are **data**, not names, and are left alone
/// — except that its `@` keys are held to the same directive rule.
pub fn check_components(components: &Json) -> Result<(), String> {
    let Some(items) = components.as_array() else {
        return Err("the component list is not a list".to_string());
    };
    for item in items {
        let Some(object) = item.as_object() else {
            return Err("a component is not an object of its own".to_string());
        };
        if let Some(id) = object.get("id").and_then(Json::as_str) {
            check(id)?;
        }
        if let Some(kind) = object.get("component").and_then(Json::as_str) {
            check_component(kind)?;
        }
        for (name, value) in object {
            if name == "id" || name == "component" {
                continue;
            }
            if name.starts_with('@') {
                check_key(name)?;
            } else {
                check(name)?;
            }
            check_value(value)?;
        }
    }
    Ok(())
}

/// Check every **name** an extensions map supplies: an extension's key is
/// a name and follows the identifier rules.
pub fn check_extensions(extensions: &Json) -> Result<(), String> {
    let Some(object) = extensions.as_object() else {
        return Err("the extensions are not an object".to_string());
    };
    for key in object.keys() {
        check(key)?;
    }
    Ok(())
}

/// Walk a value for the names inside it: a call's function name and its
/// arguments' names, a template's component id, and every key in the
/// reserved `@` namespace.
fn check_value(value: &Json) -> Result<(), String> {
    match value {
        Json::Object(object) => {
            for (key, inner) in object {
                if key.starts_with('@') {
                    check_key(key)?;
                }
                if key == "componentId"
                    && object.contains_key("path")
                    && let Some(id) = inner.as_str()
                {
                    check(id)?;
                }
                if key == "args"
                    && object.contains_key("@call")
                    && let Some(args) = inner.as_object()
                {
                    for argument in args.keys() {
                        check(argument)?;
                    }
                }
                check_value(inner)?;
            }
            if let Some(name) = object.get("@call").and_then(Json::as_str) {
                check_function(name)?;
            }
            Ok(())
        }
        Json::Array(items) => {
            for item in items {
                check_value(item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
