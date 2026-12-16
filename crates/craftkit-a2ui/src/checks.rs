//! The **check rules** — `@checks`, evaluated against the data model.
//!
//! # What a check rule is
//!
//! The protocol gives the input controls and buttons a list of `@checks`
//! (`specification/v1_0/docs/a2ui_protocol.md:1112`): each rule is a
//! **condition** — a binding `{"@path": "…"}` or a function call
//! `{"@call": "…"}` — and an optional fallback `message`. The condition
//! evaluates to a [`ValidationResult`] or to a boolean, and **a failing
//! rule disables its control**.
//!
//! # The coercion rules
//!
//! The specification's three coercions are applied here
//! (`a2ui_protocol.md:1133`):
//!
//! 1. a [`ValidationResult`] resolved where a boolean is wanted is its
//!    `valid`;
//! 2. a boolean in a check condition is a passing result when true and a
//!    failing one when false, with the rule's own `message` as the
//!    fallback; and
//! 3. any value in a boolean position coerces by the table's own rule —
//!    a boolean as it is, a result's `valid`, the text `"true"` or
//!    `"false"` in any case, any other text `false`, zero `false` and any
//!    other number `true`, and nothing and everything else `false`.
//!
//! # What is evaluated
//!
//! The functions with `returnType: "validationResult"` — `required`,
//! `regex`, `length`, `numeric` and `email` — and the boolean combinators
//! `and`, `or` and `not` are evaluated here. They are declared in the
//! layer's function table as the agent's, and the check rule is the one
//! place the specification requires the **renderer** to run them. A call
//! to a function that returns neither a result nor a boolean is
//! **refused**, and so is a reserved name, an unknown name, an argument
//! the table does not name, a missing required argument, a call nested
//! deeper than [`MAX_CHECK_DEPTH`] and a malformed rule.
//!
//! # A binding that is not there
//!
//! Inside a check rule a binding to a path that is not there is **nothing**
//! (`null`) — the specification's own table coerces it to `false`, which is
//! why `required` can ask about a value that has not been written yet. A
//! path that is not a JSON Pointer is still refused by name.
//!
//! # The pattern language
//!
//! `regex` is matched by a small, bounded matcher in this module: the
//! pattern language is the common subset — literals, `.`, `^`, `$`,
//! character classes (`[a-z]`, `[^…]`, `\d`, `\w`, `\s` and their
//! negations), groups, alternation (`|`) and the quantifiers `*`, `+`,
//! `?`, `{m}`, `{m,}` and `{m,n}`. A group syntax it does not support
//! (`(?…`) is **refused by name** rather than read as something else, and
//! every match is bounded: a pattern of at most [`MAX_PATTERN_CHARS`] characters,
//! a value of at most [`MAX_PATTERN_INPUT`] characters, at most [`MAX_PATTERN_REPEAT`]
//! repetitions and at most [`MAX_PATTERN_WORK`] steps. A pattern that runs past a
//! bound is refused, not looped over.

use craftkit_sdk::serde_json::{Map as JsonMap, Value as Json, json};

use crate::bindings::Dynamic;
use crate::model::Model;

/// The most function calls a check rule may nest inside one another.
pub const MAX_CHECK_DEPTH: u8 = 16;

/// The most rules one `@checks` list may hold.
pub const MAX_CHECK_RULES: usize = 64;

/// The most characters a pattern may have.
pub const MAX_PATTERN_CHARS: usize = 256;

/// The most characters a value a pattern reads may have.
pub const MAX_PATTERN_INPUT: usize = 4096;

/// The most repetitions a `{m,n}` quantifier may name.
pub const MAX_PATTERN_REPEAT: usize = 1024;

/// The most steps one match may take.
pub const MAX_PATTERN_WORK: u32 = 100_000;

/// How serious a failing result is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The check failed, and the control is disabled.
    Error,
    /// The check failed, and it is a warning.
    Warning,
    /// The check failed, and it is information.
    Info,
}

impl Severity {
    /// The specification's own spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }

    /// A severity from its spelling.
    pub fn of(name: &str) -> Option<Severity> {
        match name {
            "error" => Some(Severity::Error),
            "warning" => Some(Severity::Warning),
            "info" => Some(Severity::Info),
            _ => None,
        }
    }
}

/// A **validation result**: what a check rule evaluates to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationResult {
    /// Whether the check passed.
    pub valid: bool,
    /// A machine-readable code, when the result carries one.
    pub code: Option<String>,
    /// The message a person reads, when the result carries one.
    pub message: Option<String>,
    /// How serious a failure is; `error` when the result says nothing.
    pub severity: Severity,
}

impl ValidationResult {
    /// A passing result.
    pub fn passing() -> Self {
        ValidationResult { valid: true, code: None, message: None, severity: Severity::Error }
    }

    /// A failing result, with the message the rule's fallback gives it.
    pub fn failing(message: Option<String>) -> Self {
        ValidationResult { valid: false, code: None, message, severity: Severity::Error }
    }

    /// Whether the check **holds**.
    pub fn holds(&self) -> bool {
        self.valid
    }

