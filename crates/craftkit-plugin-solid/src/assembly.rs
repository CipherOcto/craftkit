//! The **assembly**: a list of occurrences of components, with its joints, its
//! motion studies, its contacts, its interference and its mass properties.
//!
//! # What this is
//!
//! An assembly is a node under a solid document. Its **occurrences** place a
//! component — another solid document — at a place of the assembly. Its
//! **joints** hold the occurrences in relation: a `fixed` joint holds them
//! where they are, and a `prismatic` joint moves one occurrence along an axis
//! by its value. A **motion study** moves the joint it names to a value and
//! reports the places of every occurrence at that value. Everything else —
//! the **contacts**, the **interference** and the **mass properties** — is
//! derived every time the assembly is asked for and never stored.
//!
//! # The rules
//!
//! - an **occurrence** names a component that is a solid document whose body
//!   builds, and no two occurrences share a name;
//! - a **joint** joins two occurrences of the assembly, and no joint joins an
//!   occurrence to itself; its kind is from the closed table `fixed` or
//!   `prismatic`;
//! - a **fixed** joint holds its occurrences in place and has no axis and no
//!   value, and a motion study cannot move it;
//! - a **prismatic** joint moves its `to` occurrence along one axis — `x`,
//!   `y` or `z` — by a finite value; two prismatic joints that move the same
//!   occurrence along the same axis cannot both hold and are refused;
//! - a **motion study** names a joint and a finite value, and a study that
//!   names a joint the assembly does not hold is refused by name;
//! - a **contact** is a pair of occurrences whose placed boxes touch on one
//!   axis and overlap on the other two; an **interference** is a pair whose
//!   placed boxes overlap in volume;
//! - the **mass properties** are the volume, the area, the mass at unit
//!   density, the volume-weighted centre and the bounds of the placed bodies.

use craftkit_derive::{NodeKind, commands};
use craftkit_sdk::serde_json::{Map, Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of an **assembly**: a node under a solid document.
pub const ASSEMBLY_KIND: &str = "solid.assembly";

/// The **kinds** a joint may have: the tree's own closed table.
pub const JOINT_KINDS: [&str; 2] = ["fixed", "prismatic"];

/// The **axes** a prismatic joint may move along.
const AXES: [&str; 3] = ["x", "y", "z"];

/// The most **occurrences** one assembly may hold.
const MAX_OCCURRENCES: usize = 1_000;

/// The most **joints** one assembly may hold.
const MAX_JOINTS: usize = 1_000;

/// The most **studies** one assembly may hold.
const MAX_STUDIES: usize = 1_000;

/// How far apart two placed boxes may be and still count as touching.
const TOUCH_TOLERANCE: f64 = 1e-9;

/// One **occurrence** of an assembly: a component at a place.
struct Occurrence {
    name: String,
    component: u64,
    place: [f64; 3],
}

/// One **joint** of an assembly.
struct Joint {
    name: String,
    kind: String,
    from: String,
    to: String,
    axis: Option<usize>,
    value: f64,
}

/// One **motion study** of an assembly: a joint moved to a value.
struct Study {
    name: String,
    joint: String,
    value: f64,
}

/// A **number** field of an object, checked to be finite.
fn number(map: &Map<String, Json>, key: &str, what: &str) -> Result<Option<f64>, String> {
    let Some(value) = map.get(key) else { return Ok(None) };
    let Some(number) = value.as_f64() else {
        return Err(format!("`{key}` of {what} is not a number"));
    };
    if !number.is_finite() {
        return Err(format!("`{key}` of {what} is not a finite number: it is {number}"));
    }
    Ok(Some(number))
}

/// A **string** field of an object, checked not to be empty.
fn text_of(map: &Map<String, Json>, key: &str, what: &str) -> Result<String, String> {
    let Some(value) = map.get(key) else {
        return Err(format!("{what} needs `{key}`"));
    };
    let Some(text) = value.as_str() else {
        return Err(format!("`{key}` of {what} is not text"));
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(format!("`{key}` of {what} is empty"));
    }
    Ok(text)
}

/// Refuse the **unknown fields** of an object by name.
fn only_keys(map: &Map<String, Json>, allowed: &[&str], what: &str) -> Result<(), String> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!(
                "`{key}` is not one of the values of {what}: they are {}",
                allowed.join(", ")
            ));
        }
    }
    Ok(())
}

