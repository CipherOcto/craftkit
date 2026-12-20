//! The **parameters** of a configuration: each carries its unit, its
//! expression and the bounds it may not leave; the configuration's settings
//! are applied in order.
//!
//! A configuration is a node under a solid document holding a list of
//! **parameters** and a list of **settings**. Evaluating the configuration
//! resolves every parameter's expression — one with a unit, and arithmetic
//! over the other parameters — and applies the settings in order before the
//! expressions are resolved, so the last setting that names a parameter is
//! the one that holds.
//!
//! # The rules
//!
//! - a **parameter** has a unique name, a `unit` from the closed table
//!   `mm`, `cm`, `m`, `in`, `ft`, `deg`, `rad` and `none`, an `expression`,
//!   and optional `min` and `max` bounds given in the parameter's own unit;
//! - a **setting** names a parameter and an expression, and the settings are
//!   applied **in order**: the last one that sets a parameter is the one that
//!   holds;
//! - an **expression** is arithmetic over numbers with units, parentheses and
//!   other parameters; the units carry through the arithmetic — a length
//!   times a number is a length, a length divided by a length is a number —
//!   and an expression whose units are of **different kinds** is refused by
//!   name;
//! - a **unit-less number** added to a dimensioned value is read in that
//!   value's unit, and a unit-less final result of a parameter with a unit is
//!   read in the parameter's own unit;
//! - a parameter whose value is **outside its bounds** is refused rather than
//!   clamped, and a value that is not a finite number is refused;
//! - a parameter that names itself through a cycle, an expression that names
//!   an unknown parameter, an unknown unit, an unknown field, a repeated
//!   parameter name, a setting naming an unknown parameter and a node of the
//!   wrong kind are refused **by name**;
//! - a configuration may have at most sixty-four parameters and a hundred and
//!   twenty-eight settings; an expression may be at most one thousand and
//!   twenty-four characters long and nested at most thirty-two deep.

use craftkit_derive::{NodeKind, commands};

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of a **configuration**: a node under a solid document.
pub const CONFIG_KIND: &str = "solid.config";

/// The **units** a parameter may carry: the tree's own closed table, beside
/// `none` for a unit-less number.
pub const UNITS: [&str; 8] = ["mm", "cm", "m", "in", "ft", "deg", "rad", "none"];

/// The most **parameters** one configuration may hold.
///
/// The bound is this battery's: a configuration of a million parameters is a
/// document nobody can open, and a caller that wants one is refused by name.
const MAX_PARAMETERS: usize = 64;

/// The most **settings** one configuration may hold.
const MAX_SETTINGS: usize = 128;

/// The longest **expression** a parameter or a setting may carry, in
/// characters.
const MAX_EXPRESSION_LENGTH: usize = 1024;

/// The deepest **nesting** an expression may carry.
const MAX_NESTING: usize = 32;

/// What kind of quantity a value is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A plain number.
    Number,
    /// A length, in millimetres.
    Length,
    /// An angle, in degrees.
    Angle,
}

/// The word a refusal uses for a kind.
fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Number => "a number",
        Kind::Length => "a length",
        Kind::Angle => "an angle",
    }
}

/// A **unit**: its name, its kind and its size in the kind's base unit —
/// millimetres for a length, degrees for an angle.
#[derive(Clone, Copy)]
struct Unit {
    name: &'static str,
    kind: Kind,
    factor: f64,
}

/// Degrees in one radian.
const RAD_IN_DEGREES: f64 = 180.0 / std::f64::consts::PI;

/// The **units** a value may be written in, in the table's own order.
const TABLE: [Unit; 7] = [
    Unit { name: "mm", kind: Kind::Length, factor: 1.0 },
    Unit { name: "cm", kind: Kind::Length, factor: 10.0 },
    Unit { name: "m", kind: Kind::Length, factor: 1000.0 },
    Unit { name: "in", kind: Kind::Length, factor: 25.4 },
    Unit { name: "ft", kind: Kind::Length, factor: 304.8 },
    Unit { name: "deg", kind: Kind::Angle, factor: 1.0 },
    Unit { name: "rad", kind: Kind::Angle, factor: RAD_IN_DEGREES },
];

