//! The **media library** of a project: the list of assets it plays.
//!
//! The upstream's editor keeps a list of **media assets** beside the
//! project: each one an id, a name, a kind, and — the things the timeline
//! needs — its width, its height and its duration. An element on the
//! timeline plays one of them.
//!
//! # What the port found
//!
//! - **An asset is a token, not a file.** The art battery's elements play
//!   a `media` token, and an asset carries the token it is; the file's
//!   own metadata — its size, when it was last modified, its object URL
//!   — is the host's business, not the document's.
//! - **The library is a setting of the project**, kept in the project's
//!   payload under `media`, the way the canvas, the background and the
//!   guides are. It travels with the document and the history holds it.
//! - **A token is held by one asset.** The project refuses a second asset
//!   with the token an asset already has, because the timeline looks an
//!   element's media up by its token.
//! - **Removing an asset takes its elements with it.** The upstream
//!   removes the elements that play the media of the asset it removes;
//!   here the elements that play the asset's token are removed and
//!   counted in the answer.
//! - **A kind this crate does not know is refused by name**: media is
//!   image, video or audio.
//!
//! # What it does not do
//!
//! - **There is no file and no object URL.** An asset is what the
//!   timeline knows about a piece of media: a token, a name, a kind and
//!   its size and length. The bytes are where the host keeps them.
//! - **The upstream's frame-rate ratchet is not here.** Adding an asset
//!   of a higher frame rate than the project's raises the project's rate
//!   upstream; here the asset does not touch the project's settings, and
//!   a project's frame rate is set by its own command.
//! - **The upstream's waveform and video caches are not here**: this
//!   battery derives nothing from a media file.

use craftkit_derive::Command;

use craftkit_sdk::serde_json::{self, json};
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session, Text};

/// The kinds of media the crate knows: image, video and audio.
const MEDIA_TYPES: &[&str] = &["image", "video", "audio"];

/// The project a media command is about, and a refusal when the node is
/// not one.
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

/// The assets of a project, as they are stored in its payload.
fn assets_of(node: &craftkit_sdk::Node) -> Vec<serde_json::Value> {
    node.data.get("media").and_then(|media| media.as_array()).cloned().unwrap_or_default()
}

/// A whole number above zero, or a refusal.
fn above_zero(value: Number, what: &str, id: &str) -> Result<u64, EngineError> {
    if !value.0.is_finite() || value.0 <= 0.0 || value.0.fract() != 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a whole number above zero"),
        });
    }
    Ok(value.0 as u64)
}

/// The id the next asset of a library takes: one more than the largest
/// id in it, so that an id is never used twice.
fn next_id(assets: &[serde_json::Value]) -> u64 {
    assets.iter().filter_map(|asset| asset.get("id").and_then(|id| id.as_u64())).max().unwrap_or(0) + 1
}

/// **Add** a media asset to a project's library.
#[derive(Command)]
#[command(
    id = "art.media.add",
    label = "Add media",
    area = "art",
    layer = "art",
    icon = "plus",
    mutates,
    undoable
)]
pub struct AddMedia {
    /// The project.
    pub project: NodeRef,
    /// What to call it.
    pub name: Text,
    /// What kind of media it is: `image`, `video` or `audio`.
    pub media_type: Text,
    /// The token it is: what the elements that play it name.
    pub media: Text,
    /// How wide it is, in pixels.
    pub width: Option<Number>,
    /// How tall it is, in pixels.
    pub height: Option<Number>,
    /// How long it is, in ticks.
    pub duration: Option<Number>,
}

impl AddMedia {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.media.add";
        let project = self.project.0;
        let node = project_node(session, project, ID)?;
        let name = self.name.0.trim().to_string();
        if name.is_empty() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "a media asset has a name".to_string(),
            });
        }
        let kind = self.media_type.0.trim().to_string();
        if !MEDIA_TYPES.contains(&kind.as_str()) {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no media of type `{kind}`: media is image, video or audio"),
            });
        }
        let token = self.media.0.trim().to_string();
        if token.is_empty() {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: "a media asset is a token, and this token is empty".to_string(),
            });
        }
        let mut assets = assets_of(node);
        if assets
            .iter()
            .any(|asset| asset.get("media").and_then(|media| media.as_str()) == Some(token.as_str()))
        {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("the project already has an asset for the token `{token}`"),
            });
        }
        let width = match &self.width {
            Some(width) => Some(above_zero(*width, "a width", ID)?),
            None => None,
        };
        let height = match &self.height {
            Some(height) => Some(above_zero(*height, "a height", ID)?),
            None => None,
        };
        let duration = match &self.duration {
            Some(duration) => Some(above_zero(*duration, "a duration", ID)?),
            None => None,
        };
        let id = next_id(&assets);
        let mut asset = serde_json::Map::new();
        asset.insert("id".to_string(), json!(id));
        asset.insert("name".to_string(), json!(name));
        asset.insert("type".to_string(), json!(kind));
        asset.insert("media".to_string(), json!(token));
        if let Some(width) = width {
            asset.insert("width".to_string(), json!(width));
        }
        if let Some(height) = height {
            asset.insert("height".to_string(), json!(height));
        }
        if let Some(duration) = duration {
            asset.insert("duration".to_string(), json!(duration));
        }
        let asset = serde_json::Value::Object(asset);
        assets.push(asset.clone());
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        node.data["media"] = json!(assets.clone());
        Ok(Outcome::changed(format!("added the media asset {id} `{name}` to the project {project}"))
            .with_data(json!({ "project": project, "id": id, "asset": asset, "assets": assets })))
    }
}

/// **Remove** a media asset from a project's library, and the elements
/// that play it.
#[derive(Command)]
#[command(
    id = "art.media.remove",
    label = "Remove media",
    area = "art",
    layer = "art",
    icon = "minus",
    mutates,
    undoable
)]
pub struct RemoveMedia {
    /// The project.
    pub project: NodeRef,
    /// The asset, by its number in the library.
    pub asset: Number,
}

impl RemoveMedia {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        const ID: &str = "art.media.remove";
        let project = self.project.0;
        let node = project_node(session, project, ID)?;
        let asset = self.asset.0;
        if !asset.is_finite() || asset.fract() != 0.0 || asset < 0.0 {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("the asset number is a whole number, and this is {asset}"),
            });
        }
        let number = asset as u64;
        let mut assets = assets_of(node);
        let Some(index) =
            assets.iter().position(|entry| entry.get("id").and_then(|id| id.as_u64()) == Some(number))
        else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("the project has no media asset numbered {number}"),
            });
        };
        let removed = assets.remove(index);
        let token =
            removed.get("media").and_then(|media| media.as_str()).map(str::to_string).unwrap_or_default();
        // The elements that play this token are under the project, and
        // they go with the asset as they do upstream.
        let played: Vec<u64> = project_node(session, project, ID)?
            .descendants()
            .filter(|node| {
                node.kind.starts_with("art.element.")
                    && node.data.get("media").and_then(|media| media.as_str()) == Some(token.as_str())
            })
            .map(|node| node.id)
            .collect();
        let elements = played.len();
        for id in played {
            session.document_mut()?.remove_node(id);
        }
        let Some(node) = session.document_mut()?.node_mut(project) else {
            return Err(EngineError::Failed {
                id: ID.to_string(),
                message: format!("there is no project `{project}`"),
            });
        };
        node.data["media"] = json!(assets.clone());
        Ok(Outcome::changed(format!(
            "removed the media asset {number} from the project {project} with {elements} element(s)"
        ))
        .with_data(json!({ "project": project, "asset": number, "elements": elements, "assets": assets })))
    }
}