/// The **occurrences** of an assembly, checked.
fn parse_occurrences(value: &Json) -> Result<Vec<Occurrence>, String> {
    let Some(items) = value.as_array() else {
        return Err("the occurrences are not a list".to_string());
    };
    if items.is_empty() {
        return Err("an assembly needs at least one occurrence".to_string());
    }
    if items.len() > MAX_OCCURRENCES {
        return Err(format!("an assembly may have at most {MAX_OCCURRENCES} occurrences"));
    }
    let mut occurrences: Vec<Occurrence> = Vec::with_capacity(items.len());
    for item in items {
        let Some(map) = item.as_object() else {
            return Err("an occurrence is not an object".to_string());
        };
        only_keys(map, &["name", "component", "x", "y", "z"], "an occurrence")?;
        let name = text_of(map, "name", "an occurrence")?;
        let Some(component) = map.get("component").and_then(|value| value.as_u64()) else {
            return Err(format!("the occurrence `{name}` needs a `component`"));
        };
        let x = number(map, "x", "an occurrence")?.unwrap_or(0.0);
        let y = number(map, "y", "an occurrence")?.unwrap_or(0.0);
        let z = number(map, "z", "an occurrence")?.unwrap_or(0.0);
        if occurrences.iter().any(|held| held.name == name) {
            return Err(format!("two occurrences are named `{name}`"));
        }
        occurrences.push(Occurrence { name, component, place: [x, y, z] });
    }
    Ok(occurrences)
}

/// The **joints** of an assembly, checked against its occurrences.
fn parse_joints(value: &Json, occurrences: &[Occurrence]) -> Result<Vec<Joint>, String> {
    let Some(items) = value.as_array() else {
        return Err("the joints are not a list".to_string());
    };
    if items.len() > MAX_JOINTS {
        return Err(format!("an assembly may have at most {MAX_JOINTS} joints"));
    }
    let exists = |name: &str| occurrences.iter().any(|occurrence| occurrence.name == name);
    let mut joints: Vec<Joint> = Vec::with_capacity(items.len());
    for item in items {
        let Some(map) = item.as_object() else {
            return Err("a joint is not an object".to_string());
        };
        only_keys(map, &["name", "kind", "from", "to", "axis", "value"], "a joint")?;
        let name = text_of(map, "name", "a joint")?;
        if joints.iter().any(|held| held.name == name) {
            return Err(format!("two joints are named `{name}`"));
        }
        let kind = text_of(map, "kind", "a joint")?;
        if !JOINT_KINDS.contains(&kind.as_str()) {
            return Err(format!("`{kind}` is not a kind of joint: it is one of {}", JOINT_KINDS.join(", ")));
        }
        let from = text_of(map, "from", "a joint")?;
        let to = text_of(map, "to", "a joint")?;
        if !exists(&from) {
            return Err(format!(
                "the joint `{name}` names the occurrence `{from}` and the assembly has no such occurrence"
            ));
        }
        if !exists(&to) {
            return Err(format!(
                "the joint `{name}` names the occurrence `{to}` and the assembly has no such occurrence"
            ));
        }
        if from == to {
            return Err(format!("the joint `{name}` joins the occurrence `{from}` to itself"));
        }
        let mut axis: Option<usize> = None;
        let mut value = 0.0f64;
        if kind == "fixed" {
            if map.contains_key("axis") {
                return Err(format!(
                    "the fixed joint `{name}` has no axis: a fixed joint holds its occurrences in place"
                ));
            }
            if map.contains_key("value") {
                return Err(format!(
                    "the fixed joint `{name}` has no value: a fixed joint holds its occurrences in place"
                ));
            }
        } else {
            let Some(axis_text) = map.get("axis").and_then(|axis| axis.as_str()) else {
                return Err(format!("the prismatic joint `{name}` needs an `axis`"));
            };
            let Some(slot) = AXES.iter().position(|axis| *axis == axis_text.trim()) else {
                return Err(format!(
                    "`{axis_text}` is not an axis of the prismatic joint `{name}`: it is one of {}",
                    AXES.join(", ")
                ));
            };
            axis = Some(slot);
            value = number(map, "value", "a joint")?.unwrap_or(0.0);
            if let Some(other) =
                joints.iter().find(|held| held.kind == "prismatic" && held.to == to && held.axis == axis)
            {
                return Err(format!(
                    "the joints `{}` and `{name}` both move `{to}` along `{}` and cannot both hold",
                    other.name, AXES[slot]
                ));
            }
        }
        joints.push(Joint { name, kind, from, to, axis, value });
    }
    Ok(joints)
}