/// The **unit word** a parameter's `unit` names, or the refusal.
///
/// `none` (and the empty text) is the unit-less number, and `None` is its
/// answer. An unknown unit is refused by name, and the table is named.
fn unit_of(text: &str) -> Result<Option<&'static Unit>, String> {
    let word = text.trim().to_ascii_lowercase();
    if word.is_empty() || word == "none" {
        return Ok(None);
    }
    match TABLE.iter().find(|unit| unit.name == word) {
        Some(unit) => Ok(Some(unit)),
        None => Err(format!("`{}` is not a unit: the units are {}", text.trim(), UNITS.join(", "))),
    }
}

/// The **unit word** a unit is written as, for the answer.
fn unit_word(unit: Option<&Unit>) -> &'static str {
    match unit {
        Some(unit) => unit.name,
        None => "none",
    }
}

/// Whether **text** is a parameter name: a letter or `_` first, then letters,
/// digits or `_`.
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        }
        _ => false,
    }
}

/// A **parameter** of a configuration.
#[derive(Clone)]
struct Parameter {
    name: String,
    unit: Option<&'static Unit>,
    expression: String,
    min: Option<f64>,
    max: Option<f64>,
}

/// A **setting** of a configuration: a parameter and the expression it takes.
#[derive(Clone)]
struct Setting {
    parameter: String,
    expression: String,
}

/// One **parameter**, checked in its JSON form.
fn checked_parameter(value: &Json, seen: &[String]) -> Result<Parameter, String> {
    let Some(map) = value.as_object() else {
        return Err("a parameter is not an object".to_string());
    };
    for key in map.keys() {
        if !["name", "unit", "expression", "min", "max"].contains(&key.as_str()) {
            return Err(format!(
                "`{key}` is not one of the values of a parameter: they are name, unit, expression, min, max"
            ));
        }
    }
    let Some(name) = map.get("name").and_then(|name| name.as_str()) else {
        return Err("a parameter has a name".to_string());
    };
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("a parameter has a name".to_string());
    }
    if !is_name(&name) {
        return Err(format!("`{name}` is not a parameter name"));
    }
    if seen.iter().any(|held| held == &name) {
        return Err(format!("the configuration already has a parameter named `{name}`"));
    }
    let Some(unit_text) = map.get("unit").and_then(|unit| unit.as_str()) else {
        return Err(format!("the parameter `{name}` needs a `unit`"));
    };
    let unit = unit_of(unit_text)?;
    let Some(expression) = map.get("expression").and_then(|expression| expression.as_str()) else {
        return Err(format!("the parameter `{name}` needs an `expression`"));
    };
    let expression = expression.trim().to_string();
    if expression.is_empty() {
        return Err(format!("the parameter `{name}` has no expression"));
    }
    if expression.chars().count() > MAX_EXPRESSION_LENGTH {
        return Err(format!(
            "the expression of the parameter `{name}` is longer than {MAX_EXPRESSION_LENGTH} characters"
        ));
    }
    let mut bounds = [None, None];
    for (axis, key) in ["min", "max"].iter().enumerate() {
        let Some(value) = map.get(*key) else {
            continue;
        };
        let Some(number) = value.as_f64() else {
            return Err(format!("`{key}` is not a number"));
        };
        if !number.is_finite() {
            return Err(format!(
                "`{key}` is not a place: a place is a finite number, and this one is {number}"
            ));
        }
        bounds[axis] = Some(number);
    }
    if let (Some(min), Some(max)) = (bounds[0], bounds[1])
        && min > max
    {
        return Err(format!(
            "the bounds of the parameter `{name}` run backwards: min is {min} and max is {max}"
        ));
    }
    Ok(Parameter { name, unit, expression, min: bounds[0], max: bounds[1] })
}