    /// The result, in the specification's own JSON shape.
    pub fn json(&self) -> Json {
        let mut object = JsonMap::new();
        object.insert("valid".to_string(), json!(self.valid));
        if let Some(code) = &self.code {
            object.insert("code".to_string(), json!(code));
        }
        if let Some(message) = &self.message {
            object.insert("message".to_string(), json!(message));
        }
        object.insert("severity".to_string(), json!(self.severity.as_str()));
        Json::Object(object)
    }

    /// Read a result from the specification's shape.
    ///
    /// A `valid` that is not a boolean is refused by name; the other three
    /// properties are optional and default as the specification says. The
    /// additional properties the specification permits are left alone.
    pub fn of_json(value: &Json) -> Result<ValidationResult, String> {
        let Some(object) = value.as_object() else {
            return Err("a validation result is an object".to_string());
        };
        let Some(valid) = object.get("valid").and_then(Json::as_bool) else {
            return Err("a validation result has a `valid` that is not a boolean".to_string());
        };
        let code = match object.get("code") {
            None | Some(Json::Null) => None,
            Some(Json::String(code)) => Some(code.clone()),
            Some(_) => return Err("the `code` of a validation result is not a string".to_string()),
        };
        let message = match object.get("message") {
            None | Some(Json::Null) => None,
            Some(Json::String(message)) => Some(message.clone()),
            Some(_) => return Err("the `message` of a validation result is not a string".to_string()),
        };
        let severity = match object.get("severity") {
            None | Some(Json::Null) => Severity::Error,
            Some(Json::String(name)) => Severity::of(name).ok_or_else(|| {
                format!("the `severity` `{name}` of a validation result is not error, warning or info")
            })?,
            Some(_) => return Err("the `severity` of a validation result is not a string".to_string()),
        };
        Ok(ValidationResult { valid, code, message, severity })
    }
}

/// One **check rule**: a condition, and the fallback message it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// A binding `{"@path": "…"}` or a function call `{"@call": "…"}`.
    pub condition: Json,
    /// The message used when the condition fails without one of its own.
    pub message: Option<String>,
}

impl Rule {
    /// Read one rule. A malformed rule is **refused**, not ignored.
    pub fn parse(value: &Json) -> Result<Rule, String> {
        let Some(object) = value.as_object() else {
            return Err("a check rule is an object".to_string());
        };
        for key in object.keys() {
            if !matches!(key.as_str(), "condition" | "message") {
                return Err(format!("`{key}` is not part of a check rule"));
            }
        }
        let Some(condition) = object.get("condition") else {
            return Err("a check rule has no `condition`".to_string());
        };
        Rule::condition(condition)?;
        let message = match object.get("message") {
            None | Some(Json::Null) => None,
            Some(Json::String(message)) => Some(message.clone()),
            Some(_) => return Err("the `message` of a check rule is not a string".to_string()),
        };
        Ok(Rule { condition: condition.clone(), message })
    }

    /// Check that a **condition** is one of the specification's two shapes:
    /// a binding, or a function call.
    fn condition(value: &Json) -> Result<(), String> {
        let Some(object) = value.as_object() else {
            return Err("the condition of a check rule is neither a binding nor a function call".to_string());
        };
        if object.contains_key("@path") {
            let Some(path) = object.get("@path").and_then(Json::as_str) else {
                return Err("the condition's `@path` is not a string".to_string());
            };
            if !crate::model::is_path(path) {
                return Err(format!("the condition's path `{path}` is not a path"));
            }
            if object.len() != 1 {
                return Err("a binding in a condition carries only its `@path`".to_string());
            }
            return Ok(());
        }
        if object.contains_key("@call") {
            let Some(name) = object.get("@call").and_then(Json::as_str).filter(|name| !name.is_empty())
            else {
                return Err("the condition's `@call` names no function".to_string());
            };
            let _ = name;
            for key in object.keys() {
                if !matches!(key.as_str(), "@call" | "args" | "catalogId") {
                    return Err(format!("`{key}` is not part of a function call"));
                }
            }
            if let Some(catalog) = object.get("catalogId") {
                let Some(catalog) = catalog.as_str() else {
                    return Err("the `catalogId` of a call is a string".to_string());
                };
                if catalog != crate::catalog::CATALOG_ID {
                    return Err(format!(
                        "the call names the catalogue `{catalog}`, and the layer serves only `{}`",
                        crate::catalog::CATALOG_ID
                    ));
                }
            }
            if let Some(args) = object.get("args")
                && !args.is_null()
                && !args.is_object()
            {
                return Err(format!("the arguments of `{name}` are not an object"));
            }
            return Ok(());
        }
        Err("the condition of a check rule is neither a binding nor a function call".to_string())
    }
}

/// Read the **`@checks` list** of a component.
///
/// A list that is not a list, a list that is longer than [`MAX_CHECK_RULES`],
/// and an entry that is not a well-formed rule are all refused by name.
pub fn rules(checks: &Json) -> Result<Vec<Rule>, String> {
    let Some(items) = checks.as_array() else {
        return Err("`@checks` is not a list of check rules".to_string());
    };
    if items.len() > MAX_CHECK_RULES {
        return Err(format!("`@checks` holds more than {MAX_CHECK_RULES} rules"));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(Rule::parse(item)?);
    }
    Ok(out)
}