/// The **studies** of an assembly, checked against its joints.
fn parse_studies(value: &Json, joints: &[Joint]) -> Result<Vec<Study>, String> {
    let Some(items) = value.as_array() else {
        return Err("the studies are not a list".to_string());
    };
    if items.len() > MAX_STUDIES {
        return Err(format!("an assembly may have at most {MAX_STUDIES} studies"));
    }
    let mut studies: Vec<Study> = Vec::with_capacity(items.len());
    for item in items {
        let Some(map) = item.as_object() else {
            return Err("a study is not an object".to_string());
        };
        only_keys(map, &["name", "joint", "value"], "a study")?;
        let name = text_of(map, "name", "a study")?;
        if studies.iter().any(|held| held.name == name) {
            return Err(format!("two studies are named `{name}`"));
        }
        let joint = text_of(map, "joint", "a study")?;
        let Some(held) = joints.iter().find(|held| held.name == joint) else {
            return Err(format!(
                "the study `{name}` names the joint `{joint}` and the assembly has no such joint"
            ));
        };
        if held.kind != "prismatic" {
            return Err(format!(
                "the study `{name}` moves the fixed joint `{joint}` and a fixed joint cannot be moved"
            ));
        }
        let Some(value) = number(map, "value", "a study")? else {
            return Err(format!("the study `{name}` needs a `value`"));
        };
        studies.push(Study { name, joint, value });
    }
    Ok(studies)
}

/// The **occurrences**, **joints** and **studies** an assembly node holds.
type Assembly = (Vec<Occurrence>, Vec<Joint>, Vec<Study>);

/// The **occurrences**, **joints** and **studies** an assembly node holds.
fn assembly_of(node: &Node) -> Result<Assembly, String> {
    let Some(data) = node.data.as_object() else {
        return Err("the assembly holds no description".to_string());
    };
    let Some(occurrences_value) = data.get("occurrences") else {
        return Err("the assembly holds no occurrences".to_string());
    };
    let occurrences = parse_occurrences(occurrences_value)?;
    let Some(joints_value) = data.get("joints") else {
        return Err("the assembly holds no joints".to_string());
    };
    let joints = parse_joints(joints_value, &occurrences)?;
    let Some(studies_value) = data.get("studies") else {
        return Err("the assembly holds no studies".to_string());
    };
    let studies = parse_studies(studies_value, &joints)?;
    Ok((occurrences, joints, studies))
}

/// The **occurrences** of an assembly, as its node stores them.
fn occurrences_json(occurrences: &[Occurrence]) -> Json {
    Json::Array(
        occurrences
            .iter()
            .map(|occurrence| {
                json!({
                    "name": occurrence.name,
                    "component": occurrence.component,
                    "x": occurrence.place[0],
                    "y": occurrence.place[1],
                    "z": occurrence.place[2],
                })
            })
            .collect(),
    )
}

/// The **joints** of an assembly, as its node stores them.
fn joints_json(joints: &[Joint]) -> Json {
    Json::Array(
        joints
            .iter()
            .map(|joint| match joint.axis {
                Some(slot) => json!({
                    "name": joint.name,
                    "kind": joint.kind,
                    "from": joint.from,
                    "to": joint.to,
                    "axis": AXES[slot],
                    "value": joint.value,
                }),
                None => json!({
                    "name": joint.name,
                    "kind": joint.kind,
                    "from": joint.from,
                    "to": joint.to,
                }),
            })
            .collect(),
    )
}

/// The **studies** of an assembly, as its node stores them.
fn studies_json(studies: &[Study]) -> Json {
    Json::Array(
        studies
            .iter()
            .map(|study| json!({ "name": study.name, "joint": study.joint, "value": study.value }))
            .collect(),
    )
}

