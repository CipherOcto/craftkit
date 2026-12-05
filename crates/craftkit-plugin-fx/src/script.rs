//! The **script** of a property.
//!
//! The tree's expressions are JavaScript on a JavaScript engine, and
//! this tree is Rust and has no engine in it. So a property's
//! expression may be written in the tree's **arithmetic** — the
//! numbers, the operators and the names — or in the tree's **script**:
//! a small language of the tree's own with **variables** and
//! **statements**.
//!
//! A script is a list of statements separated by **semicolons**, and
//! each statement is one of four:
//!
//! - an **assignment** — `x = 3`;
//! - an **expression** — `x * 2`;
//! - an **if** — `if (x > 3) x = 4 else x = 5`;
//! - a **while** — `while (x < 10) x = x + 1`.
//!
//! The value of a script is the value of the **last statement that had
//! one**: the upstream's rule, that the last statement a script runs is
//! the result. A statement that had no value — an `if` whose condition
//! was false and that had no else — is not a value, and it does not
//! count.
//!
//! The names `time` and `value` are the tree's, and a script may not
//! change them: they say what the property's own value is and when it
//! is.
//!
//! # What the port found
//!
//! - **The upstream's expression language is JavaScript**, run on an
//!   embedded engine, and its whole object model is a JavaScript file.
//!   The tree has no engine and takes no new dependency, so the script
//!   is a language of the tree's own — and the tree's arithmetic stays
//!   beside it, as the plan says.
//! - **The upstream's script has statements, and the last statement it
//!   runs is the result.** Here too: the value of a script is the value
//!   of the last statement that had one.
//! - **The upstream's script has arrays, objects, classes, exceptions
//!   and a loop.** Here a script has numbers, names, statements and a
//!   loop that is **bounded**: a script that takes more than a
//!   thousand steps is **refused**, and it is not left running.
//! - **The upstream divides by zero and gets a number that is not
//!   finite**, and refuses it when the result is turned into a
//!   property value. The tree refuses it where it happens: an
//!   expression cannot divide by zero.
//!
//! # What it does not do
//!
//! - **There is no array and no object**: the tree's facts are numbers,
//!   yes-or-nos and lists, and a script's are numbers.
//! - **There is no function of the script's own**: the functions are the
//!   tree's, the same fifteen the arithmetic has.
//! - **The script's own names are its own**: they are gone when the
//!   script ends, and the script is worked out again at every frame.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};
use std::collections::BTreeMap;

use crate::expressions::{MAX_CHARS, Names, Node, Parser};
use crate::{get_at, parse_path, set_at};

/// The most **steps** a script may take.
///
/// A script's loop is bounded, and a script that takes more steps than
/// this is **refused**: the bound is the point.
const MAX_STEPS: usize = 1_000;

/// A **script**: its statements.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    /// What it does, in the order it does it.
    statements: Vec<Statement>,
}

/// A **statement** of a script.
#[derive(Debug, Clone, PartialEq)]
enum Statement {
    /// An **assignment**: a name and a value.
    Assign(String, Expr),
    /// An **expression**: its value is the statement's value.
    Expression(Expr),
    /// An **if**: a condition, a branch and maybe another.
    If {
        /// The condition: a number, and zero is false.
        condition: Expr,
        /// The branch that is taken when the condition is true.
        then: Box<Statement>,
        /// The branch that is taken when it is false.
        otherwise: Option<Box<Statement>>,
    },
    /// A **while**: a condition and a body.
    While {
        /// The condition: a number, and zero is false.
        condition: Expr,
        /// What is done while the condition is true.
        body: Box<Statement>,
    },
}

/// An **expression** of a script.
#[derive(Debug, Clone, PartialEq)]
enum Expr {
    /// An arithmetic expression: the tree's own.
    Arithmetic(Node),
    /// A **comparison** of two.
    ///
    /// A comparison is a number: one when it holds and zero when it
    /// does not. The tree's facts are numbers, yes-or-nos and lists.
    Compare(Compare, Box<Expr>, Box<Expr>),
}

/// A **comparison** of two numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compare {
    /// The same.
    Equal,
    /// Not the same.
    NotEqual,
    /// Less.
    Less,
    /// Less or the same.
    LessEqual,
    /// More.
    Greater,
    /// More or the same.
    GreaterEqual,
}

impl Compare {
    /// How many characters the comparison is written in.
    fn len(self) -> usize {
        match self {
            Compare::Equal | Compare::NotEqual | Compare::LessEqual | Compare::GreaterEqual => 2,
            Compare::Less | Compare::Greater => 1,
        }
    }

    /// Whether the comparison **holds**.
    fn holds(self, left: f64, right: f64) -> bool {
        match self {
            Compare::Equal => left == right,
            Compare::NotEqual => left != right,
            Compare::Less => left < right,
            Compare::LessEqual => left <= right,
            Compare::Greater => left > right,
            Compare::GreaterEqual => left >= right,
        }
    }
}