/// The **parameters** of a configuration, checked in their JSON form.
fn checked_parameters(value: &Json) -> Result<Vec<Parameter>, String> {
    let Some(items) = value.as_array() else {
        return Err("the parameters of a configuration are a list".to_string());
    };
    if items.len() > MAX_PARAMETERS {
        return Err(format!("a configuration may have at most {MAX_PARAMETERS} parameters"));
    }
    let mut parameters: Vec<Parameter> = Vec::with_capacity(items.len());
    for item in items {
        let seen: Vec<String> = parameters.iter().map(|parameter| parameter.name.clone()).collect();
        parameters.push(checked_parameter(item, &seen)?);
    }
    Ok(parameters)
}

/// The **settings** of a configuration, checked against its parameters.
fn checked_settings(value: &Json, parameters: &[Parameter]) -> Result<Vec<Setting>, String> {
    let Some(items) = value.as_array() else {
        return Err("the settings of a configuration are a list".to_string());
    };
    if items.len() > MAX_SETTINGS {
        return Err(format!("a configuration may have at most {MAX_SETTINGS} settings"));
    }
    let mut settings: Vec<Setting> = Vec::with_capacity(items.len());
    for item in items {
        let Some(map) = item.as_object() else {
            return Err("a setting is not an object".to_string());
        };
        for key in map.keys() {
            if !["parameter", "expression"].contains(&key.as_str()) {
                return Err(format!(
                    "`{key}` is not one of the values of a setting: they are parameter, expression"
                ));
            }
        }
        let Some(parameter) = map.get("parameter").and_then(|parameter| parameter.as_str()) else {
            return Err("a setting needs a `parameter`".to_string());
        };
        let parameter = parameter.trim().to_string();
        if !parameters.iter().any(|held| held.name == parameter) {
            return Err(format!("there is no parameter named `{parameter}`"));
        }
        let Some(expression) = map.get("expression").and_then(|expression| expression.as_str()) else {
            return Err(format!("the setting of `{parameter}` needs an `expression`"));
        };
        let expression = expression.trim().to_string();
        if expression.is_empty() {
            return Err(format!("the setting of `{parameter}` has no expression"));
        }
        if expression.chars().count() > MAX_EXPRESSION_LENGTH {
            return Err(format!(
                "the setting of `{parameter}` is longer than {MAX_EXPRESSION_LENGTH} characters"
            ));
        }
        settings.push(Setting { parameter, expression });
    }
    Ok(settings)
}

/// A configuration's **parameters and settings**, from the node's data.
fn config_of(node: &Node) -> Result<(Vec<Parameter>, Vec<Setting>), String> {
    let Some(parameters) = node.data.get("parameters") else {
        return Err("the configuration has no parameters".to_string());
    };
    let parameters = checked_parameters(parameters)?;
    let Some(settings) = node.data.get("settings") else {
        return Err("the configuration has no settings".to_string());
    };
    let settings = checked_settings(settings, &parameters)?;
    Ok((parameters, settings))
}

/// A **quantity**: its size in the kind's base unit, its kind, and the unit
/// it was written in.
#[derive(Clone, Copy)]
struct Quantity {
    base: f64,
    kind: Kind,
    unit: Option<&'static Unit>,
}

impl Quantity {
    /// Its size in the unit it was written in (or its base size, unit-less).
    fn in_written_unit(&self) -> f64 {
        match self.unit {
            Some(unit) => self.base / unit.factor,
            None => self.base,
        }
    }
}

/// One **token** of an expression.
#[derive(Clone)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Open,
    Close,
}

