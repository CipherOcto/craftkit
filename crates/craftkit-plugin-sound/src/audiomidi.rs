//! **Audio as MIDI**: reading the notes out of an audio clip.
//!
//! The tree's sound editor has a copy command that pitch-tracks the audio
//! of a range and puts the MIDI clip it hears on the clipboard, to be
//! pasted onto a MIDI track. Here the command writes the MIDI clip
//! straight onto the track it is given: the notes the reading gives are
//! the notes the session holds.
//!
//! # What the port found
//!
//! - **The audio is a clip, not a selection.** The tree's command reads
//!   the selected range of an audio track. A command here has no
//!   selection to read, so it reads the audio of the clip it is given,
//!   and the MIDI clip lands on the track the caller names — at the
//!   audio clip's own start unless the caller says where.
//! - **The notes are the kit's ticks.** The detector hears notes in
//!   seconds; the clip's notes are written in the kit's ticks, counted
//!   from the new clip's head, through the document's tempo map, as the
//!   tree counts them.
//! - **A clip that plays no sound is refused.** There is no audio to
//!   read in a clip with no source, and it is refused by name rather
//!   than made into an empty MIDI clip.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome};

use crate::midi::{CONTENT_MIDI, MidiPayload, NotePayload};
use crate::{ClipPayload, session_of, tempo_map};

commands! {
    /// **Read the audio of a clip as MIDI**.
    ///
    /// The sound of the audio clip is pitch-tracked, and the notes the
    /// reading gives become a MIDI clip on `track`, starting at `at`
    /// samples — the audio clip's own start without it. The new clip is
    /// as long as the audio clip it was read from.
    ///
    /// A clip that is not there, a node that is not a clip, a clip that
    /// plays no sound, a track that is not there, a node that is not a
    /// track and a place that is not on the timeline are all **refused**
    /// by name, and nothing is written before every check.
    sound.audio.to.midi {
        area: "sound",
        layer: "sound",
        icon: "music",
        mutates,
        undoable,
        menu: ("Edit", "Audio as MIDI"),
        params: {
            /// The audio clip whose sound is read.
            audio: NodeRef,
            /// The track the new MIDI clip goes on.
            track: NodeRef,
            /// Where the MIDI clip starts, in samples. The audio clip's
            /// own start without it.
            at: Option<Number>,
        },
        run: {
            let id = "sound.audio.to.midi".to_string();
            let audio_id = self.audio.0;
            let track_id = self.track.0;
            // The **sound** of the audio clip, and the rate it was
            // recorded at.
            let (channels, rate) = crate::planar_of(&id, session, audio_id)?;
            let node = session.document().node(audio_id).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{audio_id}`"),
            })?;
            let audio = ClipPayload::from_json(&node.data)
                .map_err(|error| EngineError::Failed { id: id.clone(), message: error })?;
            let track = session.document().node(track_id).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no track `{track_id}`"),
            })?;
            if track.kind != "sound.track" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{track_id}` is a `{}` and not a track", track.kind),
                });
            }
            let at = match self.at {
                Some(at) => crate::samples(at.0, "where the MIDI clip starts")?,
                None => audio.start,
            };
            if at < 0 {
                return Err(EngineError::Failed {
                    id,
                    message: "the MIDI clip does not start before the beginning of the timeline".to_string(),
                });
            }
            // The sound in **one channel**, the way the tree mixes it
            // before it listens to it.
            let mono: Vec<f32> = if channels.is_empty() {
                Vec::new()
            } else {
                let count = channels.iter().map(Vec::len).min().unwrap_or(0);
                let mut out: Vec<f32> = Vec::with_capacity(count);
                for frame in 0..count {
                    let mut sum = 0.0f32;
                    for lane in &channels {
                        sum += lane.get(frame).copied().unwrap_or(0.0);
                    }
                    out.push(sum / channels.len() as f32);
                }
                out
            };
            let found = craftkit_audio::audio_to_notes(&mono, rate as f32);
            let settings = session_of(session.document());
            let sample_rate = settings.sample_rate;
            let map = tempo_map(session.document());
            let base = map.samples_to_ticks(at, sample_rate);
            let source_rate = f64::from(rate.max(1));
            let mut notes: Vec<NotePayload> = Vec::with_capacity(found.items.len());
            for detected in &found.items {
                // The detector's place is in the source's frames: the
                // place on the timeline is the same moment at the
                // session's rate.
                let from = (detected.start as f64 * f64::from(sample_rate) / source_rate).round() as i64;
                let to = (detected.end as f64 * f64::from(sample_rate) / source_rate).round() as i64;
                let first = map.samples_to_ticks(at.saturating_add(from), sample_rate).saturating_sub(base);
                let last = map.samples_to_ticks(at.saturating_add(to), sample_rate).saturating_sub(base);
                notes.push(NotePayload {
                    pitch: detected.pitch,
                    velocity: detected.velocity,
                    channel: 0,
                    start: first.max(0),
                    length: (last - first).max(1),
                });
            }
            let mut midi = MidiPayload { notes, ctrls: Vec::new() };
            midi.sort();
            let count = midi.notes.len();
            let length = audio.length.max(1);
            let playlist = crate::playlist_of(session, track_id, None).map_err(|error| {
                EngineError::Failed { id: id.clone(), message: format!("{error}") }
            })?;
            let mut clip = ClipPayload::new();
            clip.start = at;
            clip.length = length;
            clip.content = Some(CONTENT_MIDI.to_string());
            clip.midi = Some(midi);
            let clip_id = session.document_mut()?.add_node_with_under(
                Some(playlist),
                "Audio as MIDI".to_string(),
                "sound.clip",
                None,
                clip.to_json(),
            );
            Ok(Outcome::changed(format!("read {count} note(s) out of the clip `{audio_id}`"))
                .with_data(json!({
                    "clip": clip_id,
                    "notes": count,
                    "start": at,
                    "length": length,
                })))

        }
    }
}