/// The **offset** a list of joints gives an occurrence: how far along each
/// axis the joint that moves it, with the given joint's value replaced by
/// `over`, pushes it.
fn offset_of(occurrence: &str, joints: &[Joint], over: Option<(&str, f64)>) -> [f64; 3] {
    let mut offset = [0.0f64; 3];
    for joint in joints {
        if joint.kind != "prismatic" || joint.to != occurrence {
            continue;
        }
        let Some(slot) = joint.axis else { continue };
        let value = match over {
            Some((name, value)) if name == joint.name => value,
            _ => joint.value,
        };
        offset[slot] += value;
    }
    offset
}

/// A **placed body**: the bounds of a component's body at a place.
struct Placed {
    name: String,
    component: u64,
    place: [f64; 3],
    volume: f64,
    area: f64,
    min: [f64; 3],
    max: [f64; 3],
    centre: [f64; 3],
    error: Option<String>,
}

/// A **list of three numbers**: a point or a bound.
fn triple(value: &Json, what: &str) -> Result<[f64; 3], String> {
    let Some(items) = value.as_array() else {
        return Err(format!("{what} is not a list of three numbers"));
    };
    if items.len() != 3 {
        return Err(format!("{what} has {} numbers and it has three", items.len()));
    }
    let mut out = [0.0f64; 3];
    for (slot, item) in items.iter().enumerate() {
        let Some(number) = item.as_f64() else {
            return Err(format!("{what} is not a list of numbers"));
        };
        out[slot] = number;
    }
    Ok(out)
}

/// The **placed body** of one occurrence, or the reason it cannot be built.
fn place_occurrence(
    occurrence: &Occurrence,
    joints: &[Joint],
    document: &Document,
) -> Result<Placed, String> {
    let Some(component) = document.node(occurrence.component) else {
        return Err(format!("there is no component `{}`", occurrence.component));
    };
    if component.kind != crate::body::DOCUMENT_KIND {
        return Err(format!(
            "the component `{}` is a `{}` and not a solid document",
            occurrence.component, component.kind
        ));
    }
    let body = crate::body::body_of(component)
        .map_err(|message| format!("the component `{}` cannot be built: {message}", occurrence.name))?;
    let (volume, centre) = crate::body::body_centre(component)
        .map_err(|message| format!("the component `{}` cannot be built: {message}", occurrence.name))?;
    let offset = offset_of(&occurrence.name, joints, None);
    let place =
        [occurrence.place[0] + offset[0], occurrence.place[1] + offset[1], occurrence.place[2] + offset[2]];
    let Some(bounds) = body.get("bounds") else {
        return Err(format!("the component `{}` reports no bounds", occurrence.name));
    };
    let min = triple(bounds.get("min").unwrap_or(&Json::Null), "the body's lower bound")?;
    let max = triple(bounds.get("max").unwrap_or(&Json::Null), "the body's upper bound")?;
    Ok(Placed {
        name: occurrence.name.clone(),
        component: occurrence.component,
        place,
        volume,
        area: body.get("area").and_then(|area| area.as_f64()).unwrap_or(0.0),
        min: [min[0] + place[0], min[1] + place[1], min[2] + place[2]],
        max: [max[0] + place[0], max[1] + place[1], max[2] + place[2]],
        centre: [centre[0] + place[0], centre[1] + place[1], centre[2] + place[2]],
        error: None,
    })
}

/// What two placed bodies make together: a contact, an interference, or
/// nothing.
enum Pair {
    /// They touch on one axis and overlap on the other two.
    Contact { area: f64 },
    /// They overlap in volume.
    Interference { volume: f64, min: [f64; 3], max: [f64; 3] },
}

/// The **pair** two placed bodies make, if any.
fn pair_of(one: &Placed, other: &Placed) -> Option<Pair> {
    let mut low = [0.0f64; 3];
    let mut high = [0.0f64; 3];
    let mut extents = [0.0f64; 3];
    for slot in 0..3 {
        low[slot] = one.min[slot].max(other.min[slot]);
        high[slot] = one.max[slot].min(other.max[slot]);
        extents[slot] = high[slot] - low[slot];
        if extents[slot] < -TOUCH_TOLERANCE {
            return None;
        }
    }
    let touching = extents.iter().filter(|extent| extent.abs() <= TOUCH_TOLERANCE).count();
    let overlapping = extents.iter().filter(|extent| **extent > TOUCH_TOLERANCE).count();
    if overlapping == 3 {
        let volume = extents[0] * extents[1] * extents[2];
        return Some(Pair::Interference { volume, min: low, max: high });
    }
    if overlapping == 2 && touching == 1 {
        let mut area = 1.0f64;
        for extent in extents {
            if extent > TOUCH_TOLERANCE {
                area *= extent;
            }
        }
        return Some(Pair::Contact { area });
    }
    None
}

