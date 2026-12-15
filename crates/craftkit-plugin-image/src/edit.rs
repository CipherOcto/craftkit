//! **Picture edits**: the background removed, the watermark removed.
//!
//! A **picture** in this battery is a size and a file: the pixels are the
//! stream's, and the document holds what the picture is. Removing a
//! background or a watermark is work the upstream sends to a provider —
//! a job with an id of its own that finishes later, by an event from
//! outside the process — and the picture that comes back is a new file.
//!
//! So the two commands here record the edit the picture is to have and
//! open the **task** that carries the work out. The task is the tree's
//! own durable task, and the edit is kept in the picture's payload under
//! `edits`: the picture says that its background is removed (or that its
//! watermark is), and the document's history holds it.
//!
//! # What the port found
//!
//! - **The work outlives the process.** The upstream polls the provider
//!   until the job finishes; here the job is a task of the session's
//!   registry — pending, running, done — and the provider's own id is the
//!   task's **handle**, attached the way `art.generate` attaches it.
//! - **The edit is a fact about the picture.** It is kept in the picture's
//!   payload, not in a window, so it travels with the document and the
//!   history holds it.
//! - **The tree does not do the work itself.** It decodes no video and
//!   makes no outbound call; the pixels are the provider's, and the tree
//!   records the edit and carries the task.
//! - **An edit that is already there is refused by name**, because a
//!   second removal of a background that is gone is not a second removal.
//!
//! # What it does not do
//!
//! - **There is no outbound call and no credential.** The task is the
//!   door the outside world comes in by.
//! - **The pixels are not touched**: the edit says what the picture is
//!   to show, and the file the provider returns is the file the stream
//!   names.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Session, Text};

/// The kind of node a picture is.
const PICTURE_KIND: &str = "image.picture";

/// The edits a picture may carry, and an edit that is one of them.
const EDITS: &[&str] = &["background", "watermark"];

/// The picture an edit is for, and a refusal when the node is not one.
fn picture<'a>(session: &'a Session, id: u64, command: &str) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(node) = session.document().node(id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no picture `{id}`"),
        });
    };
    if node.kind != PICTURE_KIND {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("`{id}` is not a picture: it is a `{}`", node.kind),
        });
    }
    Ok(node)
}

/// The edits a picture carries.
fn edits_of(node: &craftkit_sdk::Node) -> Vec<String> {
    node.data
        .get("edits")
        .and_then(|edits| edits.as_array())
        .map(|edits| edits.iter().filter_map(|edit| edit.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// Record the edit on the picture, and open the task that does the work.
fn remove(
    session: &mut Session,
    picture_id: u64,
    edit: &str,
    handle: Option<&Text>,
    command: &str,
) -> Result<Outcome, EngineError> {
    let node = picture(session, picture_id, command)?;
    let mut edits = edits_of(node);
    if edits.iter().any(|held| held == edit) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the {edit} of the picture `{picture_id}` is already removed"),
        });
    }
    let task = session.tasks_mut().register(command);
    session
        .tasks_mut()
        .start(task)
        .map_err(|message| EngineError::Failed { id: command.to_string(), message })?;
    if let Some(handle) = handle {
        let handle = handle.0.trim().to_string();
        if !handle.is_empty() {
            session
                .tasks_mut()
                .attach(task, handle.clone())
                .map_err(|message| EngineError::Failed { id: command.to_string(), message })?;
        }
    }
    let handle = session.tasks().task(task).and_then(|found| found.handle.clone());
    edits.push(edit.to_string());
    edits.sort_by_key(|held| EDITS.iter().position(|known| known == held).unwrap_or(usize::MAX));
    let Some(node) = session.document_mut()?.node_mut(picture_id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no picture `{picture_id}`"),
        });
    };
    node.data["edits"] = json!(edits.clone());
    Ok(Outcome::changed(format!(
        "the {edit} of the picture `{picture_id}` is removed, and the work is task {task}"
    ))
    .with_data(json!({
        "picture": picture_id,
        "edit": edit,
        "edits": edits,
        "task": task,
        "handle": handle,
    })))
}

/// **Remove** the **background** of a picture.
///
/// The picture records the edit, and the work is a task of the session's
/// registry. The provider's own id for the work is the task's handle, and
/// it may come later.
#[derive(Command)]
#[command(
    id = "image.background.remove",
    label = "Remove background",
    area = "image",
    layer = "image",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveBackground {
    /// The picture.
    pub picture: NodeRef,
    /// The provider's own id for the work, if it has one already.
    pub handle: Option<Text>,
}

impl RemoveBackground {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        remove(session, self.picture.0, "background", self.handle.as_ref(), "image.background.remove")
    }
}

/// **Remove** the **watermark** of a picture.
///
/// The picture records the edit, and the work is a task of the session's
/// registry. The provider's own id for the work is the task's handle, and
/// it may come later.
#[derive(Command)]
#[command(
    id = "image.watermark.remove",
    label = "Remove watermark",
    area = "image",
    layer = "image",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveWatermark {
    /// The picture.
    pub picture: NodeRef,
    /// The provider's own id for the work, if it has one already.
    pub handle: Option<Text>,
}

impl RemoveWatermark {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        remove(session, self.picture.0, "watermark", self.handle.as_ref(), "image.watermark.remove")
    }
}
