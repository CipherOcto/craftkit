//! The **time of a layer**, put to work: a **stretch**, a **reversal**
//! and a **freeze**.
//!
//! A layer's own time — its in point and its out point — is the time
//! the layer holds. What is done to that time is a **remap**: the layer
//! may run **faster**, it may run **backwards**, or it may **hold** one
//! frame and stand still.
//!
//! # The rules
//!
//! - The operations need the layer's **own** points: a layer that has
//!   none is refused, because a layer with no time of its own has
//!   nothing to remap.
//! - A **stretch** is a factor: two is twice as fast, a half is half as
//!   speed. A factor of **zero or less** is refused, and so is one
//!   above the tree's own bound.
//! - A **reversal** is a switch: it may be put on and taken off.
//! - A **freeze** holds one **frame** of the layer's own time, and
//!   naming no frame takes the freeze away.
//! - The **shown length** of a layer is its own length divided by its
//!   stretch, and it is **derived**: it is worked out every time it is
//!   asked for, and it is never stored.
//!
//! The tree **draws nothing** and **lays nothing out**: these are facts
//! about a layer's time, and a front end that draws a composition is
//! the one that obeys them.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Bool, EngineError, NodeRef, Number, Outcome, Session};

/// The **most** a stretch may be, as a factor.
pub const MAX_TIME_STRETCH: f64 = 1000.0;

/// The **composition** a node is, if it is one.
fn the_comp<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no composition `{node}`"),
        });
    };
    if found.kind != "fx.comp" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a composition", found.kind),
        });
    }
    Ok(found)
}

/// The **layer** of a composition, if it is one.
fn the_layer(session: &Session, command: &str, comp: u64, layer: u64) -> Result<(), EngineError> {
    let node = the_comp(session, command, comp)?;
    if !node.children.iter().any(|child| child.id == layer && child.kind == "fx.layer") {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no layer `{layer}` in the composition `{comp}`"),
        });
    }
    Ok(())
}

/// The **points** of a layer, and the fact that it has its own.
///
/// The operations that need the layer's time are refused when the layer
/// has none: a layer with no time of its own has nothing to remap.
fn own_points(layer: &craftkit_sdk::Node, id: &str) -> Result<(u64, u64), EngineError> {
    let in_point = layer.data.get("in_point").and_then(|frame| frame.as_u64());
    let out_point = layer.data.get("out_point").and_then(|frame| frame.as_u64());
    match (in_point, out_point) {
        (Some(in_point), Some(out_point)) => Ok((in_point, out_point)),
        _ => Err(EngineError::Failed {
            id: id.to_string(),
            message: "the layer has no in point and no out point of its own".to_string(),
        }),
    }
}

/// The **stretch** of a layer: the factor its time runs at.
fn stretch_of(layer: &craftkit_sdk::Node) -> f64 {
    layer.data.get("time_stretch").and_then(|factor| factor.as_f64()).unwrap_or(1.0)
}

/// Whether a layer's time runs **backwards**.
fn reversed_of(layer: &craftkit_sdk::Node) -> bool {
    layer.data.get("time_reversed").and_then(|reversed| reversed.as_bool()).unwrap_or(false)
}

/// The **frame** a layer holds, if it holds one.
fn frozen_of(layer: &craftkit_sdk::Node) -> Option<u64> {
    layer.data.get("time_frozen").and_then(|frame| frame.as_u64())
}

/// The **shown length** of a layer: its own length, at its own speed.
///
/// It is derived: it is worked out every time it is asked for.
fn shown_length(in_point: u64, out_point: u64, stretch: f64) -> f64 {
    let length = out_point.saturating_sub(in_point) as f64;
    if stretch <= 0.0 {
        return length;
    }
    length / stretch
}