/// The **facts** of an assembly: its occurrences, joints, studies, contacts,
/// interference and mass properties, derived every time it is asked for.
fn assembly_facts(node: &Node, document: &Document) -> Json {
    let empty = |error: String| {
        json!({
            "occurrences": [],
            "joints": [],
            "studies": [],
            "contacts": [],
            "interference": [],
            "volume": Json::Null,
            "area": Json::Null,
            "mass": Json::Null,
            "centre": Json::Null,
            "bounds": Json::Null,
            "error": error,
        })
    };
    let (occurrences, joints, studies) = match assembly_of(node) {
        Ok(parsed) => parsed,
        Err(error) => return empty(error),
    };
    let mut placed: Vec<Placed> = Vec::with_capacity(occurrences.len());
    for occurrence in &occurrences {
        match place_occurrence(occurrence, &joints, document) {
            Ok(one) => placed.push(one),
            Err(error) => return empty(error),
        }
    }
    // The mass properties: the volume, the area, the mass at unit density,
    // the volume-weighted centre and the bounds.
    let mut volume = 0.0f64;
    let mut area = 0.0f64;
    let mut moment = [0.0f64; 3];
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for one in &placed {
        volume += one.volume;
        area += one.area;
        for slot in 0..3 {
            moment[slot] += one.volume * one.centre[slot];
            min[slot] = min[slot].min(one.min[slot]);
            max[slot] = max[slot].max(one.max[slot]);
        }
    }
    let centre = if volume > 0.0 {
        [moment[0] / volume, moment[1] / volume, moment[2] / volume]
    } else {
        [0.0, 0.0, 0.0]
    };
    // The contacts and the interference, over every pair of occurrences.
    let mut contacts: Vec<Json> = Vec::new();
    let mut interference: Vec<Json> = Vec::new();
    for first in 0..placed.len() {
        for second in (first + 1)..placed.len() {
            let Some(one) = placed.get(first) else { continue };
            let Some(other) = placed.get(second) else { continue };
            match pair_of(one, other) {
                Some(Pair::Contact { area }) => {
                    contacts.push(json!({ "a": one.name, "b": other.name, "area": area }));
                }
                Some(Pair::Interference { volume, min, max }) => {
                    interference.push(json!({
                        "a": one.name,
                        "b": other.name,
                        "volume": volume,
                        "bounds": { "min": min, "max": max },
                    }));
                }
                None => {}
            }
        }
    }
    // The studies: every occurrence's place with the named joint moved to the
    // study's value.
    let studies_json: Vec<Json> = studies
        .iter()
        .map(|study| {
            let poses: Vec<Json> = occurrences
                .iter()
                .map(|occurrence| {
                    let offset = offset_of(&occurrence.name, &joints, Some((&study.joint, study.value)));
                    json!({
                        "occurrence": occurrence.name,
                        "place": [
                            occurrence.place[0] + offset[0],
                            occurrence.place[1] + offset[1],
                            occurrence.place[2] + offset[2],
                        ],
                    })
                })
                .collect();
            json!({
                "name": study.name,
                "joint": study.joint,
                "value": study.value,
                "poses": poses,
            })
        })
        .collect();
    let joints_json: Vec<Json> = joints
        .iter()
        .map(|joint| match joint.axis {
            Some(slot) => json!({
                "name": joint.name,
                "kind": joint.kind,
                "from": joint.from,
                "to": joint.to,
                "axis": AXES[slot],
                "value": joint.value,
            }),
            None => json!({
                "name": joint.name,
                "kind": joint.kind,
                "from": joint.from,
                "to": joint.to,
            }),
        })
        .collect();
    let occurrences_json: Vec<Json> = placed
        .iter()
        .map(|one| {
            json!({
                "name": one.name,
                "component": one.component,
                "place": one.place,
                "volume": one.volume,
                "area": one.area,
                "mass": one.volume,
                "centre": one.centre,
                "bounds": { "min": one.min, "max": one.max },
                "error": one.error,
            })
        })
        .collect();
    json!({
        "occurrences": occurrences_json,
        "joints": joints_json,
        "studies": studies_json,
        "contacts": contacts,
        "interference": interference,
        "volume": volume,
        "area": area,
        "mass": volume,
        "centre": centre,
        "bounds": { "min": min, "max": max },
        "error": Json::Null,
    })
}

