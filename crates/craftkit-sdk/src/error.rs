//! Errors and outcomes.
//!
//! # Two kinds of failure, and they are not the same thing
//!
//! An **error** is a refusal: the command did not happen, and the document
//! is as it was. An **outcome** is what a command did: a message, some data
//! for the caller, and whether anything changed.
//!
//! The engine distinguishes them because an agent has to be able to tell
//! them apart: a refusal means "not like that", and an outcome means "done,
//! and this is what happened".

use crate::params::Doc;
use crate::prompt::Question;

/// Why a parameter was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamError {
    /// The parameter at fault.
    pub key: String,
    /// What was wrong with it.
    pub message: String,
    /// Whether the value was not there at all, as opposed to being
    /// there and being wrong.
    ///
    /// The two are different questions: a value that is wrong is the
    /// caller's business, and a value that is missing is a **host's**,
    /// because the host may be the one who can get it (§ the prompt
    /// seam).
    pub missing: bool,
}

impl ParamError {
    /// An error about a named parameter.
    pub fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        ParamError { key: key.into(), message: message.into(), missing: false }
    }

    /// The error for a parameter that was not there.
    pub fn missing(key: &str) -> Self {
        ParamError { key: key.to_string(), message: format!("`{key}` is required"), missing: true }
    }

    /// Whether the value was not there at all.
    pub fn is_missing(&self) -> bool {
        self.missing
    }

    /// The error, with the **parameter's name** on it.
    ///
    /// A reader that refuses a value knows the name it read it from, and
    /// a refusal that does not say the name is a refusal the caller has
    /// to guess about. This is where the name goes on.
    ///
    /// An error that **already** names a parameter keeps its own name:
    /// the reader is the one that knows, and the reader's word wins.
    pub fn named(self, name: &str) -> Self {
        if !self.key.is_empty() {
            return self;
        }
        ParamError {
            key: name.to_string(),
            message: format!("`{name}`: {}", self.message),
            missing: self.missing,
        }
    }
}

impl std::fmt::Display for ParamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ParamError {}

/// Why a waiting command was **cancelled**.
///
/// A command that asked a question and was dropped changed nothing — that
/// is the rule — and the question will not be answered. The two ways it
/// is dropped are different things, and a host must be able to tell them
/// apart:
///
/// - [`CancelReason::Declined`] — the host gave it up;
/// - [`CancelReason::Superseded`] — another command ran while it waited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelReason {
    /// The host gave the waiting command up.
    Declined,
    /// Another command ran while it waited.
    Superseded,
}

impl std::fmt::Display for CancelReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CancelReason::Declined => "declined by the host",
            CancelReason::Superseded => "superseded by another command",
        })
    }
}

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// There is no command with that id.
    Unknown(String),
    /// The command exists and cannot run right now.
    Disabled { id: String, reason: String },
    /// A parameter was wrong, missing, or not one the command has.
    Param { id: String, source: ParamError },
    /// The command failed on purpose.
    Failed { id: String, message: String },
    /// The command panicked.
    ///
    /// A crash is not a result: the document was put back and the failure
    /// is reported as what it is. §94 of the tree this replaces says the
    /// same thing about a panic in code craftkit does not own.
    Internal { id: String, message: String },
    /// The command is **waiting**: it asked the host something while it
    /// ran, and the host has to answer before it can go on.
    ///
    /// This is not a refusal. The command did not fail; it stopped to
    /// ask, and the session turns this into an outcome that says what is
    /// wanted. See [`crate::resume`].
    NeedsInput { id: String, question: Question },
    /// The command was **waiting** for an answer, and the question was
    /// dropped before it was answered.
    ///
    /// A dropped question is a cancelled question: the command changed
    /// nothing, and the next reply that mentions the command's id says it
    /// was cancelled and whether it was [`CancelReason::Declined`] or
    /// [`CancelReason::Superseded`].
    Cancelled { id: String, reason: CancelReason },
}