/// The **tokens** of an expression, or the refusal.
fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars.get(at).copied().unwrap_or(' ');
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let mut number = String::new();
            let mut dots = 0usize;
            while let Some(next) = chars.get(at).copied() {
                if next.is_ascii_digit() {
                    number.push(next);
                    at += 1;
                } else if next == '.' && dots == 0 {
                    dots += 1;
                    number.push(next);
                    at += 1;
                } else {
                    break;
                }
            }
            let value =
                number.parse::<f64>().map_err(|_| format!("in `{text}`: `{number}` is not a number"))?;
            if !value.is_finite() {
                return Err(format!("in `{text}`: `{number}` is not a finite number"));
            }
            tokens.push(Token::Number(value));
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let mut word = String::new();
            while let Some(next) = chars.get(at).copied() {
                if next.is_ascii_alphanumeric() || next == '_' {
                    word.push(next);
                    at += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token::Ident(word));
            continue;
        }
        let token = match ch {
            '+' => Token::Plus,
            '-' => Token::Minus,
            '*' => Token::Star,
            '/' => Token::Slash,
            '(' => Token::Open,
            ')' => Token::Close,
            _ => return Err(format!("in `{text}`: `{ch}` is not part of an expression")),
        };
        tokens.push(token);
        at += 1;
    }
    Ok(tokens)
}

/// The **resolver** of a configuration's parameters: their effective
/// expressions, the values worked out so far and the parameters being
/// resolved, for the cycle's own refusal.
struct Resolver<'a> {
    parameters: &'a [Parameter],
    effective: Vec<String>,
    overrides: Vec<(String, String)>,
    values: Vec<Option<Quantity>>,
    stack: Vec<String>,
}

impl<'a> Resolver<'a> {
    /// A resolver with the settings applied in order: the last setting that
    /// names a parameter is the expression that holds for it.
    fn new(parameters: &'a [Parameter], settings: &[Setting]) -> Self {
        let mut effective: Vec<String> =
            parameters.iter().map(|parameter| parameter.expression.clone()).collect();
        let mut overrides: Vec<(String, String)> = Vec::new();
        for setting in settings {
            if let Some(index) = parameters.iter().position(|parameter| parameter.name == setting.parameter) {
                effective[index] = setting.expression.clone();
                if let Some(held) = overrides.iter_mut().find(|(name, _)| name == &setting.parameter) {
                    held.1 = setting.expression.clone();
                } else {
                    overrides.push((setting.parameter.clone(), setting.expression.clone()));
                }
            }
        }
        Resolver { parameters, effective, overrides, values: vec![None; parameters.len()], stack: Vec::new() }
    }

    /// The parameter `name`, worked out.
    fn resolve(&mut self, name: &str) -> Result<Quantity, String> {
        let Some(index) = self.parameters.iter().position(|parameter| parameter.name == name) else {
            return Err(format!("there is no parameter named `{name}`"));
        };
        if let Some(quantity) = self.values[index] {
            return Ok(quantity);
        }
        if self.stack.iter().any(|held| held == name) {
            return Err(format!(
                "the parameter `{name}` depends on itself through a cycle: {}",
                self.stack.iter().map(String::as_str).collect::<Vec<_>>().join(" -> ")
            ));
        }
        let parameter = &self.parameters[index];
        let expression = self.effective.get(index).cloned().unwrap_or_default();
        self.stack.push(name.to_string());
        let worked = self.evaluate_expression(&expression);
        self.stack.pop();
        let result = worked?;
        // A unit-less result of a parameter that carries a unit is read in the
        // parameter's own unit; any other mismatch of kinds is refused.
        let expected = match parameter.unit {
            Some(unit) => unit.kind,
            None => Kind::Number,
        };
        let quantity = if result.kind == expected {
            Quantity { base: result.base, kind: expected, unit: parameter.unit }
        } else if result.kind == Kind::Number && expected != Kind::Number {
            let factor = parameter.unit.map_or(1.0, |unit| unit.factor);
            Quantity { base: result.base * factor, kind: expected, unit: parameter.unit }
        } else {
            return Err(format!(
                "the parameter `{name}`: the expression is {} and the parameter's unit is {} — units of different kinds",
                kind_name(result.kind),
                kind_name(expected)
            ));
        };
        if !quantity.base.is_finite() {
            return Err(format!("the parameter `{name}` is not a finite number"));
        }
        let value = quantity.in_written_unit();
        if !value.is_finite() {
            return Err(format!("the parameter `{name}` is not a finite number"));
        }
        if let Some(min) = parameter.min
            && value < min
        {
            return Err(outside(name, value, parameter.min, parameter.max));
        }
        if let Some(max) = parameter.max
            && value > max
        {
            return Err(outside(name, value, parameter.min, parameter.max));
        }
        self.values[index] = Some(quantity);
        Ok(quantity)
    }

