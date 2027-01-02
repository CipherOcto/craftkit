//! **Moving** a route and a send: routing a track's output into another
//! track, and moving or copying a send to another track with its lanes.
//!
//! # What a route is here
//!
//! A track's output is a **route** relation: the track feeds a bus. A track
//! hears a bus through an **input** relation, and a bus is silent on its own.
//! To route a track's output into another track, the destination must read a
//! bus: an existing input bus is used, and a destination that reads no bus
//! gets one named after it, in its own width, and starts reading it. The
//! source's existing output route is moved onto that bus.
//!
//! # What a send is here
//!
//! A **send** is a node under its track, with a `send` relation to the bus it
//! feeds, and its automation lanes are nodes under the send. There are no
//! numbered send slots: moving a send means moving the node to another track,
//! or pointing it at another bus, and its lanes go with it; `copy` makes a
//! second send with the same settings and the same lanes.
//!
//! # What the port found
//!
//! - **A destination with no input gets a bus of its own.** As upstream: the
//!   bus takes its name from the track, numbered when that name is taken, and
//!   its width is the track's width.
//! - **A loop is refused.** A bus that reaches the source track through the
//!   readers, routes and sends that follow it would make the mix loop, and the
//!   move is refused by name before anything changes.
//! - **A track has one output here.** A track that already feeds more than one
//!   bus is refused by name rather than losing the extra routes silently.
//! - **No numeric send slots.** A send moves to another track or another bus;
//!   lanes under the send travel with it, and a copy gets lanes of its own.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Bool, Document, EngineError, NodeRef, Outcome};

use crate::mixer::{BusPayload, readers_of};
use crate::timeline::parent_of;
use crate::{TrackPayload, is_inactive, is_master};

/// A node, as a track, or a refusal by name.
fn a_track(document: &Document, id: &str, node: u64) -> Result<(), EngineError> {
    match document.node(node) {
        Some(what) if what.kind == "sound.track" => Ok(()),
        Some(what) => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{node}` is a `{}` and not a track", what.kind),
        }),
        None => {
            Err(EngineError::Failed { id: id.to_string(), message: format!("there is no track `{node}`") })
        }
    }
}

/// A node, as a bus, or a refusal by name.
fn a_bus(document: &Document, id: &str, node: u64) -> Result<(), EngineError> {
    match document.node(node) {
        Some(what) if what.kind == "sound.bus" => Ok(()),
        Some(what) => Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{node}` is a `{}` and not a bus", what.kind),
        }),
        None => Err(EngineError::Failed { id: id.to_string(), message: format!("there is no bus `{node}`") }),
    }
}

/// The bus a track reads, if it reads one.
fn input_bus(document: &Document, track: u64) -> Option<u64> {
    document.relations_from(track, Some("input")).into_iter().map(|relation| relation.to).next()
}

/// A name no node in the document uses: `base`, then `base 2`, …, where the
/// destination track's own name does not count as taken; a `base` that is
/// empty becomes `Bus`.
fn free_bus_name(document: &Document, base: &str, destination: u64) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "Bus" } else { base };
    let taken = |name: &str| {
        document.walk().any(|node| node.id != destination && node.name.eq_ignore_ascii_case(name))
    };
    if !taken(base) {
        return base.to_string();
    }
    for number in 2..10_000_u32 {
        let name = format!("{base} {number}");
        if !taken(&name) {
            return name;
        }
    }
    format!("{base} Bus")
}

/// The buses a track feeds: its routes, and the buses of the sends under it.
fn buses_of_track(document: &Document, track: u64, leaving_send: Option<u64>) -> Vec<u64> {
    let mut buses: Vec<u64> =
        document.relations_from(track, Some("route")).into_iter().map(|relation| relation.to).collect();
    for node in document.walk().filter(|node| node.kind == "sound.send") {
        if leaving_send == Some(node.id) {
            continue;
        }
        if parent_of(document, node.id).map(|parent| parent.id) != Some(track) {
            continue;
        }
        if let Some(relation) = document.relations_from(node.id, Some("send")).into_iter().next() {
            buses.push(relation.to);
        }
    }
    buses
}

