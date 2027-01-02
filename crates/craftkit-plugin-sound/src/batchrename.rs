//! **Batch track rename**: renaming several tracks in one step, and a preview
//! that plans the same names from the same parameters.
//!
//! A rename is a chain of stages, in the tree's order: **replace** (a find
//! and replacement, or clearing the name), **trim** characters from the
//! beginning and the end, **add** a prefix and a suffix, and **numbering**
//! (digits placed at the beginning or the end, before or after the name's
//! text). The same planner makes the preview and the apply, so a preview that
//! says `valid` is a plan the apply makes.
//!
//! # What the port found
//!
//! - **There is no selection to rename.** The upstream renames the selected
//!   tracks when no target is named; a command here has no selection, so
//!   `track` or `tracks` names the targets — by id or by a name that belongs
//!   to one track.
//! - **There is no session revision to guard the apply.** The upstream preview
//!   carries a revision and an apply refuses a stale one; here the preview and
//!   the apply plan from the parameters and the tree as it is now.
//! - **Names may repeat.** The tree's names are labels and its ids are the
//!   identity, and the battery's single rename allows two tracks with one
//!   name, so a batch does not refuse a collision; it does refuse an empty
//!   name and one longer than the tree's bound.
//! - **No folder bus is renamed.** Upstream renames a folder's input bus with
//!   the folder; a folder here is a node that groups tracks and has no bus.
//! - **The bounds are the upstream ones**: at most 4096 targets, 256 UTF-8
//!   bytes of find, replacement, prefix and suffix text, a name of at most
//!   the tree's 256 characters, and intermediate names of at most 1024 bytes.
//!   A name over the tree's bound is refused, not cut.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Document, EngineError, Outcome};

use crate::rename::MAX_NAME_CHARS;

/// The most tracks one batch renames.
const MAX_TARGETS: usize = 4096;
/// The most bytes one piece of replacement text may have.
const MAX_TEXT_BYTES: usize = 256;
/// The most bytes an intermediate name may have.
const MAX_WORK_BYTES: usize = 1024;

/// A refusal of the command.
fn failed(id: &str, message: impl Into<String>) -> EngineError {
    EngineError::Failed { id: id.to_string(), message: message.into() }
}

/// An object, with only the fields a stage has.
fn object_of<'a>(
    id: &str,
    value: &'a Json,
    what: &str,
    allowed: &[&str],
) -> Result<&'a Map<String, Json>, EngineError> {
    let object = value.as_object().ok_or_else(|| failed(id, format!("`{what}` must be an object")))?;
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(failed(id, format!("unknown field `{key}` in `{what}`")));
        }
    }
    Ok(object)
}

/// Text, bounded in UTF-8 bytes.
fn text_of(id: &str, value: &Json, what: &str) -> Result<String, EngineError> {
    let text = value.as_str().ok_or_else(|| failed(id, format!("`{what}` must be text")))?;
    if text.len() > MAX_TEXT_BYTES {
        return Err(failed(
            id,
            "Find, replacement, prefix and suffix text are limited to 256 UTF-8 bytes each",
        ));
    }
    Ok(text.to_string())
}

/// A whole number from zero, or a refusal.
fn count_of(id: &str, value: &Json, what: &str) -> Result<u64, EngineError> {
    value.as_u64().ok_or_else(|| failed(id, format!("`{what}` must be a whole number from zero")))
}

/// A true or false flag, or a refusal.
fn flag_of(id: &str, value: &Json, what: &str) -> Result<bool, EngineError> {
    value.as_bool().ok_or_else(|| failed(id, format!("`{what}` must be true or false")))
}

#[derive(Default, Clone)]
struct Replace {
    clear: bool,
    find: String,
    with: String,
}

#[derive(Default, Clone)]
struct Trim {
    beginning: u64,
    end: u64,
}

