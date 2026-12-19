//! The **setup** of the session and the **devices** it uses.
//!
//! The session's own setup — its name, the frame rate its timecode is
//! counted at, its bit depth, the output device it plays through and the
//! buffer size it asks of that device — is a fact of the **session**. It
//! belongs in the document, so that a file says how it was set up, and
//! the battery owns it.
//!
//! The devices a session uses are the facts the document already holds:
//! the output device the setup names, and the **instrument** each
//! instrument track carries. The battery has no audio device of its own
//! — there is no audio thread in v2 — so the list is the session's
//! devices and not a list of what is plugged into the machine.
//!
//! # What the port found
//!
//! - **The setup is in two places in the tree and one here.** The tree's
//!   `setup.session` sets the frame rate, the bit depth, the timecode
//!   start and the name, and `setup.hardware` and `setup.playback_engine`
//!   set the output device and the buffer size and answer with
//!   `applied: false`, because the headless tree never opens a device.
//!   Here there is no device to open at all, so the setup is the
//!   session's facts: the name, the frame rate, the bit depth and the
//!   device a later host would open, with the buffer size it would ask
//!   for.
//! - **The output device is a name and not an open device.** The tree's
//!   headless commands store the request and say they did not apply it.
//!   Here the device is the session's own fact, the same way the layout
//!   is: the command sets it and the session says what it is.
//! - **The buffer size is refused, not clamped.** The tree's
//!   `setup.hardware` takes a whole number from sixteen to eight thousand
//!   one hundred and ninety-two and refuses anything else; so does this,
//!   and a fraction is not a buffer size either.
//! - **The devices are the ones the document uses.** The tree's
//!   `setup.midi_studio` keeps a list of MIDI device names in the edit
//!   state; here the battery has no MIDI ports, and the devices the
//!   session uses are the output device the setup names and the
//!   instruments the tracks carry.
//!
//! # What it does not settle
//!
//! - **Nothing opens the device.** There is no audio thread and no
//!   hardware, so the setup is a fact the session holds and not a
//!   request the machine has carried out.
//! - **No MIDI studio and no I/O setup.** The tree's MIDI device list,
//!   buses and outputs are not part of this arc; the devices listed are
//!   the session's own.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::Value as Json;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Bool, Document, EngineError, Number, Outcome, Text};

use crate::{
    BIT_DEPTHS, FRAME_RATES, MAX_BUFFER_SIZE, MAX_NAME_CHARS, MIN_BUFFER_SIZE, SoundSession, TrackPayload,
    session_of, set_session,
};

/// The **devices** the session uses, as the document holds them: the
/// output device the setup names, when it names one, and the instrument
/// each instrument track carries, in track order.
fn devices_of(document: &Document, settings: &SoundSession) -> Vec<Json> {
    let mut devices = Vec::new();
    if let Some(name) = &settings.output_device {
        devices.push(json!({
            "kind": "output",
            "name": name,
            "buffer_size": settings.buffer_size,
        }));
    }
    for node in &document.nodes {
        if node.kind != "sound.track" {
            continue;
        }
        let Ok(payload) = TrackPayload::from_json(&node.data) else { continue };
        if let Some(instrument) = &payload.instrument {
            devices.push(json!({
                "kind": "instrument",
                "name": instrument,
                "track": node.id,
                "track_name": node.name,
            }));
        }
    }
    devices
}