/// Evaluate **one check rule** against the model.
///
/// A malformed rule — or a condition that is not a result and does not
/// coerce to a boolean — is **refused by name** rather than ignored.
pub fn evaluate(model: &Model, rule: &Json) -> Result<ValidationResult, String> {
    let rule = Rule::parse(rule)?;
    evaluate_rule(model, &rule, 0)
}

/// The **first failing** rule of a component's `@checks`, if there is one.
///
/// A component with no `@checks` has no failure, and its control is
/// enabled.
pub fn failure_of(model: &Model, component: &Json) -> Result<Option<ValidationResult>, String> {
    let Some(checks) = component.get("@checks") else {
        return Ok(None);
    };
    if checks.is_null() {
        return Ok(None);
    }
    for rule in rules(checks)? {
        let result = evaluate_rule(model, &rule, 0)?;
        if !result.valid {
            return Ok(Some(result));
        }
    }
    Ok(None)
}

/// Whether **every check** of a component holds — that is, whether its
/// control is enabled.
pub fn enabled_of(model: &Model, component: &Json) -> Result<bool, String> {
    Ok(failure_of(model, component)?.is_none())
}

/// Evaluate one parsed rule.
fn evaluate_rule(model: &Model, rule: &Rule, depth: u8) -> Result<ValidationResult, String> {
    let fallback = rule.message.as_deref();
    match condition_of(model, &rule.condition, depth)? {
        Evaluated::Result(mut result) => {
            if !result.valid && result.message.is_none() {
                result.message = fallback.map(str::to_string);
            }
            Ok(result)
        }
        Evaluated::Value(value) => to_result(&value, fallback),
    }
}

/// What a condition or an argument evaluated to.
enum Evaluated {
    /// A validation result, from a validation function.
    Result(ValidationResult),
    /// Any other value.
    Value(Json),
}

/// Evaluate a **condition**.
fn condition_of(model: &Model, condition: &Json, depth: u8) -> Result<Evaluated, String> {
    match Dynamic::of(condition) {
        Dynamic::Binding(path) => {
            if !crate::model::is_path(&path) {
                return Err(format!("the condition's path `{path}` is not a path"));
            }
            // Inside a check rule a binding that is not there is **nothing**,
            // and the coercion table reads nothing as false.
            let value = model.get(&path).cloned().unwrap_or(Json::Null);
            Ok(Evaluated::Value(value))
        }
        Dynamic::Call { .. } => evaluate_call(model, condition, depth),
        Dynamic::Literal(_) => {
            Err("the condition of a check rule is neither a binding nor a function call".to_string())
        }
    }
}

/// Evaluate a value used as an **argument**: a literal, a binding (absent
/// means nothing), or a nested call — and the bindings and calls inside a
/// list or a tree argument are evaluated too.
fn argument_of(model: &Model, value: &Json, depth: u8) -> Result<Json, String> {
    if depth >= MAX_CHECK_DEPTH {
        return Err(format!("the check rule nests values deeper than {MAX_CHECK_DEPTH}"));
    }
    match Dynamic::of(value) {
        Dynamic::Binding(path) => {
            if !crate::model::is_path(&path) {
                return Err(format!("the path `{path}` of an argument is not a path"));
            }
            Ok(model.get(&path).cloned().unwrap_or(Json::Null))
        }
        Dynamic::Call { .. } => match evaluate_call(model, value, depth)? {
            Evaluated::Result(result) => Ok(result.json()),
            Evaluated::Value(value) => Ok(value),
        },
        Dynamic::Literal(Json::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in &items {
                out.push(argument_of(model, item, depth + 1)?);
            }
            Ok(Json::Array(out))
        }
        Dynamic::Literal(Json::Object(map)) => {
            let mut out = JsonMap::new();
            for (key, item) in &map {
                out.insert(key.clone(), argument_of(model, item, depth + 1)?);
            }
            Ok(Json::Object(out))
        }
        Dynamic::Literal(literal) => Ok(literal),
    }
}