    /// An **expression** of this configuration, worked out.
    fn evaluate_expression(&mut self, text: &str) -> Result<Quantity, String> {
        let tokens = tokenize(text)?;
        let mut parser = Parser { tokens, at: 0, text: text.to_string(), depth: 0 };
        let quantity = parser.expression(self)?;
        if parser.at < parser.tokens.len() {
            return Err(format!("in `{text}`: the expression is not one value"));
        }
        Ok(quantity)
    }
}

/// The refusal of a parameter **outside its bounds**.
fn outside(name: &str, value: f64, min: Option<f64>, max: Option<f64>) -> String {
    match (min, max) {
        (Some(low), Some(high)) => {
            format!("the parameter `{name}` is {value}, outside its bound from {low} to {high}")
        }
        (Some(low), None) => format!("the parameter `{name}` is {value}, outside its bound: at least {low}"),
        (None, Some(high)) => format!("the parameter `{name}` is {value}, outside its bound: at most {high}"),
        (None, None) => format!("the parameter `{name}` is {value}"),
    }
}

/// The **parser** of an expression: arithmetic over quantities.
struct Parser {
    tokens: Vec<Token>,
    at: usize,
    text: String,
    depth: usize,
}

impl Parser {
    /// The token ahead, without taking it.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    /// The token ahead, taken.
    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        if token.is_some() {
            self.at += 1;
        }
        token
    }

    /// An expression: sums and differences of terms.
    fn expression(&mut self, resolver: &mut Resolver<'_>) -> Result<Quantity, String> {
        let mut value = self.term(resolver)?;
        while let Some(operator) = self.peek().cloned() {
            let sign = match operator {
                Token::Plus => 1.0,
                Token::Minus => -1.0,
                _ => break,
            };
            self.next();
            let right = self.term(resolver)?;
            value = self.sum(value, right, sign)?;
        }
        Ok(value)
    }

    /// A term: products and quotients of factors.
    fn term(&mut self, resolver: &mut Resolver<'_>) -> Result<Quantity, String> {
        let mut value = self.factor(resolver)?;
        while let Some(operator) = self.peek().cloned() {
            let multiply = match operator {
                Token::Star => true,
                Token::Slash => false,
                _ => break,
            };
            self.next();
            let right = self.factor(resolver)?;
            value = if multiply { self.product(value, right)? } else { self.quotient(value, right)? };
        }
        Ok(value)
    }

    /// A factor: a sign, then a primary.
    fn factor(&mut self, resolver: &mut Resolver<'_>) -> Result<Quantity, String> {
        let mut sign = 1.0;
        loop {
            match self.peek() {
                Some(Token::Minus) => {
                    sign = -sign;
                    self.next();
                }
                Some(Token::Plus) => {
                    self.next();
                }
                _ => break,
            }
        }
        let value = self.primary(resolver)?;
        Ok(Quantity { base: value.base * sign, kind: value.kind, unit: value.unit })
    }

    /// A primary: a number with an optional unit, a parameter, or a
    /// parenthesised expression.
    fn primary(&mut self, resolver: &mut Resolver<'_>) -> Result<Quantity, String> {
        match self.next() {
            Some(Token::Number(number)) => {
                if let Some(Token::Ident(word)) = self.peek().cloned() {
                    let word = word.to_ascii_lowercase();
                    let Some(unit) = TABLE.iter().find(|unit| unit.name == word) else {
                        return Err(format!(
                            "in `{}`: `{word}` is not a unit: the units are mm, cm, m, in, ft, deg, rad",
                            self.text
                        ));
                    };
                    self.next();
                    return Ok(Quantity { base: number * unit.factor, kind: unit.kind, unit: Some(unit) });
                }
                Ok(Quantity { base: number, kind: Kind::Number, unit: None })
            }
            Some(Token::Ident(name)) => {
                if TABLE.iter().any(|unit| unit.name == name.to_ascii_lowercase()) {
                    return Err(format!("in `{}`: the unit `{name}` has no number before it", self.text));
                }
                resolver.resolve(&name)
            }
            Some(Token::Open) => {
                self.depth += 1;
                if self.depth > MAX_NESTING {
                    return Err(format!(
                        "in `{}`: the expression is nested deeper than {MAX_NESTING}",
                        self.text
                    ));
                }
                let value = self.expression(resolver)?;
                self.depth -= 1;
                match self.next() {
                    Some(Token::Close) => Ok(value),
                    _ => Err(format!("in `{}`: a parenthesis is not closed", self.text)),
                }
            }
            Some(other) => {
                let word = match other {
                    Token::Close => ")",
                    Token::Plus => "+",
                    Token::Minus => "-",
                    Token::Star => "*",
                    Token::Slash => "/",
                    _ => "that",
                };
                Err(format!("in `{}`: `{word}` is not a value", self.text))
            }
            None => Err(format!("in `{}`: the expression ends before a value", self.text)),
        }
    }

    /// A sum or a difference: the kinds must agree, and a unit-less number
    /// is read in the dimensioned value's unit.
    fn sum(&self, left: Quantity, right: Quantity, sign: f64) -> Result<Quantity, String> {
        let value = match (left.kind, right.kind) {
            (Kind::Number, Kind::Number) => {
                Quantity { base: left.base + sign * right.base, kind: Kind::Number, unit: None }
            }
            (a, b) if a == b => {
                Quantity { base: left.base + sign * right.base, kind: a, unit: left.unit.or(right.unit) }
            }
            (Kind::Number, other) => {
                let unit = right.unit;
                let factor = unit.map_or(1.0, |unit| unit.factor);
                Quantity { base: left.base * factor + sign * right.base, kind: other, unit }
            }
            (other, Kind::Number) => {
                let unit = left.unit;
                let factor = unit.map_or(1.0, |unit| unit.factor);
                Quantity { base: left.base + sign * right.base * factor, kind: other, unit }
            }
            (a, b) => {
                return Err(format!(
                    "in `{}`: units of different kinds cannot be added: {} and {}",
                    self.text,
                    kind_name(a),
                    kind_name(b)
                ));
            }
        };
        self.finite(value)
    }

    /// A product: one side must be a plain number, so the kind carries.
    fn product(&self, left: Quantity, right: Quantity) -> Result<Quantity, String> {
        let value = match (left.kind, right.kind) {
            (Kind::Number, Kind::Number) => {
                Quantity { base: left.base * right.base, kind: Kind::Number, unit: None }
            }
            (Kind::Number, kind) => Quantity { base: left.base * right.base, kind, unit: right.unit },
            (kind, Kind::Number) => Quantity { base: left.base * right.base, kind, unit: left.unit },
            (a, b) if a == b => {
                return Err(format!(
                    "in `{}`: {} cannot be multiplied by {}",
                    self.text,
                    kind_name(a),
                    kind_name(b)
                ));
            }
            (a, b) => {
                return Err(format!(
                    "in `{}`: units of different kinds cannot be multiplied: {} and {}",
                    self.text,
                    kind_name(a),
                    kind_name(b)
                ));
            }
        };
        self.finite(value)
    }

    /// A quotient: dividing by a number keeps the kind, dividing a dimension
    /// by one of the same kind leaves a plain number.
    fn quotient(&self, left: Quantity, right: Quantity) -> Result<Quantity, String> {
        if right.base == 0.0 {
            return Err(format!("in `{}`: the expression divides by zero", self.text));
        }
        let value = match (left.kind, right.kind) {
            (kind, Kind::Number) => Quantity { base: left.base / right.base, kind, unit: left.unit },
            (a, b) if a == b => Quantity { base: left.base / right.base, kind: Kind::Number, unit: None },
            (a, b) => {
                return Err(format!(
                    "in `{}`: units of different kinds cannot be divided: {} and {}",
                    self.text,
                    kind_name(a),
                    kind_name(b)
                ));
            }
        };
        self.finite(value)
    }

    /// The result must be a finite number.
    fn finite(&self, value: Quantity) -> Result<Quantity, String> {
        if value.base.is_finite() {
            Ok(value)
        } else {
            Err(format!("in `{}`: the result is not a finite number", self.text))
        }
    }
}