impl EngineError {
    /// The command's id, when the error is about one.
    pub fn id(&self) -> Option<&str> {
        match self {
            EngineError::Unknown(id) => Some(id),
            EngineError::Disabled { id, .. } => Some(id),
            EngineError::Param { id, .. } => Some(id),
            EngineError::Failed { id, .. } => Some(id),
            EngineError::Internal { id, .. } => Some(id),
            EngineError::NeedsInput { id, .. } => Some(id),
            EngineError::Cancelled { id, .. } => Some(id),
        }
    }

    /// The question the command is waiting for, if it is waiting.
    pub fn question(&self) -> Option<&Question> {
        match self {
            EngineError::NeedsInput { question, .. } => Some(question),
            _ => None,
        }
    }
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Unknown(id) => write!(f, "there is no command `{id}`"),
            EngineError::Disabled { id, reason } => write!(f, "`{id}` is not available: {reason}"),
            EngineError::Param { id, source } => write!(f, "`{id}` was refused: {source}"),
            EngineError::Failed { id, message } => write!(f, "`{id}` failed: {message}"),
            EngineError::Internal { id, message } => write!(f, "`{id}` failed inside: {message}"),
            EngineError::NeedsInput { id, question } => {
                write!(f, "`{id}` is waiting for `{}`: {}", question.name, question.help)
            }
            EngineError::Cancelled { id, reason } => {
                write!(f, "`{id}` was cancelled: {reason}")
            }
        }
    }
}

impl std::error::Error for EngineError {}

/// What a command did.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// One line for a person.
    pub message: String,
    /// What the caller gets back, if anything.
    pub data: serde_json::Value,
    /// Whether the document changed.
    pub changed: bool,
    /// The question the command is waiting for, if it is waiting.
    ///
    /// A command that asked while it ran stops with this set, and the
    /// document is as it was: a command that asks **before** it changes
    /// anything, so that it can be run again when the answer comes.
    pub needs_input: Option<Question>,
}

impl Outcome {
    /// An outcome with a message and no data.
    pub fn new(message: impl Into<String>) -> Self {
        Outcome { message: message.into(), data: serde_json::Value::Null, changed: false, needs_input: None }
    }

    /// An outcome that changed the document.
    pub fn changed(message: impl Into<String>) -> Self {
        Outcome { message: message.into(), data: serde_json::Value::Null, changed: true, needs_input: None }
    }

    /// An outcome that says the command is **waiting** for an answer.
    ///
    /// It is not a refusal and not a change: the command asked, the host
    /// has to answer, and the document is as it was.
    pub fn needs_input(question: Question) -> Self {
        let message = format!("waiting for `{}`: {}", question.name, question.help);
        let data = serde_json::json!({
            "status": "needs_input",
            "question": question.to_json(),
        });
        Outcome { message, data, changed: false, needs_input: Some(question) }
    }

    /// The data the caller gets back.
    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = data;
        self
    }

    /// Whether the document changed, when the command knows.
    ///
    /// A command that sets a value to what it already was has not changed
    /// anything, and saying so is the difference between an undo entry and
    /// none.
    pub fn changed_if(mut self, changed: bool) -> Self {
        self.changed = changed;
        self
    }
}

/// The documented type of one parameter, as it is published.
///
/// This is what the schema, the catalogue and the generated documents read.
/// It is written by the derive macro from the **types** of the command's
/// fields, so it cannot disagree with the code that reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamDoc {
    /// The parameter's name.
    pub name: &'static str,
    /// What kind of value it takes.
    pub kind: Doc,
    /// Whether the caller has to give it.
    pub required: bool,
    /// One line about it.
    pub help: &'static str,
    /// The other spelling of this parameter, if it has one.
    pub alternative: Option<&'static str>,
    /// The kind's **own name**, when the kind has one.
    ///
    /// A plugin's kind: `length`, `angle`. The shape is in
    /// [`Self::kind`] and the name is here, so that a schema can say
    /// both.
    pub type_name: Option<&'static str>,
    /// The **unit** the value is in, when the kind has one.
    pub unit: Option<&'static str>,
    /// The kind of the **other spelling**, when the parameter has one.
    ///
    /// A parameter with two spellings has two kinds: `node` is a node's
    /// id and `node_name` is a name. The declaration says so, and the
    /// schema publishes each spelling with its own shape — so the shape
    /// that is told is the shape that is taken.
    pub alternative_kind: Option<Doc>,
    /// Whether the **other spelling** takes a string as well.
    ///
    /// The same truth as [`Self::accepts_text`], said about the second
    /// spelling: a kind that takes a string says so for each way it is
    /// written.
    pub alternative_accepts_text: bool,
    /// Whether the kind takes a **string** as well as its own shape.
    ///
    /// A length is a number, and `25mm` is a length too: the string is
    /// the same value in the caller's own spelling. A kind that says so
    /// says it here, and the schema and the session read the same
    /// answer — so the shape an agent is told is the shape that is
    /// taken.
    pub accepts_text: bool,
}