/// Evaluate **one function call** of a check rule.
fn evaluate_call(model: &Model, call: &Json, depth: u8) -> Result<Evaluated, String> {
    if depth >= MAX_CHECK_DEPTH {
        return Err(format!("the check rule nests function calls deeper than {MAX_CHECK_DEPTH}"));
    }
    let Some(object) = call.as_object() else {
        return Err("a function call is an object".to_string());
    };
    let Some(name) = object.get("@call").and_then(Json::as_str).filter(|name| !name.is_empty()) else {
        return Err("a function call names no function".to_string());
    };
    if let Some(catalog) = object.get("catalogId") {
        let Some(catalog) = catalog.as_str() else {
            return Err("the `catalogId` of a call is a string".to_string());
        };
        if catalog != crate::catalog::CATALOG_ID {
            return Err(format!(
                "the call names the catalogue `{catalog}`, and the layer serves only `{}`",
                crate::catalog::CATALOG_ID
            ));
        }
    }
    for key in object.keys() {
        if !matches!(key.as_str(), "@call" | "args" | "catalogId") {
            return Err(format!("`{key}` is not part of a function call"));
        }
    }
    if crate::functions::is_reserved(name) {
        return Err(format!(
            "the function `{name}` is reserved, and the layer implements no reserved function"
        ));
    }
    let Some(function) = crate::functions::by_name(name) else {
        return Err(format!(
            "the function `{name}` is in neither the layer's table nor the agent-side table"
        ));
    };
    let args = match object.get("args") {
        None | Some(Json::Null) => JsonMap::new(),
        Some(Json::Object(map)) => map.clone(),
        Some(_) => return Err(format!("the arguments of `{name}` are not an object")),
    };
    let pairs = crate::functions::arguments_of(name).unwrap_or(&[]);
    for key in args.keys() {
        if !pairs.iter().any(|(a2ui, _)| a2ui == key) {
            return Err(format!("`{key}` is not an argument of `{name}`"));
        }
    }
    for required in crate::functions::required_of(name).unwrap_or(&[]) {
        if !args.contains_key(*required) {
            return Err(format!("`{required}` is an argument of `{name}` and it is not there"));
        }
    }
    let mut values = JsonMap::new();
    for (key, value) in &args {
        values.insert(key.clone(), argument_of(model, value, depth + 1)?);
    }
    match function.return_type {
        "validationResult" => validation_of(name, &values).map(Evaluated::Result),
        "boolean" => boolean_of(name, &values).map(|holds| Evaluated::Value(Json::Bool(holds))),
        other => Err(format!(
            "the function `{name}` returns `{other}`, and a check rule needs a validation result or a boolean"
        )),
    }
}

/// Evaluate one of the **validation functions**.
///
/// A failure carries no message of its own: the rule's fallback message is
/// the one the specification puts on a failing result.
fn validation_of(name: &str, args: &JsonMap<String, Json>) -> Result<ValidationResult, String> {
    let holds = match name {
        "required" => !is_empty(&args["value"]),
        "email" => args["value"].as_str().is_some_and(is_email),
        "regex" => {
            let Some(pattern) = args["pattern"].as_str() else {
                return Err("the `pattern` of `regex` is not a string".to_string());
            };
            match args["value"].as_str() {
                Some(text) => regex_matches(pattern, text)?,
                None => false,
            }
        }
        "length" => match args["value"].as_str() {
            Some(text) => {
                let length = text.chars().count() as f64;
                let min = bound_of(name, args, "min")?;
                let max = bound_of(name, args, "max")?;
                min.is_none_or(|min| length >= min) && max.is_none_or(|max| length <= max)
            }
            None => false,
        },
        "numeric" => match number_of(&args["value"]) {
            Some(number) => {
                let min = bound_of(name, args, "min")?;
                let max = bound_of(name, args, "max")?;
                min.is_none_or(|min| number >= min) && max.is_none_or(|max| number <= max)
            }
            None => false,
        },
        other => return Err(format!("the function `{other}` is not a validation function")),
    };
    Ok(if holds { ValidationResult::passing() } else { ValidationResult::failing(None) })
}

/// Evaluate one of the **boolean combinators**.
fn boolean_of(name: &str, args: &JsonMap<String, Json>) -> Result<bool, String> {
    match name {
        "and" | "or" => {
            let Some(values) = args["values"].as_array() else {
                return Err(format!("the `values` of `{name}` is not a list"));
            };
            let holds: Vec<bool> = values.iter().map(coerce_bool).collect();
            Ok(if name == "and" {
                holds.iter().all(|holds| *holds)
            } else {
                holds.iter().any(|holds| *holds)
            })
        }
        "not" => Ok(!coerce_bool(&args["value"])),
        other => Err(format!("the function `{other}` is not a boolean combinator")),
    }
}

/// Whether a value counts as **empty** for `required`: nothing, an empty
/// text, an empty list or an empty object.
fn is_empty(value: &Json) -> bool {
    match value {
        Json::Null => true,
        Json::String(text) => text.is_empty(),
        Json::Array(items) => items.is_empty(),
        Json::Object(map) => map.is_empty(),
        _ => false,
    }
}

/// Whether a text looks like an **email address**: one `@`, a local part
/// with no space, and a domain with a dot and no space.
fn is_email(text: &str) -> bool {
    if text.len() > MAX_PATTERN_INPUT || text.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = text.split('@');
    let Some(local) = parts.next() else { return false };
    let Some(domain) = parts.next() else { return false };
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

/// The **bound** of `length` or `numeric`, if the call gave one.
fn bound_of(name: &str, args: &JsonMap<String, Json>, key: &str) -> Result<Option<f64>, String> {
    match args.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(value) => match number_of(value) {
            Some(number) => Ok(Some(number)),
            None => Err(format!("the `{key}` of `{name}` is not a number")),
        },
    }
}