/// What a configuration **evaluates to**: one row per parameter, in the order
/// they were defined, and the settings that held.
fn evaluate_config(parameters: &[Parameter], settings: &[Setting]) -> Result<(Vec<Json>, Vec<Json>), String> {
    let mut resolver = Resolver::new(parameters, settings);
    let mut rows: Vec<Json> = Vec::with_capacity(parameters.len());
    for (index, parameter) in parameters.iter().enumerate() {
        let quantity = resolver.resolve(&parameter.name)?;
        let value = quantity.in_written_unit();
        let expression = resolver.effective.get(index).cloned().unwrap_or_default();
        rows.push(json!({
            "name": parameter.name,
            "unit": unit_word(parameter.unit),
            "expression": expression,
            "value": value,
        }));
    }
    let overrides: Vec<Json> = resolver
        .overrides
        .iter()
        .map(|(parameter, expression)| json!({ "parameter": parameter, "expression": expression }))
        .collect();
    Ok((rows, overrides))
}

/// The **definitions** of a configuration's parameters, as the facts report
/// them.
fn definitions_of(parameters: &[Parameter]) -> Json {
    let items: Vec<Json> = parameters
        .iter()
        .map(|parameter| {
            let mut row = Map::new();
            row.insert("name".to_string(), json!(parameter.name));
            row.insert("unit".to_string(), json!(unit_word(parameter.unit)));
            row.insert("expression".to_string(), json!(parameter.expression));
            if let Some(min) = parameter.min {
                row.insert("min".to_string(), json!(min));
            }
            if let Some(max) = parameter.max {
                row.insert("max".to_string(), json!(max));
            }
            Json::Object(row)
        })
        .collect();
    json!(items)
}