/// Whether a name is one the **tree** has, and a script may not change.
fn is_reserved(name: &str) -> bool {
    name == "time" || name == "value"
}

/// Whether a name may be a **variable**.
fn is_a_name(name: &str) -> bool {
    let mut characters = name.chars();
    matches!(characters.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
}

/// Parse a **script**.
///
/// A script that does not parse is **refused**: a script is a fact
/// about the property, and a property with a broken script is not a
/// property that can be read.
pub fn parse(text: &str) -> Result<Script, String> {
    if text.chars().count() > MAX_CHARS {
        return Err(format!("a script is at most {MAX_CHARS} characters long"));
    }
    let mut parser = Parser::new(text, true);
    let mut statements = Vec::new();
    loop {
        parser.skip_space();
        if parser.at_end() {
            break;
        }
        // An empty statement is allowed: a semicolon on its own says
        // nothing, and a script may end with one.
        if parser.peek() == Some(';') {
            parser.advance(1);
            continue;
        }
        statements.push(statement(&mut parser)?);
    }
    if statements.is_empty() {
        return Err("a script has something in it".to_string());
    }
    Ok(Script { statements })
}

/// A **statement** of a script.
fn statement(parser: &mut Parser) -> Result<Statement, String> {
    parser.skip_space();
    let at = parser.at();
    let word = parser.word();
    parser.set_at(at);
    match word.as_str() {
        "if" => return if_statement(parser),
        "while" => return while_statement(parser),
        "else" => return Err("`else` is not a statement of its own".to_string()),
        _ => {}
    }
    // An **assignment**: a name, an equals sign and a value.
    let at = parser.at();
    let name = parser.word();
    parser.skip_space();
    let rest = parser.rest();
    if !name.is_empty() && is_a_name(&name) && !rest.starts_with("==") && rest.starts_with('=') {
        if is_reserved(&name) {
            return Err(format!("the name `{name}` is the tree's, and a script may not change it"));
        }
        parser.advance(1);
        let value = expression(parser)?;
        statement_end(parser);
        return Ok(Statement::Assign(name, value));
    }
    parser.set_at(at);
    let value = expression(parser)?;
    statement_end(parser);
    Ok(Statement::Expression(value))
}

/// An **if**: a condition, a branch and maybe another.
fn if_statement(parser: &mut Parser) -> Result<Statement, String> {
    parser.word();
    let condition = condition(parser)?;
    let then = Box::new(statement(parser)?);
    // The **else**: the word after the branch.
    let at = parser.at();
    parser.skip_space();
    let word_at = parser.at();
    let word = parser.word();
    parser.set_at(word_at);
    let otherwise = if word == "else" {
        parser.word();
        Some(Box::new(statement(parser)?))
    } else {
        parser.set_at(at);
        None
    };
    Ok(Statement::If { condition, then, otherwise })
}

/// A **while**: a condition and a body.
fn while_statement(parser: &mut Parser) -> Result<Statement, String> {
    parser.word();
    let condition = condition(parser)?;
    let body = Box::new(statement(parser)?);
    Ok(Statement::While { condition, body })
}

/// The **condition** of a statement: a bracket and an expression.
fn condition(parser: &mut Parser) -> Result<Expr, String> {
    parser.skip_space();
    if parser.peek() != Some('(') {
        return Err("a condition is in brackets".to_string());
    }
    parser.advance(1);
    let condition = expression(parser)?;
    parser.skip_space();
    if parser.peek() != Some(')') {
        return Err("the condition is not closed".to_string());
    }
    parser.advance(1);
    Ok(condition)
}

/// An **expression**: the tree's arithmetic, and maybe a comparison.
fn expression(parser: &mut Parser) -> Result<Expr, String> {
    let left = Expr::Arithmetic(parser.expression()?);
    parser.skip_space();
    let Some(compare) = compare_of(&parser.rest()) else { return Ok(left) };
    parser.advance(compare.len());
    let right = Expr::Arithmetic(parser.expression()?);
    Ok(Expr::Compare(compare, Box::new(left), Box::new(right)))
}

/// The comparison at the front of the text, if it is one.
fn compare_of(rest: &str) -> Option<Compare> {
    if rest.starts_with("==") {
        Some(Compare::Equal)
    } else if rest.starts_with("!=") {
        Some(Compare::NotEqual)
    } else if rest.starts_with("<=") {
        Some(Compare::LessEqual)
    } else if rest.starts_with(">=") {
        Some(Compare::GreaterEqual)
    } else if rest.starts_with('<') {
        Some(Compare::Less)
    } else if rest.starts_with('>') {
        Some(Compare::Greater)
    } else {
        None
    }
}

/// The end of a statement: a **semicolon**, if there is one.
fn statement_end(parser: &mut Parser) {
    parser.skip_space();
    if parser.peek() == Some(';') {
        parser.advance(1);
    }
}

impl Script {
    /// The **value** of the script at a time, when the property's own
    /// value is what it is.
    ///
    /// The value is the value of the **last statement that had one**.
    pub(crate) fn value(&self, time: f64, value: f64) -> Result<f64, String> {
        let mut variables = BTreeMap::new();
        let mut steps = 0usize;
        let mut last = None;
        for statement in &self.statements {
            if let Some(found) = self.run(statement, time, value, &mut variables, &mut steps)? {
                last = Some(found);
            }
        }
        match last {
            Some(value) => Ok(value),
            None => Err("a script that ran no statement with a value has no value".to_string()),
        }
    }

    /// Run a **statement**, and say what it was worth.
    fn run(
        &self,
        statement: &Statement,
        time: f64,
        value: f64,
        variables: &mut BTreeMap<String, f64>,
        steps: &mut usize,
    ) -> Result<Option<f64>, String> {
        *steps += 1;
        if *steps > MAX_STEPS {
            return Err(format!("a script takes at most {MAX_STEPS} steps"));
        }
        match statement {
            Statement::Expression(expression) => Ok(Some(self.value_of(expression, time, value, variables)?)),
            Statement::Assign(name, expression) => {
                let found = self.value_of(expression, time, value, variables)?;
                variables.insert(name.clone(), found);
                Ok(Some(found))
            }
            Statement::If { condition, then, otherwise } => {
                let holds = self.value_of(condition, time, value, variables)?;
                if holds != 0.0 {
                    self.run(then, time, value, variables, steps)
                } else {
                    match otherwise {
                        Some(otherwise) => self.run(otherwise, time, value, variables, steps),
                        None => Ok(None),
                    }
                }
            }
            Statement::While { condition, body } => {
                let mut last = None;
                loop {
                    let holds = self.value_of(condition, time, value, variables)?;
                    if holds == 0.0 {
                        break;
                    }
                    if let Some(found) = self.run(body, time, value, variables, steps)? {
                        last = Some(found);
                    }
                }
                Ok(last)
            }
        }
    }

    /// The **value** of an expression.
    fn value_of(
        &self,
        expression: &Expr,
        time: f64,
        value: f64,
        variables: &mut BTreeMap<String, f64>,
    ) -> Result<f64, String> {
        match expression {
            Expr::Arithmetic(node) => node.value(&Names { time, value, variables: Some(variables) }),
            Expr::Compare(compare, left, right) => {
                let left = self.value_of(left, time, value, variables)?;
                let right = self.value_of(right, time, value, variables)?;
                Ok(if compare.holds(left, right) { 1.0 } else { 0.0 })
            }
        }
    }
}

commands! {
    /// Put a **script** on a property.
    ///
    /// A script is the tree's own language: it has **variables** and
    /// **statements**, and the value of the script is the value of the
    /// last statement that had one. The names `time` and `value` are
    /// the tree's, and a script may not change them.
    ///
    /// The property must be **animated**: a script is a way of saying
    /// what the value is, and a property with no keyframes has no value
    /// to say it from.
    ///
    /// The script is **parsed** when it is put down, and one that does
    /// not parse is **refused**.
    ///
    /// A property has **one** expression: the script takes the place of
    /// an arithmetic expression, and an arithmetic expression takes the
    /// place of a script.
    fx.prop.expression.script {
        area: "fx",
        layer: "fx",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The layer the property is on.
            layer: NodeRef,
            /// The path of the property.
            path: Text,
            /// The script itself.
            script: Text,
        },
        run: {
            let id = "fx.prop.expression.script".to_string();
            let layer = self.layer.0;
            let path = self.path.0.clone();
            let text = self.script.0.clone();
            let segments = parse_path(&path);
            if segments.is_empty() {
                return Err(EngineError::Failed { id, message: "a path has something in it".to_string() });
            }
            // The script is **parsed** first: a script that does not
            // parse is refused before anything is written.
            parse(&text).map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let Some(node) = session.document().node(layer) else {
                return Err(EngineError::Failed { id, message: format!("there is no layer `{layer}`") });
            };
            if node.kind != "fx.layer" {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{layer}` is a `{}` and not a layer", node.kind),
                });
            }
            let props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            let Some(current) = get_at(&props, &segments).cloned() else {
                return Err(EngineError::Failed { id, message: format!("there is no `{path}` here") });
            };
            if !current.is_object() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("`{path}` is not animated, and a script needs keyframes"),
                });
            }
            let mut new = current;
            new["expression"] = serde_json::json!({
                "language": crate::expressions::SCRIPT,
                "text": text,
            });
            let mut props = props;
            set_at(&mut props, &segments, new)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed { id, message: format!("there is no layer `{layer}`") });
            };
            node.data["props"] = props;
            Ok(Outcome::changed(format!("`{path}` has a script"))
                .with_data(serde_json::json!({ "layer": layer, "path": path, "script": text })))

        }
    }
}