/// A value **as a number**: a number, or a text that is one.
fn number_of(value: &Json) -> Option<f64> {
    let number = match value {
        Json::Number(number) => number.as_f64()?,
        Json::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    if number.is_finite() { Some(number) } else { None }
}

/// A value **as a boolean**, by the specification's coercion table.
fn coerce_bool(value: &Json) -> bool {
    match value {
        Json::Bool(holds) => *holds,
        Json::Object(map) => match map.get("valid") {
            Some(Json::Bool(holds)) => *holds,
            _ => false,
        },
        Json::String(text) => text.eq_ignore_ascii_case("true"),
        Json::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Json::Null | Json::Array(_) => false,
    }
}

/// Coerce a value to a **validation result**: a result is itself, and
/// anything else is a boolean by the coercion table, with the rule's own
/// message as the fallback.
fn to_result(value: &Json, fallback: Option<&str>) -> Result<ValidationResult, String> {
    if let Json::Object(map) = value
        && map.contains_key("valid")
    {
        let mut result = ValidationResult::of_json(value)?;
        if !result.valid && result.message.is_none() {
            result.message = fallback.map(str::to_string);
        }
        return Ok(result);
    }
    if coerce_bool(value) {
        Ok(ValidationResult::passing())
    } else {
        Ok(ValidationResult::failing(fallback.map(str::to_string)))
    }
}

/// Whether a **regular expression** matches anywhere in a text.
fn regex_matches(pattern: &str, text: &str) -> Result<bool, String> {
    if pattern.chars().count() > MAX_PATTERN_CHARS {
        return Err(format!("the pattern is longer than {MAX_PATTERN_CHARS} characters"));
    }
    if text.chars().count() > MAX_PATTERN_INPUT {
        return Err(format!("the value is longer than {MAX_PATTERN_INPUT} characters for a pattern to read"));
    }
    let expr = Parser::new(pattern).parse()?;
    let input: Vec<char> = text.chars().collect();
    let mut matcher = Matcher { input: &input, steps: 0 };
    for start in 0..=input.len() {
        if !matcher.ends_of_expr(&expr, start)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// One piece of a class.
#[derive(Debug, Clone)]
enum ClassItem {
    /// A literal character.
    Char(char),
    /// An inclusive range of characters.
    Range(char, char),
    /// `\d` (`negated` false) or `\D` (true).
    Digit(bool),
    /// `\w` or `\W`.
    Word(bool),
    /// `\s` or `\S`.
    Space(bool),
}

impl ClassItem {
    /// Whether a character is in this item.
    fn matches(&self, c: char) -> bool {
        match self {
            ClassItem::Char(x) => c == *x,
            ClassItem::Range(from, to) => c >= *from && c <= *to,
            ClassItem::Digit(negated) => c.is_ascii_digit() != *negated,
            ClassItem::Word(negated) => (c.is_ascii_alphanumeric() || c == '_') != *negated,
            ClassItem::Space(negated) => c.is_whitespace() != *negated,
        }
    }
}

/// One atom of a pattern.
#[derive(Debug, Clone)]
enum Node {
    /// `^`
    Start,
    /// `$`
    End,
    /// `.`
    Any,
    /// A literal character.
    Char(char),
    /// `[…]`
    Class { negated: bool, items: Vec<ClassItem> },
    /// `(…)`
    Group(Expr),
}

/// How many times a piece repeats.
#[derive(Debug, Clone, Copy)]
enum Repeat {
    /// Once.
    One,
    /// `*`
    ZeroOrMore,
    /// `+`
    OneOrMore,
    /// `?`
    Optional,
    /// `{m}`, `{m,}` or `{m,n}`
    Between(usize, Option<usize>),
}

/// One piece: an atom and its quantifier.
#[derive(Debug, Clone)]
struct Piece {
    /// The atom.
    node: Node,
    /// How often it repeats.
    repeat: Repeat,
}

/// A sequence of pieces.
type Sequence = Vec<Piece>;

/// A pattern: one or more sequences, separated by `|`.
#[derive(Debug, Clone)]
struct Expr {
    /// The alternatives.
    alternatives: Vec<Sequence>,
}

/// The pattern parser.
struct Parser {
    chars: Vec<char>,
    at: usize,
}

impl Parser {
    /// A parser over a pattern.
    fn new(pattern: &str) -> Self {
        Parser { chars: pattern.chars().collect(), at: 0 }
    }

    /// The character at the cursor, if there is one.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// Read the whole pattern.
    fn parse(mut self) -> Result<Expr, String> {
        let expr = self.parse_alternation()?;
        if let Some(left) = self.peek() {
            return Err(format!("the pattern has an unmatched `{left}`"));
        }
        Ok(expr)
    }

    /// Read sequences separated by `|`.
    fn parse_alternation(&mut self) -> Result<Expr, String> {
        let mut alternatives = Vec::new();
        loop {
            alternatives.push(self.parse_sequence()?);
            if self.peek() == Some('|') {
                self.at += 1;
            } else {
                break;
            }
        }
        Ok(Expr { alternatives })
    }

    /// Read pieces until `)` or `|` or the end.
    fn parse_sequence(&mut self) -> Result<Sequence, String> {
        let mut sequence = Vec::new();
        while let Some(c) = self.peek() {
            if c == ')' || c == '|' {
                break;
            }
            sequence.push(self.parse_piece()?);
        }
        Ok(sequence)
    }

    /// Read one atom and its quantifier.
    fn parse_piece(&mut self) -> Result<Piece, String> {
        let node = self.parse_atom()?;
        let repeat = self.parse_repeat()?;
        if !matches!(repeat, Repeat::One)
            && matches!(self.peek(), Some('*') | Some('+') | Some('?') | Some('{'))
        {
            return Err("the pattern has a quantifier after a quantifier".to_string());
        }
        Ok(Piece { node, repeat })
    }

    /// Read one atom.
    fn parse_atom(&mut self) -> Result<Node, String> {
        let Some(c) = self.peek() else {
            return Err("the pattern ends where an atom is needed".to_string());
        };
        match c {
            '(' => {
                self.at += 1;
                if self.peek() == Some('?') {
                    return Err("the pattern uses a group syntax the layer does not support".to_string());
                }
                let inner = self.parse_alternation()?;
                if self.peek() != Some(')') {
                    return Err("the pattern has an unclosed group".to_string());
                }
                self.at += 1;
                Ok(Node::Group(inner))
            }
            '[' => self.parse_class(),
            '.' => {
                self.at += 1;
                Ok(Node::Any)
            }
            '^' => {
                self.at += 1;
                Ok(Node::Start)
            }
            '$' => {
                self.at += 1;
                Ok(Node::End)
            }
            '\\' => self.parse_escape(),
            '*' | '+' | '?' | '{' => Err("the pattern has a quantifier with nothing before it".to_string()),
            ']' => Err("the pattern has an unmatched `]`".to_string()),
            '}' => Err("the pattern has an unmatched `}`".to_string()),
            _ => {
                self.at += 1;
                Ok(Node::Char(c))
            }
        }
    }

    /// Read an escaped atom: a shorthand class or an escaped character.
    fn parse_escape(&mut self) -> Result<Node, String> {
        self.at += 1;
        let Some(escaped) = self.peek() else {
            return Err("the pattern ends with a backslash".to_string());
        };
        self.at += 1;
        match escaped {
            'd' => Ok(Node::Class { negated: false, items: vec![ClassItem::Digit(false)] }),
            'D' => Ok(Node::Class { negated: false, items: vec![ClassItem::Digit(true)] }),
            'w' => Ok(Node::Class { negated: false, items: vec![ClassItem::Word(false)] }),
            'W' => Ok(Node::Class { negated: false, items: vec![ClassItem::Word(true)] }),
            's' => Ok(Node::Class { negated: false, items: vec![ClassItem::Space(false)] }),
            'S' => Ok(Node::Class { negated: false, items: vec![ClassItem::Space(true)] }),
            'n' => Ok(Node::Char('\n')),
            't' => Ok(Node::Char('\t')),
            'r' => Ok(Node::Char('\r')),
            other => Ok(Node::Char(other)),
        }
    }

    /// Read a character class `[…]`.
    fn parse_class(&mut self) -> Result<Node, String> {
        self.at += 1;
        let negated = if self.peek() == Some('^') {
            self.at += 1;
            true
        } else {
            false
        };
        let mut items: Vec<ClassItem> = Vec::new();
        loop {
            let Some(c) = self.peek() else {
                return Err("the pattern has an unclosed character class".to_string());
            };
            if c == ']' {
                self.at += 1;
                break;
            }
            if c == '\\' {
                self.at += 1;
                let Some(escaped) = self.peek() else {
                    return Err("the pattern ends with a backslash".to_string());
                };
                self.at += 1;
                match escaped {
                    'd' => items.push(ClassItem::Digit(false)),
                    'D' => items.push(ClassItem::Digit(true)),
                    'w' => items.push(ClassItem::Word(false)),
                    'W' => items.push(ClassItem::Word(true)),
                    's' => items.push(ClassItem::Space(false)),
                    'S' => items.push(ClassItem::Space(true)),
                    'n' => items.push(ClassItem::Char('\n')),
                    't' => items.push(ClassItem::Char('\t')),
                    'r' => items.push(ClassItem::Char('\r')),
                    other => items.push(ClassItem::Char(other)),
                }
                continue;
            }
            self.at += 1;
            if self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|next| *next != ']') {
                self.at += 1;
                let Some(to) = self.peek() else {
                    return Err("the pattern has an unclosed character class".to_string());
                };
                if to == '\\' {
                    return Err("the pattern has an escape in a character range".to_string());
                }
                if to < c {
                    return Err(format!("the character range `{c}-{to}` is backwards"));
                }
                self.at += 1;
                items.push(ClassItem::Range(c, to));
            } else {
                items.push(ClassItem::Char(c));
            }
        }
        if items.is_empty() {
            return Err("the pattern has an empty character class".to_string());
        }
        Ok(Node::Class { negated, items })
    }

    /// Read the quantifier after an atom, if there is one.
    fn parse_repeat(&mut self) -> Result<Repeat, String> {
        let Some(c) = self.peek() else {
            return Ok(Repeat::One);
        };
        match c {
            '*' => {
                self.at += 1;
                Ok(Repeat::ZeroOrMore)
            }
            '+' => {
                self.at += 1;
                Ok(Repeat::OneOrMore)
            }
            '?' => {
                self.at += 1;
                Ok(Repeat::Optional)
            }
            '{' => self.parse_counted(),
            _ => Ok(Repeat::One),
        }
    }

    /// Read `{m}`, `{m,}` or `{m,n}`.
    fn parse_counted(&mut self) -> Result<Repeat, String> {
        self.at += 1;
        let min = self.parse_count()?;
        let max = if self.peek() == Some(',') {
            self.at += 1;
            if self.peek() == Some('}') { None } else { Some(self.parse_count()?) }
        } else {
            Some(min)
        };
        if self.peek() != Some('}') {
            return Err("the `{` in the pattern is not a repeat count".to_string());
        }
        self.at += 1;
        if let Some(max) = max
            && max < min
        {
            return Err(format!("the repeat `{{{min},{max}}}` is backwards"));
        }
        Ok(Repeat::Between(min, max))
    }

    /// Read a repeat count.
    fn parse_count(&mut self) -> Result<usize, String> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        if self.at == start {
            return Err("the `{` in the pattern is not a repeat count".to_string());
        }
        let text: String = self.chars[start..self.at].iter().collect();
        let count: usize =
            text.parse().map_err(|_| format!("the repeat `{text}` is not a count the layer reads"))?;
        if count > MAX_PATTERN_REPEAT {
            return Err(format!("the repeat `{text}` is more than {MAX_PATTERN_REPEAT}"));
        }
        Ok(count)
    }
}

/// The matcher: the positions a pattern can reach from a start.
struct Matcher<'a> {
    input: &'a [char],
    steps: u32,
}