/// Whether sound arriving at `start` reaches `target`: through the tracks that
/// read a bus and what those tracks feed, and through the buses one bus feeds.
///
/// `extra_readers` are readers of `start` that are not in the document yet —
/// the destination a new bus would be given to. `leaving_send` is a send being
/// moved, which is not counted where it is now.
fn bus_reaches(
    document: &Document,
    start: u64,
    extra_readers: &[u64],
    target: u64,
    leaving_send: Option<u64>,
) -> bool {
    let mut buses = vec![start];
    let mut seen_buses: Vec<u64> = Vec::new();
    let mut seen_readers: Vec<u64> = Vec::new();
    while let Some(bus) = buses.pop() {
        if seen_buses.contains(&bus) {
            continue;
        }
        seen_buses.push(bus);
        let mut readers: Vec<u64> = Vec::new();
        if bus == start {
            readers.extend_from_slice(extra_readers);
        }
        for (reader, reads) in readers_of(document) {
            if reads == bus && !readers.contains(&reader) {
                readers.push(reader);
            }
        }
        for reader in readers {
            if reader == target {
                return true;
            }
            if seen_readers.contains(&reader) {
                continue;
            }
            seen_readers.push(reader);
            for feeder in buses_of_track(document, reader, leaving_send) {
                if !seen_buses.contains(&feeder) {
                    buses.push(feeder);
                }
            }
        }
        for relation in document.relations_from(bus, Some("route")) {
            if !seen_buses.contains(&relation.to) {
                buses.push(relation.to);
            }
        }
    }
    false
}

