//! The **split** of an element at a point in time.
//!
//! A split divides one element into two that meet at the split point: the
//! left half keeps the id of the original, the right half is a new element
//! of its own, and neither half plays more media than the original did.
//!
//! # What the port found
//!
//! - **A split is about the media as well as the timeline.** The element
//!   plays a **range** of its media — from `trim_start` to `trim_end` —
//!   and the two halves play the two halves of that range. The left half
//!   ends where the split falls in the media, and the right half begins
//!   there.
//! - **The rate scales the split.** A half of the timeline is the span of
//!   media divided by the rate, so the span of media of a cut is the
//!   timeline cut times the rate.
//! - **A split outside the element is refused.** There is no left half of
//!   nothing and no right half of nothing, and a point before the start
//!   or after the end is not a place where the element can be cut.
//! - **The half that was kept says which half it is.** The two are named
//!   after the original and say which side they are, because two elements
//!   with the same name are two things a reader cannot tell apart.
//!
//! # What it does not do
//!
//! - **There is no retain-side choice.** The upstream can keep only the
//!   left half or only the right half; here a split is two halves, and
//!   taking one away is `art.element.remove`.
//! - **The animations of an element are split with its payload**, and the
//!   keyframes that will live in it are a later arc of this plan.

use craftkit_derive::Command;

use craftkit_sdk::serde_json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

/// **Split** an element at a point in time.
#[derive(Command)]
#[command(id = "art.element.split", area = "art", layer = "art", icon = "cut", mutates, undoable)]
pub struct SplitElement {
    /// The element to split.
    pub element: NodeRef,
    /// Where to cut, in ticks on the timeline.
    pub at: Number,
}

impl SplitElement {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.element.0;
        let at = crate::whole(self.at, "art.element.split", "a split point")?;
        let original = session.document().node(id).cloned();
        let Some(original) = original else {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: format!("there is no element `{id}`"),
            });
        };
        if !original.kind.starts_with("art.element.") {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: format!("`{id}` is not an element"),
            });
        }
        let start = original.data.get("start").and_then(|start| start.as_u64()).unwrap_or(0);
        let duration = crate::timeline_duration(&original);
        let end = start.saturating_add(duration);
        if at <= start || at >= end {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: format!(
                    "the element is from {start} to {end} and a split point is inside it, not {at}"
                ),
            });
        }
        let Some(track) = session.document().parent_of(id).flatten() else {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: format!("the element `{id}` is not on a track"),
            });
        };
        let is_track = session.document().node(track).is_some_and(|node| node.kind.starts_with("art.track."));
        if !is_track {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: format!("the element `{id}` is not on a track"),
            });
        }

        // The **span of media** of the two halves, split once and derived
        // twice: the left half gets what the cut passes, the right half
        // gets what is left. Rounding both would let the halves disagree.
        let trim_start = original.data.get("trim_start").and_then(|trim| trim.as_u64()).unwrap_or(0);
        let source = original.data.get("source_duration").and_then(|source| source.as_u64()).unwrap_or(0);
        let trim_end = original.data.get("trim_end").and_then(|trim| trim.as_u64()).unwrap_or(source);
        let rate = original.data.get("rate").and_then(|rate| rate.as_f64()).unwrap_or(1.0);
        if !rate.is_finite() || rate <= 0.0 {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: "the element has no rate to split by".to_string(),
            });
        }
        let left_ticks = at - start;
        let left_span = ((left_ticks as f64) * rate).round() as u64;
        let total_span = trim_end.saturating_sub(trim_start).min(source);
        let left_span = left_span.clamp(1, total_span.saturating_sub(1));
        let right_span = total_span.saturating_sub(left_span);
        if right_span == 0 {
            return Err(EngineError::Failed {
                id: "art.element.split".to_string(),
                message: format!("the element has no media after {at} to split into"),
            });
        }
        let left_trim_end = trim_start.saturating_add(left_span).min(trim_end);
        let right_trim_start = trim_start.saturating_add(left_span).min(trim_end);

        // The **left half**: the original, with its span cut where the
        // split falls.
        let left = {
            let Some(node) = session.document_mut()?.node_mut(id) else {
                return Err(EngineError::Failed {
                    id: "art.element.split".to_string(),
                    message: format!("there is no element `{id}`"),
                });
            };
            node.data["trim_end"] = serde_json::json!(left_trim_end);
            node.name = format!("{} (left)", original.name);
            node.clone()
        };
        let left_duration = crate::timeline_duration(&left);

        // The **right half**: the original's payload, beginning where the
        // left half ends and at the split point on the timeline.
        let mut right_data = original.data.clone();
        right_data["start"] = serde_json::json!(at);
        right_data["trim_start"] = serde_json::json!(right_trim_start);
        right_data["trim_end"] = serde_json::json!(left_trim_end.saturating_add(right_span));
        let right_name = format!("{} (right)", original.name);
        let right = session.document_mut()?.add_node_with_under(
            Some(track),
            right_name.clone(),
            original.kind.clone(),
            original.rect,
            right_data,
        );
        if let Some(node) = session.document_mut()?.node_mut(right) {
            node.muted = original.muted;
            node.hidden = original.hidden;
            node.locked = original.locked;
            node.appearance = original.appearance.clone();
            node.stream = original.stream.clone();
        }
        let right_duration = session.document().node(right).map(crate::timeline_duration).unwrap_or(0);

        Ok(Outcome::changed(format!("split the element {id} at {at} into {id} and {right}")).with_data(
            serde_json::json!({
                "element": id,
                "right": right,
                "at": at,
                "left_duration": left_duration,
                "right_duration": right_duration,
                "track": track,
            }),
        ))
    }
}