impl Matcher<'_> {
    /// Count one step, and refuse a match that runs too long.
    fn step(&mut self) -> Result<(), String> {
        self.steps += 1;
        if self.steps > MAX_PATTERN_WORK {
            return Err("the pattern is too expensive to match".to_string());
        }
        Ok(())
    }

    /// The positions a whole pattern can end at, from a position.
    fn ends_of_expr(&mut self, expr: &Expr, pos: usize) -> Result<Vec<usize>, String> {
        let mut out = Vec::new();
        for sequence in &expr.alternatives {
            out.extend(self.ends_of_sequence(sequence, pos)?);
        }
        Ok(sorted(out))
    }

    /// The positions a sequence can end at, from a position.
    fn ends_of_sequence(&mut self, sequence: &Sequence, pos: usize) -> Result<Vec<usize>, String> {
        let mut current = vec![pos];
        for piece in sequence {
            let mut next = Vec::new();
            for &pos in &current {
                next.extend(self.ends_of_piece(piece, pos)?);
            }
            let next = sorted(next);
            current = next;
            if current.is_empty() {
                break;
            }
        }
        Ok(current)
    }

    /// The positions one piece can end at, from a position.
    fn ends_of_piece(&mut self, piece: &Piece, pos: usize) -> Result<Vec<usize>, String> {
        match piece.repeat {
            Repeat::One => self.ends_of_node(&piece.node, pos),
            Repeat::Optional => {
                let mut out = vec![pos];
                out.extend(self.ends_of_node(&piece.node, pos)?);
                Ok(sorted(out))
            }
            Repeat::ZeroOrMore => self.repeat_ends(&piece.node, pos, 0, None),
            Repeat::OneOrMore => self.repeat_ends(&piece.node, pos, 1, None),
            Repeat::Between(min, max) => self.repeat_ends(&piece.node, pos, min, max),
        }
    }

    /// The positions after repeating a node between `min` and `max` times.
    fn repeat_ends(
        &mut self,
        node: &Node,
        pos: usize,
        min: usize,
        max: Option<usize>,
    ) -> Result<Vec<usize>, String> {
        let mut out: Vec<usize> = Vec::new();
        let mut current = vec![pos];
        let mut count = 0usize;
        loop {
            if count >= min {
                out.extend(current.iter().copied());
            }
            if let Some(max) = max
                && count >= max
            {
                break;
            }
            if current.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for &pos in &current {
                next.extend(self.ends_of_node(node, pos)?);
            }
            let next = sorted(next);
            count += 1;
            if next == current {
                // An empty match: repeating it neither moves nor grows, and
                // it can be repeated as often as a minimum asks.
                out.extend(next.iter().copied());
                break;
            }
            if count > self.input.len() + 2 {
                return Err("the pattern repeats more times than the layer matches".to_string());
            }
            current = next;
        }
        Ok(sorted(out))
    }

    /// The positions one atom can end at, from a position.
    fn ends_of_node(&mut self, node: &Node, pos: usize) -> Result<Vec<usize>, String> {
        self.step()?;
        let ends = match node {
            Node::Start => {
                if pos == 0 {
                    vec![pos]
                } else {
                    Vec::new()
                }
            }
            Node::End => {
                if pos == self.input.len() {
                    vec![pos]
                } else {
                    Vec::new()
                }
            }
            Node::Any => {
                if pos < self.input.len() && self.input[pos] != '\n' {
                    vec![pos + 1]
                } else {
                    Vec::new()
                }
            }
            Node::Char(wanted) => {
                if pos < self.input.len() && self.input[pos] == *wanted {
                    vec![pos + 1]
                } else {
                    Vec::new()
                }
            }
            Node::Class { negated, items } => {
                if pos >= self.input.len() {
                    Vec::new()
                } else {
                    let c = self.input[pos];
                    let hit = items.iter().any(|item| item.matches(c));
                    if hit != *negated { vec![pos + 1] } else { Vec::new() }
                }
            }
            Node::Group(inner) => self.ends_of_expr(inner, pos)?,
        };
        Ok(ends)
    }
}