#[derive(Default, Clone)]
struct Add {
    prefix: String,
    suffix: String,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Position {
    #[default]
    Beginning,
    End,
}

#[derive(Clone)]
struct Numbering {
    position: Position,
    start: u64,
    increment: u64,
    places: usize,
    separator: String,
}

impl Default for Numbering {
    fn default() -> Self {
        Numbering {
            position: Position::Beginning,
            start: 1,
            increment: 1,
            places: 1,
            separator: String::new(),
        }
    }
}

#[derive(Default, Clone)]
struct Params {
    replace: Option<Replace>,
    trim: Option<Trim>,
    add: Option<Add>,
    numbering: Option<Numbering>,
}

/// The stages of a rename, read from the parameters.
fn params_of(
    id: &str,
    replace: Option<&Json>,
    trim: Option<&Json>,
    add: Option<&Json>,
    numbering: Option<&Json>,
) -> Result<Params, EngineError> {
    let mut params = Params::default();
    if let Some(value) = replace {
        let object = object_of(id, value, "replace", &["clear", "find", "with"])?;
        let mut stage = Replace::default();
        if let Some(clear) = object.get("clear") {
            stage.clear = flag_of(id, clear, "replace.clear")?;
        }
        if let Some(find) = object.get("find") {
            stage.find = text_of(id, find, "replace.find")?;
        }
        if let Some(with) = object.get("with") {
            stage.with = text_of(id, with, "replace.with")?;
        }
        if !stage.clear && stage.find.is_empty() {
            return Err(failed(id, "Replace needs nonempty Find text or Clear Existing Name"));
        }
        params.replace = Some(stage);
    }
    if let Some(value) = trim {
        let object = object_of(id, value, "trim", &["beginning", "end"])?;
        let mut stage = Trim::default();
        if let Some(beginning) = object.get("beginning") {
            stage.beginning = count_of(id, beginning, "trim.beginning")?;
        }
        if let Some(end) = object.get("end") {
            stage.end = count_of(id, end, "trim.end")?;
        }
        if stage.beginning > MAX_WORK_BYTES as u64 || stage.end > MAX_WORK_BYTES as u64 {
            return Err(failed(id, "trim counts must be integers from 0 to 1024"));
        }
        params.trim = Some(stage);
    }
    if let Some(value) = add {
        let object = object_of(id, value, "add", &["prefix", "suffix"])?;
        let mut stage = Add::default();
        if let Some(prefix) = object.get("prefix") {
            stage.prefix = text_of(id, prefix, "add.prefix")?;
        }
        if let Some(suffix) = object.get("suffix") {
            stage.suffix = text_of(id, suffix, "add.suffix")?;
        }
        params.add = Some(stage);
    }
    if let Some(value) = numbering {
        let object =
            object_of(id, value, "numbering", &["position", "start", "increment", "places", "separator"])?;
        let mut stage = Numbering::default();
        if let Some(position) = object.get("position") {
            let label = position
                .as_str()
                .ok_or_else(|| failed(id, "`numbering.position` must be `beginning` or `end`"))?;
            stage.position = match label {
                "beginning" => Position::Beginning,
                "end" => Position::End,
                _ => return Err(failed(id, "`numbering.position` must be `beginning` or `end`")),
            };
        }
        if let Some(start) = object.get("start") {
            stage.start = count_of(id, start, "numbering.start")?;
        }
        if let Some(increment) = object.get("increment") {
            stage.increment = count_of(id, increment, "numbering.increment")?;
        }
        if let Some(places) = object.get("places") {
            let places = count_of(id, places, "numbering.places")?;
            if !(1..=20).contains(&places) {
                return Err(failed(id, "numbering places must be an integer from 1 to 20"));
            }
            stage.places = places as usize;
        }
        if let Some(separator) = object.get("separator") {
            let text = separator.as_str().ok_or_else(|| failed(id, "`numbering.separator` must be text"))?;
            if text.len() > 4 || text.chars().count() > 1 {
                return Err(failed(id, "numbering separator must be empty or one Unicode scalar"));
            }
            stage.separator = text.to_string();
        }
        params.numbering = Some(stage);
    }
    Ok(params)
}

/// A string with more text added, refused past the working limit.
fn append(out: &mut String, text: &str) -> Result<(), String> {
    if out.len().saturating_add(text.len()) > MAX_WORK_BYTES {
        return Err("intermediate names are limited to 1024 UTF-8 bytes".to_string());
    }
    out.push_str(text);
    Ok(())
}

/// The new name a track's old name becomes under the stages, at its place in
/// the batch.
fn transform(old: &str, index: usize, params: &Params) -> Result<String, String> {
    if old.len() > MAX_WORK_BYTES {
        return Err("existing name exceeds the 1024-byte working limit".to_string());
    }
    let mut name = old.to_string();
    if let Some(stage) = &params.replace {
        if stage.clear {
            name.clear();
        } else {
            let mut out = String::new();
            let mut rest = name.as_str();
            while let Some(at) = rest.find(&stage.find) {
                append(&mut out, rest.get(..at).unwrap_or_default())?;
                append(&mut out, &stage.with)?;
                rest = rest.get(at.saturating_add(stage.find.len())..).unwrap_or_default();
            }
            append(&mut out, rest)?;
            name = out;
        }
    }
    if let Some(stage) = &params.trim {
        let chars = name.chars().count();
        let begin = usize::try_from(stage.beginning).unwrap_or(usize::MAX).min(chars);
        let end = usize::try_from(stage.end).unwrap_or(usize::MAX);
        name = name.chars().skip(begin).take(chars.saturating_sub(begin).saturating_sub(end)).collect();
    }
    if let Some(stage) = &params.add {
        let mut out = String::new();
        append(&mut out, &stage.prefix)?;
        append(&mut out, &name)?;
        append(&mut out, &stage.suffix)?;
        name = out;
    }
    if let Some(stage) = &params.numbering {
        let index = u64::try_from(index).map_err(|_| "too many numbering steps")?;
        let value = stage
            .increment
            .checked_mul(index)
            .and_then(|value| stage.start.checked_add(value))
            .ok_or_else(|| "numbering exceeds u64".to_string())?;
        let digits = format!("{value:0width$}", width = stage.places);
        let mut out = String::new();
        let separator = if name.is_empty() { "" } else { &stage.separator };
        match stage.position {
            Position::Beginning => {
                append(&mut out, &digits)?;
                append(&mut out, separator)?;
                append(&mut out, &name)?;
            }
            Position::End => {
                append(&mut out, &name)?;
                append(&mut out, separator)?;
                append(&mut out, &digits)?;
            }
        }
        name = out;
    }
    Ok(name.trim().to_string())
}

/// A target: a track id, or a name that belongs to one track.
fn resolve_target(document: &Document, id: &str, value: &Json) -> Result<u64, EngineError> {
    match value {
        Json::Number(number) => {
            let Some(track) = number.as_u64() else {
                return Err(failed(
                    id,
                    "targets must be integer track IDs or names of at most 1024 UTF-8 bytes",
                ));
            };
            match document.node(track) {
                Some(node) if node.kind == "sound.track" => Ok(track),
                Some(node) => {
                    Err(failed(id, format!("the node `{track}` is a `{}` and not a track", node.kind)))
                }
                None => Err(failed(id, format!("there is no track `{track}`"))),
            }
        }
        Json::String(name) => {
            if name.len() > MAX_WORK_BYTES {
                return Err(failed(
                    id,
                    "targets must be integer track IDs or names of at most 1024 UTF-8 bytes",
                ));
            }
            let found: Vec<u64> = document
                .walk()
                .filter(|node| node.kind == "sound.track" && node.name == *name)
                .map(|node| node.id)
                .collect();
            match found.len() {
                0 => Err(failed(id, format!("there is no track named `{name}`"))),
                1 => found.first().copied().ok_or_else(|| failed(id, "there is no track")),
                _ => Err(failed(
                    id,
                    format!("the name `{name}` belongs to more than one track; name its id instead"),
                )),
            }
        }
        _ => Err(failed(id, "targets must be integer track IDs or names of at most 1024 UTF-8 bytes")),
    }
}

/// The tracks a batch names, in the order they are named, with each one only
/// once.
fn targets_of(
    document: &Document,
    id: &str,
    tracks: Option<&Json>,
    track: Option<&Json>,
) -> Result<Vec<u64>, EngineError> {
    if tracks.is_some() && track.is_some() {
        return Err(failed(id, "pass either `track` or `tracks`, not both"));
    }
    let items: Vec<&Json> = match (tracks, track) {
        (Some(tracks), None) => {
            let list = tracks.as_array().ok_or_else(|| failed(id, "`tracks` must be an array"))?;
            if list.len() > MAX_TARGETS {
                return Err(failed(id, "at most 4096 tracks can be renamed together"));
            }
            list.iter().collect()
        }
        (None, Some(track)) => vec![track],
        (None, None) => {
            return Err(failed(id, "name the tracks to rename: `track` or `tracks`"));
        }
        (Some(_), Some(_)) => return Err(failed(id, "pass either `track` or `tracks`, not both")),
    };
    let mut ids = Vec::new();
    for item in items {
        let track = resolve_target(document, id, item)?;
        if ids.contains(&track) {
            return Err(failed(id, "a track can appear only once in a batch"));
        }
        ids.push(track);
    }
    Ok(ids)
}

/// One row of a plan.
struct Row {
    id: u64,
    old: String,
    name: String,
    error: Option<String>,
}

/// The plan of a batch: the rows in the document's track order.
struct Plan {
    rows: Vec<Row>,
}

impl Plan {
    fn valid(&self) -> bool {
        self.rows.iter().all(|row| row.error.is_none())
    }