/// The **facts** of a configuration: its parameter definitions, its setting
/// count, and the values its expressions evaluate to — or none and why not.
fn config_facts(node: &Node) -> Json {
    match config_of(node) {
        Ok((parameters, settings)) => {
            let definitions = definitions_of(&parameters);
            match evaluate_config(&parameters, &settings) {
                Ok((rows, overrides)) => json!({
                    "parameters": definitions,
                    "settings": settings.len(),
                    "values": rows,
                    "overrides": overrides,
                    "error": Json::Null,
                }),
                Err(error) => json!({
                    "parameters": definitions,
                    "settings": settings.len(),
                    "values": Json::Null,
                    "overrides": Json::Null,
                    "error": error,
                }),
            }
        }
        Err(error) => json!({
            "parameters": Json::Null,
            "settings": Json::Null,
            "values": Json::Null,
            "overrides": Json::Null,
            "error": error,
        }),
    }
}

/// The **configurations** of a document, as the document's facts report them.
pub(super) fn configs_of(document: &Node) -> Json {
    let items: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == CONFIG_KIND)
        .map(|child| {
            let parameters = child
                .data
                .get("parameters")
                .and_then(|parameters| parameters.as_array())
                .map_or(0, |parameters| parameters.len());
            let settings = child
                .data
                .get("settings")
                .and_then(|settings| settings.as_array())
                .map_or(0, |settings| settings.len());
            json!({
                "id": child.id,
                "name": child.name,
                "parameters": parameters,
                "settings": settings,
            })
        })
        .collect();
    json!(items)
}

