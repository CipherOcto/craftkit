//! What is **drawn around the composition**: the background and the guides.
//!
//! The background is what is behind the composition — a colour or a blur
//! — and the guides are the lines a front end draws over it to help a
//! person compose. Both are **settings of the project** and not nodes on
//! the timeline: they are not part of the composition, they are what
//! surrounds it.
//!
//! # What the port found
//!
//! - **The background is one of two things, not both.** The upstream's
//!   background is a union: a colour or a blur. Here the background says
//!   which of the two it is, and the command that sets one sets the
//!   other away.
//! - **A colour is written the way a person writes one.** The colour is
//!   a `#rrggbb` text, checked by the kit's own reader; a text that is
//!   not a colour is refused by name.
//! - **A blur is an intensity above zero**, and the upstream's three
//!   presets are three numbers a front end may offer.
//! - **A guide is a kind, and the crate knows three**: thirds, the grid,
//!   and the safe area. A kind the crate does not know is refused by
//!   name. A guide is set on or off, and the same command flips it when
//!   it is not told which.
//!
//! # What it does not do
//!
//! - **The upstream's platform guides are not here**: the TikTok, the
//!   Reels and the Shorts layouts are one front end's definitions, and
//!   the plan's three kinds are the tree's own.
//! - **The blur is a number, not a shading.** The renderer that blurs
//!   the background is not this battery's.

use craftkit_derive::Command;

use craftkit_sdk::Colour;
use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session, Text};

/// The guide kinds the crate knows: thirds, the grid, and the safe area.
const GUIDE_KINDS: &[&str] = &["thirds", "grid", "safe"];

/// The project a background or a guide command is about, and a refusal
/// when the node is not one.
fn project_node<'a>(
    session: &'a Session,
    id: u64,
    command: &str,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(node) = session.document().node(id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no project `{id}`"),
        });
    };
    if node.kind != "art.project" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("`{id}` is not a project"),
        });
    }
    Ok(node)
}

/// **Set** the background of a project to a **colour**.
#[derive(Command)]
#[command(
    id = "art.background.color",
    label = "Background colour",
    area = "art",
    layer = "art",
    icon = "palette",
    mutates,
    undoable
)]
pub struct BackgroundColor {
    /// The project.
    pub project: NodeRef,
    /// The colour, written `#rrggbb`.
    pub color: Text,
}

impl BackgroundColor {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.background.color";
        let project = self.project.0;
        project_node(session, project, ID)?;
        let text = self.color.0.trim().to_lowercase();
        Colour::from_hex(&text).map_err(|message| EngineError::Failed { id: ID.to_string(), message })?;
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        node.data["background"] = json!({ "type": "color", "color": text });
        Ok(Outcome::changed(format!("the background is {text}"))
            .with_data(json!({ "project": project, "background": node.data["background"] })))
    }
}

/// **Set** the background of a project to a **blur**.
#[derive(Command)]
#[command(
    id = "art.background.blur",
    label = "Background blur",
    area = "art",
    layer = "art",
    icon = "blur",
    mutates,
    undoable
)]
pub struct BackgroundBlur {
    /// The project.
    pub project: NodeRef,
    /// How strong the blur is.
    pub intensity: Number,
}

impl BackgroundBlur {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.background.blur";
        let project = self.project.0;
        project_node(session, project, ID)?;
        let value = self.intensity.0;
        if !value.is_finite() || value < 0.0 {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("a blur intensity is a number from zero up, and this is {value}"),
            });
        }
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        node.data["background"] = json!({ "type": "blur", "intensity": value });
        Ok(Outcome::changed(format!("the background is a blur of {value}"))
            .with_data(json!({ "project": project, "background": node.data["background"] })))
    }
}

/// **Set** a guide of a project on or off.
///
/// The guide is one of `thirds`, `grid` or `safe`. When `on` is not
/// given, the guide flips.
#[derive(Command)]
#[command(
    id = "art.guides.set",
    label = "Guides",
    area = "art",
    layer = "art",
    icon = "grid",
    mutates,
    undoable
)]
pub struct GuidesSet {
    /// The project.
    pub project: NodeRef,
    /// Which guide: `thirds`, `grid` or `safe`.
    pub guide: Text,
    /// Whether the guide is drawn. When it is not given, the guide flips.
    pub on: Option<Bool>,
}

impl GuidesSet {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.guides.set";
        let project = self.project.0;
        let node = project_node(session, project, ID)?;
        let kind = self.guide.0.trim().to_string();
        if !GUIDE_KINDS.contains(&kind.as_str()) {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no guide of kind `{kind}`: a guide is thirds, grid or safe"),
            });
        }
        let mut guides: Vec<String> = node
            .data
            .get("guides")
            .and_then(|guides| guides.as_array())
            .map(|guides| guides.iter().filter_map(|guide| guide.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let was = guides.contains(&kind);
        let on = self.on.map(|on| on.0).unwrap_or(!was);
        guides.retain(|guide| *guide != kind);
        if on {
            guides.push(kind.clone());
        }
        // The order of the guides is the order of the kinds, so the same
        // set of guides is always written the same way.
        guides.sort_by_key(|guide| GUIDE_KINDS.iter().position(|known| known == guide).unwrap_or(usize::MAX));
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        node.data["guides"] = json!(guides.clone());
        Ok(Outcome::changed(format!("the guide `{kind}` is {}", if on { "on" } else { "off" }))
            .with_data(serde_json::json!({ "project": project, "guide": kind, "on": on, "guides": guides })))
    }
}