    fn changed(&self) -> usize {
        self.rows.iter().filter(|row| row.error.is_none() && row.name != row.old).count()
    }

    fn value(&self) -> Json {
        let rows: Vec<Json> = self
            .rows
            .iter()
            .map(|row| {
                json!({
                    "track": row.id,
                    "old": row.old,
                    "name": row.name,
                    "error": row.error,
                })
            })
            .collect();
        json!({
            "valid": self.valid(),
            "changed": self.changed(),
            "rows": rows,
        })
    }
}

/// The stage parameters as they arrive, before they are read.
struct Stages<'a> {
    replace: Option<&'a Json>,
    trim: Option<&'a Json>,
    add: Option<&'a Json>,
    numbering: Option<&'a Json>,
}

/// Plan a batch from the parameters, refused when the request cannot be a
/// batch at all.
fn plan(
    id: &str,
    document: &Document,
    tracks: Option<&Json>,
    track: Option<&Json>,
    stages: Stages<'_>,
) -> Result<Plan, EngineError> {
    let params = params_of(id, stages.replace, stages.trim, stages.add, stages.numbering)?;
    let ids = targets_of(document, id, tracks, track)?;
    let mut rows = Vec::with_capacity(ids.len());
    for node in document.walk().filter(|node| node.kind == "sound.track" && ids.contains(&node.id)) {
        let index = rows.len();
        let old = node.name.clone();
        let (name, error) = match transform(&node.name, index, &params) {
            Ok(name) => {
                let error = if name.is_empty() {
                    Some("name must not be empty".to_string())
                } else if name.chars().count() > MAX_NAME_CHARS {
                    Some(format!("name exceeds {MAX_NAME_CHARS} Unicode scalars; shorten it before applying"))
                } else {
                    None
                };
                (name, error)
            }
            Err(error) => (String::new(), Some(error)),
        };
        rows.push(Row { id: node.id, old, name, error });
    }
    Ok(Plan { rows })
}