/// A sorted list of positions without duplicates.
fn sorted(mut positions: Vec<usize>) -> Vec<usize> {
    positions.sort_unstable();
    positions.dedup();
    positions
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model with one value.
    fn model() -> Model {
        let mut model = Model::new();
        model.set("/email", json!("ada@example.com")).expect("the value is written");
        model.set("/count", json!(3)).expect("the value is written");
        model
    }

    /// A rule that holds passes, and says so.
    #[test]
    fn a_rule_that_holds_passes() {
        let model = model();
        let rule =
            json!({ "condition": { "@call": "required", "args": { "value": { "@path": "/email" } } } });
        let result = evaluate(&model, &rule).expect("the rule evaluates");
        assert!(result.valid);
        assert!(result.holds());
        assert_eq!(result.severity, Severity::Error);
    }

    /// A rule that fails fails, with the rule's fallback message.
    #[test]
    fn a_rule_that_fails_fails() {
        let model = model();
        let rule = json!({
            "condition": { "@call": "required", "args": { "value": { "@path": "/missing" } } },
            "message": "it is required",
        });
        let result = evaluate(&model, &rule).expect("the rule evaluates");
        assert!(!result.valid);
        assert_eq!(result.message.as_deref(), Some("it is required"));
    }

    /// A boolean condition is coerced to a result.
    #[test]
    fn a_boolean_condition_is_coerced() {
        let model = model();
        let rule = json!({ "condition": { "@path": "/count" }, "message": "needs a number" });
        let result = evaluate(&model, &rule).expect("the rule evaluates");
        assert!(result.valid, "a non-zero number is true");
        let rule = json!({ "condition": true, "message": "no" });
        assert!(evaluate(&model, &rule).is_err(), "a literal is not a condition");
    }

    /// A malformed rule is refused rather than ignored.
    #[test]
    fn a_malformed_rule_is_refused() {
        let model = model();
        for rule in [
            json!("not a rule"),
            json!({}),
            json!({ "condition": "text" }),
            json!({ "condition": { "@call": "required", "args": { "value": 1 } }, "other": 1 }),
            json!({ "condition": { "@call": "somethingElse", "args": {} } }),
            json!({ "condition": { "@call": "@index", "args": {} } }),
            json!({ "condition": { "@call": "required", "args": {} } }),
            json!({ "condition": { "@call": "required", "args": { "value": 1, "extra": 2 } } }),
            json!({ "condition": { "@call": "formatString", "args": { "value": "x" } } }),
        ] {
            assert!(evaluate(&model, &rule).is_err(), "{rule} is refused");
        }
    }

    /// The validation functions evaluate against the model.
    #[test]
    fn the_validation_functions_evaluate() {
        let model = model();
        let email = json!({ "condition": { "@call": "email", "args": { "value": { "@path": "/email" } } } });
        assert!(evaluate(&model, &email).expect("the rule evaluates").valid);
        let regex = json!({
            "condition": { "@call": "regex", "args": { "value": "1234567890", "pattern": "^\\d{10}$" } }
        });
        assert!(evaluate(&model, &regex).expect("the rule evaluates").valid);
        let length = json!({
            "condition": { "@call": "length", "args": { "value": { "@path": "/email" }, "min": 3, "max": 40 } }
        });
        assert!(evaluate(&model, &length).expect("the rule evaluates").valid);
        let numeric = json!({
            "condition": { "@call": "numeric", "args": { "value": { "@path": "/count" }, "min": 1, "max": 5 } }
        });
        assert!(evaluate(&model, &numeric).expect("the rule evaluates").valid);
        let and = json!({
            "condition": {
                "@call": "and",
                "args": { "values": [
                    { "@call": "required", "args": { "value": { "@path": "/email" } } },
                    { "@call": "numeric", "args": { "value": { "@path": "/count" } } },
                ]}
            }
        });
        assert!(evaluate(&model, &and).expect("the rule evaluates").valid);
    }

    /// A failing check **disables** its component.
    #[test]
    fn a_failing_check_disables_its_component() {
        let model = model();
        let enabled = json!({
            "component": "Button",
            "id": "b1",
            "child": "t1",
            "@checks": [
                { "condition": { "@call": "required", "args": { "value": { "@path": "/email" } } } },
            ],
        });
        assert!(enabled_of(&model, &enabled).expect("the checks evaluate"));
        let disabled = json!({
            "component": "Button",
            "id": "b1",
            "child": "t1",
            "@checks": [
                { "condition": { "@call": "required", "args": { "value": { "@path": "/missing" } } }, "message": "required" },
            ],
        });
        assert!(!enabled_of(&model, &disabled).expect("the checks evaluate"));
        let failure =
            failure_of(&model, &disabled).expect("the checks evaluate").expect("there is a failure");
        assert_eq!(failure.message.as_deref(), Some("required"));
    }
}