impl ParamDoc {
    /// A parameter of a command that is **made while the program runs**.
    ///
    /// A parameter's names are `&'static str`, and a name that arrives
    /// at run time cannot be static: the two are **leaked**, once each,
    /// which is the same trade [`crate::CommandSpec::dynamic`] makes.
    ///
    /// The **kind** and the **help** are the SDK's own: the help is what
    /// an agent is told about the parameter, and the kind is what the
    /// reader refuses.
    pub fn dynamic(name: &str, kind: Doc, required: bool, help: &str) -> Self {
        ParamDoc {
            name: crate::plugin::leak(name.to_string()),
            kind,
            required,
            help: crate::plugin::leak(help.to_string()),
            alternative: None,
            alternative_kind: None,
            type_name: None,
            unit: None,
            accepts_text: false,
            alternative_accepts_text: false,
        }
    }

    /// A required parameter.
    pub const fn required(name: &'static str, kind: Doc, help: &'static str) -> Self {
        ParamDoc {
            name,
            kind,
            required: true,
            help,
            alternative: None,
            alternative_kind: None,
            type_name: None,
            unit: None,
            accepts_text: false,
            alternative_accepts_text: false,
        }
    }

    /// An optional parameter.
    pub const fn optional(name: &'static str, kind: Doc, help: &'static str) -> Self {
        ParamDoc {
            name,
            kind,
            required: false,
            help,
            alternative: None,
            alternative_kind: None,
            type_name: None,
            unit: None,
            accepts_text: false,
            alternative_accepts_text: false,
        }
    }

    /// The parameter with the kind's **own name** on it.
    ///
    /// The shape is unchanged: this says what the number **is**, and the
    /// shape says what it looks like.
    pub const fn with_type_name(mut self, type_name: Option<&'static str>) -> Self {
        self.type_name = type_name;
        self
    }

    /// The parameter with the **unit** on it.
    pub const fn with_unit(mut self, unit: Option<&'static str>) -> Self {
        self.unit = unit;
        self
    }

    /// The parameter whose **other spelling** takes a string as well.
    pub const fn with_alternative_accepts_text(mut self, accepts_text: bool) -> Self {
        self.alternative_accepts_text = accepts_text;
        self
    }

    /// The parameter whose kind takes a **string** as well.
    ///
    /// The kind says so, and the declaration says so, and the schema and
    /// the session read the same answer.
    pub const fn with_accepts_text(mut self, accepts_text: bool) -> Self {
        self.accepts_text = accepts_text;
        self
    }

    /// A parameter with a second spelling.
    ///
    /// The pair is required; neither half is. §116 of the tree this
    /// replaces said it, and it is still true.
    ///
    /// **The second spelling says what it is.** A pair is two kinds —
    /// `node` is a node's id and `node_name` is a name — so the second
    /// one's kind is part of the declaration and not something the
    /// caller may leave out: a declaration that does not say what the
    /// second spelling takes is a declaration the schema has to guess
    /// about.
    pub const fn either(
        name: &'static str,
        kind: Doc,
        alternative_kind: Doc,
        help: &'static str,
        alternative: &'static str,
    ) -> Self {
        ParamDoc {
            name,
            kind,
            required: false,
            help,
            alternative: Some(alternative),
            alternative_kind: Some(alternative_kind),
            type_name: None,
            unit: None,
            accepts_text: false,
            alternative_accepts_text: false,
        }
    }

    /// Whether a person has to fill this in.
    pub fn needed(&self) -> bool {
        self.required || self.alternative.is_some()
    }
}