commands! {
    /// **Preview a batch track rename**: the same plan the apply makes.
    ///
    /// The parameters are the apply's. Every row says the track, its old
    /// name, the new name and the reason it cannot take it; `valid` says every
    /// row has no error and `changed` counts the rows whose name changes. A
    /// request that cannot be a batch — no target, both `track` and `tracks`,
    /// a repeated or missing target, a malformed stage or a value past its
    /// bound — is refused by name.
    sound.track.rename.preview {
        area: "sound",
        layer: "sound",
        icon: "pencil",
        menu: ("Track", "Rename"),
        params: {
            /// The tracks to rename, by id or by name.
            tracks: Option<Json>,
            /// One track to rename, by id or by name.
            track: Option<Json>,
            /// Replace text in each name: `{clear?, find, with}`.
            replace: Option<Json>,
            /// Trim characters from each name: `{beginning?, end?}`.
            trim: Option<Json>,
            /// Add to each name: `{prefix?, suffix?}`.
            add: Option<Json>,
            /// Number each name: `{position?, start?, increment?, places?, separator?}`.
            numbering: Option<Json>,
        },
        run: {
            let id = "sound.track.rename.preview".to_string();
            let plan = plan(
                &id,
                session.document(),
                self.tracks.as_ref(),
                self.track.as_ref(),
                Stages {
                    replace: self.replace.as_ref(),
                    trim: self.trim.as_ref(),
                    add: self.add.as_ref(),
                    numbering: self.numbering.as_ref(),
                },
            )?;
            let value = plan.value();
            Ok(Outcome::new(format!(
                "the plan renames {} of {} tracks",
                plan.changed(),
                plan.rows.len()
            ))
            .with_data(value))
        }
    }

    /// **Batch rename tracks** in one step, from the same plan the preview
    /// gives.
    ///
    /// The stages run in the tree's order: replace (or clear), trim, add a
    /// prefix and suffix, number. The rows are in the document's track order
    /// and numbering counts them in that order. Any row with an error refuses
    /// the whole apply and changes nothing; a batch whose names all stay the
    /// same changes nothing and leaves no undo step; one undo takes the whole
    /// rename back.
    sound.track.rename.batch {
        area: "sound",
        layer: "sound",
        icon: "pencil",
        mutates,
        undoable,
        menu: ("Track", "Rename"),
        params: {
            /// The tracks to rename, by id or by name.
            tracks: Option<Json>,
            /// One track to rename, by id or by name.
            track: Option<Json>,
            /// Replace text in each name: `{clear?, find, with}`.
            replace: Option<Json>,
            /// Trim characters from each name: `{beginning?, end?}`.
            trim: Option<Json>,
            /// Add to each name: `{prefix?, suffix?}`.
            add: Option<Json>,
            /// Number each name: `{position?, start?, increment?, places?, separator?}`.
            numbering: Option<Json>,
        },
        run: {
            let id = "sound.track.rename.batch".to_string();
            let plan = plan(
                &id,
                session.document(),
                self.tracks.as_ref(),
                self.track.as_ref(),
                Stages {
                    replace: self.replace.as_ref(),
                    trim: self.trim.as_ref(),
                    add: self.add.as_ref(),
                    numbering: self.numbering.as_ref(),
                },
            )?;
            if !plan.valid() {
                let message = plan
                    .rows
                    .iter()
                    .find_map(|row| row.error.clone())
                    .unwrap_or_else(|| "invalid names".to_string());
                return Err(failed(&id, message));
            }
            let changed = plan.changed();
            if changed > 0 {
                for row in &plan.rows {
                    if row.name != row.old
                        && let Some(node) = session.document_mut()?.node_mut(row.id)
                    {
                        node.name = row.name.clone();
                    }
                }
            }
            let value = plan.value();
            Ok(Outcome::new(format!("renamed {changed} tracks"))
                .with_data(value)
                .changed_if(changed > 0))
        }
    }
}
