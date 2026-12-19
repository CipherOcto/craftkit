//! The **metering** of the session: the levels of the main mix and of a
//! track, read through a command.
//!
//! The meter is the display's: for every channel it says the **peak** —
//! the highest sample of the sound in that channel — and the **root mean
//! square**, both linear and in decibels. The levels are **derived**: the
//! mix is worked out from the document every time the meter is asked for,
//! so a meter reading and a render are the same sound.
//!
//! The main mix is the master — every track and every bus, after the
//! master faders and the metronome. A track's meter is the track's own
//! **strip**: the sound of its clips through its trim, its inserts, its
//! mute, its fader and its VCA master, before the route to a bus.
//!
//! # What the port found
//!
//! - **The tree has no meter command.** The tree's levels are read by its
//!   engine as the sound plays, and the meter is part of the window. In
//!   this kit every readable thing is a command, so the levels are read
//!   through `sound.meter.read`, and they are worked out from the
//!   document's mix: there is no running engine to read.
//! - **The loudness meter is the clip's; this is the display's.** The
//!   tree's loudness meter (BS.1770, the K-weighting, the gated blocks and
//!   the true peak) is `sound.clip.loudness.read`, which measures a clip.
//!   The tree's display also has a peak meter and an RMS meter, and this
//!   is those two, over the main mix or one track.
//! - **The peak is the sample peak.** The highest sample of the channel,
//!   and not the highest point between two samples: the true peak is the
//!   loudness meter's.
//! - **A track that is not in the mix reads silence.** An inactive track,
//!   a VCA master and a track that is not heard are still tracks, so the
//!   meter answers with the floor of the meter rather than refusing them;
//!   a track that is not there, and a node that is not a track, are
//!   refused by name.
//!
//! # What it does not settle
//!
//! - **Nothing moves over time.** The meter reads the whole sound at
//!   once: there is no block-by-block level, no peak hold and no decay,
//!   because there is no sound playing.
//! - **The loudness of the mix is not read.** The momentary, short-term
//!   and integrated loudnesses and the true peak are the clip's meter;
//!   the mix's levels are the peak and the root mean square.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Outcome};

use crate::{is_master, mix_of, session_of};

/// A level in **decibels**, with the floor the tree's meter has.
fn db_of(gain: f64) -> f64 {
    let floor = f64::from(craftkit_audio::MIN_DB);
    if !gain.is_finite() || gain <= 0.0 {
        return floor;
    }
    (20.0 * gain.log10()).max(floor)
}

/// The **levels** of one signal: for every channel its peak and its root
/// mean square, linear and in decibels. The signal is interleaved, a
/// frame of every channel at a time.
fn levels_of(signal: &[f32], channels: usize, frames: usize) -> Vec<Json> {
    let channels = channels.max(1);
    let mut levels = Vec::with_capacity(channels);
    for channel in 0..channels {
        let mut peak = 0.0_f64;
        let mut sum = 0.0_f64;
        for frame in 0..frames {
            let Some(sample) = signal.get(frame * channels + channel) else { continue };
            let value = f64::from(*sample);
            if !value.is_finite() {
                continue;
            }
            peak = peak.max(value.abs());
            sum += value * value;
        }
        let rms = if frames == 0 { 0.0 } else { (sum / frames as f64).sqrt() };
        levels.push(json!({
            "channel": channel,
            "peak": peak,
            "peak_db": db_of(peak),
            "rms": rms,
            "rms_db": db_of(rms),
        }));
    }
    levels
}

commands! {
    /// **Read the levels** of the session: the main mix, or one track.
    ///
    /// For every channel the answer is the **peak** — the highest sample
    /// of the channel — and the **root mean square**, both linear and in
    /// decibels, with the meter's floor at minus one hundred and
    /// forty-four decibels. Without a track the main mix is metered; with
    /// a track, the track's own strip — its clips through its trim, its
    /// inserts, its mute, its fader and its VCA master, before its route.
    /// A track that is not there, and a node that is not a track, are
    /// refused by name.
    sound.meter.read {
        area: "sound",
        layer: "sound",
        icon: "list",
        menu: ("View", "Meter"),
        params: {
            /// The track to meter. Without it, the main mix is metered.
            track: Option<NodeRef>,
        },
        run: {
            let id = "sound.meter.read".to_string();
            let document = session.document();
            let rate = session_of(document).sample_rate;
            let wanted = self.track.as_ref().map(|track| track.0);
            let mix = mix_of(document, &id, wanted)?;
            let channels = mix.channels.max(1) as usize;
            let frames = mix.frames;
            let (label, signal) = match wanted {
                None => ("the main mix".to_string(), mix.master.clone()),
                Some(track) => {
                    let Some(node) = document.node(track) else {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("there is no track `{track}`"),
                        });
                    };
                    if node.kind != "sound.track" {
                        return Err(EngineError::Failed {
                            id,
                            message: format!("the node `{track}` is a `{}` and not a track", node.kind),
                        });
                    }
                    if is_master(node) {
                        // A master track's fader is the fader of the
                        // whole mix, so its meter is the main mix.
                        ("the master mix".to_string(), mix.master.clone())
                    } else if let Some((_, signal)) = mix.tracks.iter().find(|(metered, _)| *metered == track) {
                        (format!("the track `{track}`"), signal.clone())
                    } else if let Some((_, captured)) = &mix.post_fader {
                        // A track that feeds a bus is not in the main
                        // mix's tracks: its own strip is the signal
                        // captured after its fader, the way the mix
                        // carries it.
                        (format!("the track `{track}`"), captured.clone())
                    } else {
                        // A track that carries no signal — an inactive
                        // track, a VCA master — reads silence at the
                        // meter's floor.
                        (format!("the track `{track}`"), vec![0.0_f32; frames * channels])
                    }
                }
            };
            let levels = levels_of(&signal, channels, frames);
            Ok(Outcome::new(format!("the levels of {label}")).with_data(json!({
                "track": wanted,
                "channels": channels,
                "frames": frames,
                "rate": rate,
                "levels": levels,
            })))

        }
    }
}