commands! {
    /// **Stretch** the time of a layer.
    ///
    /// The stretch is a **factor**: two is twice as fast, and a half is
    /// half as fast. A factor of zero or less is refused, and so is one
    /// above the tree's own bound.
    ///
    /// The layer's own points are needed: a layer with no time of its
    /// own is refused.
    fx.layer.time.stretch {
        area: "fx",
        layer: "fx",
        icon: "clock",
        mutates,
        undoable,
        params: {
            /// The composition.
            comp: NodeRef,
            /// The layer.
            layer: NodeRef,
            /// The factor the layer's time runs at.
            stretch: Number,
        },
        run: {
            let id = "fx.layer.time.stretch".to_string();
            let comp = self.comp.0;
            let layer = self.layer.0;
            the_layer(session, &id, comp, layer)?;
            let Some(found) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            own_points(found, &id)?;
            let stretch = self.stretch.0;
            if !stretch.is_finite() || stretch <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a stretch is a factor above zero, and {stretch} is not one"),
                });
            }
            if stretch > MAX_TIME_STRETCH {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a stretch is at most {MAX_TIME_STRETCH}, and {stretch} is not"),
                });
            }
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["time_stretch"] = json!(stretch);
            Ok(Outcome::changed(format!("the time of the layer `{layer}` is stretched {stretch} times"))
                .with_data(json!({ "comp": comp, "layer": layer, "stretch": stretch })))

        }
    }

    /// **Reverse** the time of a layer, or put it back.
    ///
    /// The layer's own points are needed: a layer with no time of its
    /// own is refused.
    fx.layer.time.reverse {
        area: "fx",
        layer: "fx",
        icon: "clock",
        mutates,
        undoable,
        params: {
            /// The composition.
            comp: NodeRef,
            /// The layer.
            layer: NodeRef,
            /// Whether the layer's time runs backwards.
            reversed: Bool,
        },
        run: {
            let id = "fx.layer.time.reverse".to_string();
            let comp = self.comp.0;
            let layer = self.layer.0;
            the_layer(session, &id, comp, layer)?;
            let Some(found) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            own_points(found, &id)?;
            let reversed = self.reversed.0;
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["time_reversed"] = json!(reversed);
            Ok(Outcome::changed(format!(
                "the time of the layer `{layer}` runs {}",
                if reversed { "backwards" } else { "forwards" }
            ))
            .with_data(json!({ "comp": comp, "layer": layer, "reversed": reversed })))

        }
    }

    /// **Freeze** the time of a layer on one frame.
    ///
    /// The frame is one of the layer's own: the layer holds it and
    /// stands still. Naming **no frame** takes the freeze away.
    ///
    /// The layer's own points are needed: a layer with no time of its
    /// own is refused.
    fx.layer.time.freeze {
        area: "fx",
        layer: "fx",
        icon: "clock",
        mutates,
        undoable,
        params: {
            /// The composition.
            comp: NodeRef,
            /// The layer.
            layer: NodeRef,
            /// The frame the layer holds.
            ///
            /// Without it the freeze is taken away.
            frame: Option<Number>,
        },
        run: {
            let id = "fx.layer.time.freeze".to_string();
            let comp = self.comp.0;
            let layer = self.layer.0;
            the_layer(session, &id, comp, layer)?;
            let Some(found) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            let (in_point, out_point) = own_points(found, &id)?;
            // The **frame** the layer holds: one of the layer's own.
            let frame = match &self.frame {
                Some(frame) => {
                    let frame = frame.0;
                    if !frame.is_finite() || frame.fract() != 0.0 || frame < 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "the frame a layer holds is a whole number of frames".to_string(),
                        });
                    }
                    let frame = frame as u64;
                    if frame < in_point || frame > out_point {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the frame a layer holds is one of its own, and it runs from {in_point} to {out_point}"
                            ),
                        });
                    }
                    Some(frame)
                }
                None => None,
            };
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            match frame {
                Some(frame) => node.data["time_frozen"] = json!(frame),
                None => {
                    node.data.as_object_mut().map(|map| map.remove("time_frozen"));
                }
            }
            Ok(Outcome::changed(match frame {
                Some(frame) => format!("the layer `{layer}` holds the frame {frame}"),
                None => format!("the layer `{layer}` holds no frame"),
            })
            .with_data(json!({ "comp": comp, "layer": layer, "frozen": frame })))

        }
    }

    /// **Read** the **time** of a layer: its points, and what is done
    /// to them.
    ///
    /// The **shown length** is worked out from the points and the
    /// stretch, and it is derived: it is never stored.
    fx.layer.time.get {
        area: "fx",
        layer: "fx",
        icon: "clock",
        params: {
            /// The composition.
            comp: NodeRef,
            /// The layer.
            layer: NodeRef,
        },
        run: {
            let id = "fx.layer.time.get".to_string();
            let comp = self.comp.0;
            let layer = self.layer.0;
            the_layer(session, &id, comp, layer)?;
            let node = the_comp(session, &id, comp)?;
            let length = node.data.get("duration").and_then(|frames| frames.as_u64()).unwrap_or(0);
            let Some(found) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            let in_point = found.data.get("in_point").and_then(|frame| frame.as_u64()).unwrap_or(0);
            let out_point = found.data.get("out_point").and_then(|frame| frame.as_u64()).unwrap_or(length);
            let stretch = stretch_of(found);
            let reversed = reversed_of(found);
            let frozen = frozen_of(found);
            let shown = shown_length(in_point, out_point, stretch);
            Ok(Outcome::new(format!("the layer `{layer}` runs from {in_point} to {out_point}"))
                .with_data(json!({
                    "comp": comp,
                    "layer": layer,
                    "in_point": in_point,
                    "out_point": out_point,
                    "stretch": stretch,
                    "reversed": reversed,
                    "frozen": frozen,
                    "shown_length": shown,
                })))

        }
    }
}