commands! {
    /// **Set the setup** of the session: its name, its frame rate, its
    /// bit depth and its output device and buffer size.
    ///
    /// The frame rate is one of the fifteen rates of the tree, by label;
    /// the bit depth is `16`, `24` or `32f`; the buffer size is a whole
    /// number of samples from sixteen to eight thousand one hundred and
    /// ninety-two; the device is a name, and an empty name clears the
    /// device the session plays through. A rate, a depth or a buffer
    /// size the battery does not know is **refused** by name, a name
    /// that is empty is refused, and the session keeps what it had. The
    /// buffer size is cleared by `clear_buffer_size`, and setting and
    /// clearing it in the same call is refused.
    sound.setup.set {
        area: "sound",
        layer: "sound",
        icon: "sliders",
        mutates,
        undoable,
        menu: ("Setup", "Session"),
        params: {
            /// The session's name.
            name: Option<Text>,
            /// The frame rate the timecode is counted at: one of `23.976`,
            /// `24`, `25`, `29.97`, `29.97 Drop`, `30`, `47.952`, `48`,
            /// `50`, `59.94`, `59.94 Drop`, `60`, `100`, `119.88` or
            /// `120`.
            frame_rate: Option<Text>,
            /// The bit depth of the session: `16`, `24` or `32f`.
            bit_depth: Option<Text>,
            /// The output device the session plays through. An empty name
            /// clears the device the session names.
            device: Option<Text>,
            /// The buffer size the session asks of its output device, in
            /// samples: a whole number from sixteen to eight thousand one
            /// hundred and ninety-two.
            buffer_size: Option<Number>,
            /// Whether to clear the buffer size the session asks for.
            clear_buffer_size: Option<Bool>,
        },
        run: {
            let id = "sound.setup.set".to_string();
            let mut settings = session_of(session.document());
            let mut name: Option<String> = None;
            if let Some(given) = &self.name {
                let trimmed = given.0.trim().to_string();
                if trimmed.is_empty() {
                    return Err(EngineError::Failed {
                        id,
                        message: "a session needs a name".to_string(),
                    });
                }
                if trimmed.chars().count() > MAX_NAME_CHARS {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("a name is at most {MAX_NAME_CHARS} characters long"),
                    });
                }
                name = Some(trimmed);
            }
            if let Some(rate) = &self.frame_rate {
                let rate = rate.0.trim().to_string();
                if !FRAME_RATES.contains(&rate.as_str()) {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the frame rate `{rate}` is not one: the rates are {}",
                            FRAME_RATES.join(", ")
                        ),
                    });
                }
                settings.frame_rate = rate;
            }
            if let Some(depth) = &self.bit_depth {
                let depth = depth.0.trim().to_string();
                if !BIT_DEPTHS.contains(&depth.as_str()) {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the bit depth `{depth}` is not one: the depths are {}",
                            BIT_DEPTHS.join(", ")
                        ),
                    });
                }
                settings.bit_depth = depth;
            }
            if let Some(device) = &self.device {
                let device = device.0.trim().to_string();
                if device.chars().count() > MAX_NAME_CHARS {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("a device name is at most {MAX_NAME_CHARS} characters long"),
                    });
                }
                settings.output_device = if device.is_empty() { None } else { Some(device) };
            }
            let clear_buffer = self.clear_buffer_size.as_ref().is_some_and(|clear| clear.0);
            if clear_buffer && self.buffer_size.is_some() {
                return Err(EngineError::Failed {
                    id,
                    message: "the buffer size is set and cleared in the same call".to_string(),
                });
            }
            if clear_buffer {
                settings.buffer_size = None;
            }
            if let Some(size) = &self.buffer_size {
                let value = size.0;
                if !value.is_finite()
                    || value.fract() != 0.0
                    || value < MIN_BUFFER_SIZE as f64
                    || value > MAX_BUFFER_SIZE as f64
                {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "`buffer_size` must be a whole number from {MIN_BUFFER_SIZE} to \
                             {MAX_BUFFER_SIZE}"
                        ),
                    });
                }
                settings.buffer_size = Some(value as u64);
            }
            let document = session.document_mut()?;
            set_session(document, &settings);
            if let Some(name) = &name {
                document.name = name.clone();
            }
            let session_name = session.document().name.clone();
            Ok(Outcome::changed(format!(
                "the session `{session_name}` is set at {} frames a second, {}",
                settings.frame_rate, settings.bit_depth
            ))
            .with_data(json!({
                "name": session_name,
                "frame_rate": settings.frame_rate,
                "bit_depth": settings.bit_depth,
                "output_device": settings.output_device,
                "buffer_size": settings.buffer_size,
                "sample_rate": settings.sample_rate,
            })))

        }
    }

    /// **List** the devices the session uses, or read one device back by
    /// its name.
    ///
    /// Without a name the answer is every device the session uses — the
    /// output device the setup names, when it names one, and the
    /// instrument each instrument track carries — and with a name it is
    /// the devices that have that name. A name that is not a device the
    /// session uses is **refused**.
    sound.device.list {
        area: "sound",
        layer: "sound",
        icon: "list",
        menu: ("Setup", "Devices"),
        params: {
            /// The name of one device to read back.
            device: Option<Text>,
        },
        run: {
            let id = "sound.device.list".to_string();
            let settings = session_of(session.document());
            let devices = devices_of(session.document(), &settings);
            if let Some(device) = &self.device {
                let name = device.0.trim();
                if name.is_empty() {
                    return Err(EngineError::Failed {
                        id,
                        message: "a device needs a name".to_string(),
                    });
                }
                let found: Vec<Json> = devices
                    .into_iter()
                    .filter(|entry| entry.get("name").and_then(|value| value.as_str()) == Some(name))
                    .collect();
                if found.is_empty() {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no device `{name}`"),
                    });
                }
                return Ok(Outcome::new(format!("the device `{name}`"))
                    .with_data(json!({ "name": name, "count": found.len(), "devices": found })));
            }
            Ok(Outcome::new(format!("{} device(s)", devices.len())).with_data(
                json!({ "count": devices.len(), "devices": devices }),
            ))

        }
    }
}
