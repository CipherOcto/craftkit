//! The **instrument** an instrument track carries: the name of the device
//! that turns the track's notes into sound.
//!
//! A track's instrument is a fact of the track, and the track says which
//! instrument it carries. The tree's instrument is a plug-in — built in or
//! hosted — and its catalogue is closed: an instrument the tree does not
//! have is **refused** by name. Only an instrument track has an instrument;
//! an audio, auxiliary or master track carries none.
//!
//! # What the port found
//!
//! - **The tree builds an instrument from a catalogue; here the catalogue is
//!   the tree's instruments.** The tree's `mix.instrument` looks the name up
//!   in the built-in catalogue and in the hosted plugin list, and fills in
//!   every parameter at its default. Here there is no audio engine yet, so
//!   the catalogue is the tree's built-in instrument names — `drum_synth`,
//!   `sampler` and `subtractive_synth` — and the track carries the name of
//!   the one it has.
//! - **The tree fills in the parameters; here the instrument is the fact.**
//!   The tree's `mix.instrument` also sets the instrument's parameters; here
//!   the instrument is kept as the track's own fact and the parameters are
//!   the insert's, set by the insert commands.
//! - **Only an instrument track has an instrument.** The tree refuses
//!   `mix.instrument` on a track that is not an instrument track, and so
//!   does this.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

use crate::TrackPayload;

/// The **instruments** the tree has.
///
/// The tree's built-in instrument catalogue: the drum synth, the sampler
/// and the subtractive synth. An instrument that is not one of these is
/// **refused** by name.
pub(crate) const INSTRUMENTS: [&str; 3] = ["drum_synth", "sampler", "subtractive_synth"];

commands! {
    /// Set the **instrument** an instrument track carries.
    ///
    /// The instrument is the name of the device that turns the track's
    /// notes into sound. A name that is not one of the tree's instruments
    /// — `drum_synth`, `sampler` or `subtractive_synth` — is **refused** by
    /// name, and so is a track that is not there, a node that is not a
    /// track and a track that is not an instrument track. A refused
    /// command leaves the track as it was.
    sound.track.instrument.set {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Track", "Instrument"),
        params: {
            /// The instrument track to set.
            track: NodeRef,
            /// The instrument: `drum_synth`, `sampler` or `subtractive_synth`.
            instrument: Text,
        },
        run: {
            let id = "sound.track.instrument.set".to_string();
            let track = self.track.0;
            let Some(node) = session.document().node(track) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no track `{track}`"),
                });
            };
            if node.kind != "sound.track" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{track}` is a `{}` and not a track", node.kind),
                });
            }
            let mut payload = TrackPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            if payload.track_kind != "instrument" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the track `{track}` is a `{}` track: only an instrument track has an instrument",
                        payload.track_kind
                    ),
                });
            }
            let instrument = self.instrument.0.trim().to_string();
            if !INSTRUMENTS.contains(&instrument.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the instrument `{instrument}` is not one the tree has: the instruments are {}",
                        INSTRUMENTS.join(", ")
                    ),
                });
            }
            payload.instrument = Some(instrument.clone());
            let data = payload.to_json();
            let Some(node) = session.document_mut()?.node_mut(track) else {
                return Err(EngineError::Failed {
                    id: "sound.track.instrument.set".to_string(),
                    message: format!("there is no track `{track}`"),
                });
            };
            node.data = data;
            Ok(Outcome::changed(format!("the track `{track}` carries the instrument `{instrument}`"))
                .with_data(json!({ "track": track, "instrument": instrument })))

        }
    }
}