commands! {
    /// **Route a track's output into another track**.
    ///
    /// The destination track reads a bus: its input bus when it reads one, and
    /// a new bus named after it — numbered when that name is taken, as wide as
    /// the track — when it reads none. The source's output is moved onto that
    /// bus. A source that is a master or a VCA track has no output, a track
    /// that feeds more than one bus is refused rather than losing the others,
    /// an inactive destination is refused, and a routing that would make a
    /// loop is refused by name before anything changes. Routing where it
    /// already goes changes nothing and keeps the redo history.
    sound.route.move {
        area: "sound",
        layer: "sound",
        icon: "link",
        mutates,
        undoable,
        menu: ("Track", "Route"),
        params: {
            /// The track whose output is routed.
            track: NodeRef,
            /// The track that will hear it.
            destination: NodeRef,
        },
        run: {
            let id = "sound.route.move".to_string();
            let track = self.track.0;
            let destination = self.destination.0;
            a_track(session.document(), &id, track)?;
            a_track(session.document(), &id, destination)?;
            if destination == track {
                return Err(EngineError::Failed {
                    id,
                    message: "a track cannot feed its own input".to_string(),
                });
            }
            if let Some(node) = session.document().node(track)
                && (is_master(node) || crate::vca::is_vca(node))
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the track `{track}` has no output to route"),
                });
            }
            if let Some(node) = session.document().node(destination)
                && is_inactive(node)
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the destination `{destination}` is inactive"),
                });
            }
            let routes: Vec<u64> = session
                .document()
                .relations_from(track, Some("route"))
                .into_iter()
                .map(|relation| relation.to)
                .collect();
            if routes.len() > 1 {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the track `{track}` feeds more than one bus; take the other routes away first"
                    ),
                });
            }
            let existing = input_bus(session.document(), destination);
            let (bus, bus_name, created) = match existing {
                Some(bus) => {
                    let name = session
                        .document()
                        .node(bus)
                        .map(|node| node.name.clone())
                        .unwrap_or_else(|| format!("bus {bus}"));
                    (bus, name, false)
                }
                None => {
                    let base = session
                        .document()
                        .node(destination)
                        .map(|node| node.name.clone())
                        .unwrap_or_default();
                    let name = free_bus_name(session.document(), &base, destination);
                    (0_u64, name, true)
                }
            };
            let extra: Vec<u64> = if created { vec![destination] } else { Vec::new() };
            if bus_reaches(session.document(), bus, &extra, track, None) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "routing the track `{track}` into the track `{destination}` would make a loop"
                    ),
                });
            }
            if !created && routes.len() == 1 && routes[0] == bus {
                return Ok(Outcome::new(format!(
                    "the track `{track}` already feeds the bus `{bus}`"
                ))
                .with_data(json!({
                    "track": track,
                    "destination": destination,
                    "bus": bus,
                    "bus_name": bus_name,
                    "created": false,
                    "changed": false,
                }))
                .changed_if(false));
            }
            let channels = session
                .document()
                .node(destination)
                .and_then(|node| TrackPayload::from_json(&node.data).ok())
                .map(|payload| payload.channels)
                .unwrap_or(2);
            let bus = if created {
                let payload = BusPayload { name: bus_name.clone(), channels };
                let bus = session.document_mut()?.add_node_with(
                    bus_name.clone(),
                    "sound.bus",
                    None,
                    payload.to_json(),
                );
                let input = craftkit_sdk::Relation::new(destination, bus, "input");
                session.document_mut()?.add_relation(input);
                bus
            } else {
                bus
            };
            session.document_mut()?.remove_relations(|relation| {
                relation.from == track && relation.kind == "route"
            });
            let route = craftkit_sdk::Relation::new(track, bus, "route");
            session.document_mut()?.add_relation(route);
            Ok(Outcome::changed(format!(
                "routed the track `{track}` into `{bus_name}`"
            ))
            .with_data(json!({
                "track": track,
                "destination": destination,
                "bus": bus,
                "bus_name": bus_name,
                "created": created,
                "changed": true,
            })))
        }
    }

    /// **Move or copy a send** to another track, or point it at another bus,
    /// with its automation lanes.
    ///
    /// The send keeps its level, pan, mute, pre-fader setting and surround
    /// pan, and the lanes under it go with it; with `copy` a second send is
    /// made with the same settings and lanes of its own. The destination track
    /// must not read a bus — a reader has no sends — and a move or copy whose
    /// bus would feed the destination track back into itself is refused by
    /// name. A send already on that track and bus, and a send that points at
    /// no bus, are refused.
    sound.send.move {
        area: "sound",
        layer: "sound",
        icon: "link",
        mutates,
        undoable,
        menu: ("Track", "Send"),
        params: {
            /// The send to move.
            send: NodeRef,
            /// The track it goes to.
            to_track: NodeRef,
            /// The bus it goes to. The bus it already feeds without it.
            to_bus: Option<NodeRef>,
            /// Whether to copy the send rather than move it.
            copy: Option<Bool>,
        },
        run: {
            let id = "sound.send.move".to_string();
            let send = self.send.0;
            let to_track = self.to_track.0;
            let Some(node) = session.document().node(send) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no send `{send}`"),
                });
            };
            if node.kind != "sound.send" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{send}` is a `{}` and not a send", node.kind),
                });
            }
            a_track(session.document(), &id, to_track)?;
            let Some(parent) = parent_of(session.document(), send).map(|parent| parent.id) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the send `{send}` is not on a track"),
                });
            };
            let current_bus = session
                .document()
                .relations_from(send, Some("send"))
                .into_iter()
                .map(|relation| relation.to)
                .next()
                .ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the send `{send}` sends to no bus"),
                })?;
            let target_bus = match self.to_bus {
                Some(bus) => {
                    a_bus(session.document(), &id, bus.0)?;
                    bus.0
                }
                None => current_bus,
            };
            let copy = self.copy.map(|copy| copy.0).unwrap_or(false);
            if crate::mixer::reads_bus(session.document(), to_track) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the track `{to_track}` reads a bus, and it has no sends"),
                });
            }
            if to_track == parent && target_bus == current_bus {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the send `{send}` is already on the track `{to_track}` and the bus `{target_bus}`"
                    ),
                });
            }
            let reroutes = copy || to_track != parent || target_bus != current_bus;
            if reroutes
                && bus_reaches(
                    session.document(),
                    target_bus,
                    &[],
                    to_track,
                    if copy { None } else { Some(send) },
                )
            {
                let name = session
                    .document()
                    .node(target_bus)
                    .map(|node| node.name.clone())
                    .unwrap_or_else(|| format!("bus {target_bus}"));
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "a send to the `{name}` bus would feed the track `{to_track}` back into itself"
                    ),
                });
            }
            let data = session
                .document()
                .node(send)
                .map(|node| node.data.clone())
                .unwrap_or(craftkit_sdk::serde_json::Value::Null);
            let lanes: Vec<(String, craftkit_sdk::serde_json::Value)> = session
                .document()
                .node(send)
                .map(|node| {
                    node.children
                        .iter()
                        .filter(|child| child.kind == "sound.lane")
                        .map(|child| (child.name.clone(), child.data.clone()))
                        .collect()
                })
                .unwrap_or_default();
            if copy {
                let new_send = session.document_mut()?.add_node_with_under(
                    Some(to_track),
                    format!("send to {target_bus}"),
                    "sound.send",
                    None,
                    data,
                );
                let relation = craftkit_sdk::Relation::new(new_send, target_bus, "send");
                session.document_mut()?.add_relation(relation);
                for (name, lane_data) in &lanes {
                    session.document_mut()?.add_node_with_under(
                        Some(new_send),
                        name.clone(),
                        "sound.lane",
                        None,
                        lane_data.clone(),
                    );
                }
                return Ok(Outcome::changed(format!(
                    "copied the send `{send}` to the track `{to_track}`"
                ))
                .with_data(json!({
                    "send": new_send,
                    "track": to_track,
                    "bus": target_bus,
                    "copy": true,
                    "lanes": lanes.len(),
                })));
            }
            if to_track != parent
                && !session.document_mut()?.move_node_under(send, Some(to_track))
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the send `{send}` could not move to the track `{to_track}`"),
                });
            }
            if target_bus != current_bus {
                session.document_mut()?.remove_relations(|relation| {
                    relation.from == send && relation.kind == "send"
                });
                let relation = craftkit_sdk::Relation::new(send, target_bus, "send");
                session.document_mut()?.add_relation(relation);
                if let Some(node) = session.document_mut()?.node_mut(send) {
                    node.name = format!("send to {target_bus}");
                }
            }
            Ok(Outcome::changed(format!(
                "moved the send `{send}` to the track `{to_track}`"
            ))
            .with_data(json!({
                "send": send,
                "track": to_track,
                "bus": target_bus,
                "copy": false,
                "lanes": lanes.len(),
            })))
        }
    }
}