/// The **configuration** a command is about: a node that is a configuration.
fn config_node(session: &Session, command: &str, configuration: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(configuration) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no configuration `{configuration}`"),
        });
    };
    if node.kind != CONFIG_KIND {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{configuration}` is a `{}` and not a configuration", node.kind),
        });
    }
    Ok(node.clone())
}

/// A **configuration** of a solid document: its parameters and the settings
/// applied in order.
#[derive(NodeKind)]
#[node_kind(kind = "solid.config", label = "Configuration", layer = "solid", evaluates)]
pub struct SolidConfigKind;

impl SolidConfigKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What a configuration **means**: its parameter definitions, its setting
    /// count, the values its expressions work out to and the settings that
    /// held — all **derived** from the definitions and the settings.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        Some(config_facts(node))
    }
}

commands! {
    /// Put a **configuration** in a solid document: its parameters, each with
    /// its unit, its expression and its bounds, and the settings applied to
    /// them in order.
    solid.config.add {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document the configuration goes in.
            document: NodeRef,
            /// What to call it.
            name: Text,
            /// The parameters, as a list of `{ name, unit, expression, min?, max? }` objects.
            parameters: Json,
            /// The settings, as a list of `{ parameter, expression }` objects, applied in order.
            settings: Json,
        },
        run: {
            let id = "solid.config.add".to_string();
            let document = self.document.0;
            let held = crate::body::document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a configuration has a name".to_string() });
            }
            if held.children.iter().any(|child| child.kind == CONFIG_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a configuration named `{name}`"),
                });
            }
            let parameters = checked_parameters(&self.parameters).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            let settings =
                checked_settings(&self.settings, &parameters).map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message,
                })?;
            let stored_parameters: Vec<Json> = parameters
                .iter()
                .map(|parameter| {
                    let mut row = Map::new();
                    row.insert("name".to_string(), json!(parameter.name));
                    row.insert("unit".to_string(), json!(unit_word(parameter.unit)));
                    row.insert("expression".to_string(), json!(parameter.expression));
                    if let Some(min) = parameter.min {
                        row.insert("min".to_string(), json!(min));
                    }
                    if let Some(max) = parameter.max {
                        row.insert("max".to_string(), json!(max));
                    }
                    Json::Object(row)
                })
                .collect();
            let stored_settings: Vec<Json> = settings
                .iter()
                .map(|setting| {
                    json!({
                        "parameter": setting.parameter,
                        "expression": setting.expression,
                    })
                })
                .collect();
            let node = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                CONFIG_KIND,
                None,
                json!({ "parameters": stored_parameters, "settings": stored_settings }),
            );
            Ok(Outcome::changed(format!("added the configuration `{name}`")).with_data(json!({
                "document": document,
                "id": node,
                "name": name,
                "parameters": parameters.len(),
                "settings": settings.len(),
            })))
        }
    }

    /// **Evaluate** a configuration: apply its settings in order, resolve
    /// every parameter's expression in its unit and check its bounds.
    ///
    /// An expression whose units are of different kinds, a parameter out of
    /// its bounds, a cycle and an unknown parameter are refused by name.
    solid.config.evaluate {
        area: "solid",
        layer: "solid",
        icon: "refresh",
        params: {
            /// The configuration to evaluate.
            configuration: NodeRef,
        },
        run: {
            let id = "solid.config.evaluate".to_string();
            let configuration = self.configuration.0;
            let node = config_node(session, &id, configuration)?;
            let (parameters, settings) = config_of(&node).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            let (rows, overrides) =
                evaluate_config(&parameters, &settings).map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the configuration `{}`: {message}", node.name),
                })?;
            Ok(Outcome::new(format!("the configuration `{}` is evaluated", node.name)).with_data(json!({
                "configuration": configuration,
                "parameters": rows,
                "overrides": overrides,
            })))
        }
    }
}