/// An **assembly node**: its occurrences, its joints and its studies.
#[derive(NodeKind)]
#[node_kind(kind = "solid.assembly", label = "Assembly", layer = "solid", evaluates)]
pub struct SolidAssemblyKind;

impl SolidAssemblyKind {
    /// Not drawn.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// What an assembly **means**: its placed occurrences, its joints, its
    /// studies, its contacts, its interference and its mass properties.
    fn evaluate(node: &Node, document: &Document) -> Option<Json> {
        Some(assembly_facts(node, document))
    }
}

/// What a **build** is asked for: the occurrences, joints and studies.
struct Request {
    name: String,
    occurrences: Vec<Occurrence>,
    joints: Vec<Joint>,
    studies: Vec<Study>,
}

/// The **request** of a build, checked, with every component's body built.
fn request_of(
    session: &Session,
    document: &Node,
    name: &str,
    occurrences: &Json,
    joints: &Json,
    studies: &Json,
) -> Result<Request, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("an assembly has a name".to_string());
    }
    if document.children.iter().any(|child| child.kind == ASSEMBLY_KIND && child.name == name) {
        return Err(format!("the document already has an assembly named `{name}`"));
    }
    let occurrences = parse_occurrences(occurrences)?;
    let joints = parse_joints(joints, &occurrences)?;
    let studies = parse_studies(studies, &joints)?;
    for occurrence in &occurrences {
        let Some(component) = session.document().node(occurrence.component) else {
            return Err(format!(
                "the occurrence `{}` names the component `{}` and there is no such node",
                occurrence.name, occurrence.component
            ));
        };
        if component.kind != crate::body::DOCUMENT_KIND {
            return Err(format!(
                "the occurrence `{}` names the node `{}` which is a `{}` and not a solid document",
                occurrence.name, occurrence.component, component.kind
            ));
        }
        crate::body::body_of(component).map_err(|message| {
            format!("the occurrence `{}`: the component's body cannot be built: {message}", occurrence.name)
        })?;
        crate::body::body_centre(component).map_err(|message| {
            format!("the occurrence `{}`: the component's body cannot be built: {message}", occurrence.name)
        })?;
    }
    Ok(Request { name, occurrences, joints, studies })
}

commands! {
    /// **Assemble** occurrences of components into an assembly.
    ///
    /// The occurrences place solid documents at places of the assembly, the
    /// joints hold them in relation and the studies move them; everything the
    /// assembly derives — its contacts, its interference and its mass
    /// properties — is a fact of the assembly node.
    solid.assembly.build {
        area: "solid",
        layer: "solid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The solid document the assembly goes in.
            document: NodeRef,
            /// What to call the assembly.
            name: Text,
            /// The occurrences, as a list of `{ name, component, x, y, z }` objects.
            occurrences: Json,
            /// The joints, as a list of `{ name, kind, from, to, axis, value }` objects.
            joints: Json,
            /// The studies, as a list of `{ name, joint, value }` objects.
            studies: Json,
        },
        run: {
            let id = "solid.assembly.build".to_string();
            let document = crate::body::document_of(session, &id, self.document.0)?;
            let request = request_of(
                session,
                &document,
                &self.name.0,
                &self.occurrences,
                &self.joints,
                &self.studies,
            )
            .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            let data = json!({
                "occurrences": occurrences_json(&request.occurrences),
                "joints": joints_json(&request.joints),
                "studies": studies_json(&request.studies),
            });
            let node = session.document_mut()?.add_node_with_under(
                Some(self.document.0),
                request.name.clone(),
                ASSEMBLY_KIND,
                None,
                data,
            );
            Ok(Outcome::changed(format!("assembled {}", request.name)).with_data(json!({
                "id": node,
                "name": request.name,
                "occurrences": request.occurrences.len(),
                "joints": request.joints.len(),
                "studies": request.studies.len(),
            })))
        }
    }
}
