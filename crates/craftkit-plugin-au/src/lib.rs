//! `craftkit-plugin-au` — an **AU unit** in the document.
//!
//! # What is ported
//!
//! The family has plugins in its mixer: an insert holds a plugin by name,
//! a set of parameter values, and the plugin's own **state**, so that a
//! project remembers what a plugin was doing when it was closed.
//!
//! - a **unit** — a node whose payload holds the library it came from and
//!   its **portable class info**: who it is, its audio shape and its
//!   parameters;
//! - the **state** — the class info as portable bytes, carried whole in
//!   the payload as base64 and read by the unit when a command opens it;
//! - the **parameters** — what the unit says it holds, their values and
//!   their ranges.
//!
//! # The class info is the tree's own portable shape
//!
//! AU's own parameter names are CoreFoundation strings and its state is a
//! CoreFoundation property list (`kAudioUnitProperty_ClassInfo`), and
//! CoreFoundation is the platform's. So the tree carries the same facts in
//! its own portable property, [`craftkit_au_abi::PROPERTY_PORTABLE_CLASS_INFO`],
//! whose bytes are [`craftkit_au_abi::ClassInfo`]'s little-endian
//! serialization: the unit's type, subtype, manufacturer, version and
//! name, its input and output stream formats, its slice, and its
//! parameters keyed by UTF-8 name. That is what makes the node remember
//! itself on a tree that has no CoreFoundation.
//!
//! # The instance is not the document
//!
//! An AU instance holds raw addresses into a library that is open, and it
//! is destroyed when the host is finished with it. So no instance is ever
//! kept in a session: a command **opens the unit, gives it the class info
//! the document holds, does its work, and closes it**. The document is
//! left with what the unit said.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use craftkit_au::AuPlugin;
use craftkit_au_abi::{ClassInfo, MAX_AU_BLOCK_SAMPLES, MAX_AU_CLASS_INFO_BYTES, ParameterInfo, characters};
use craftkit_derive::{Command, Layer, NodeKind, Panel};
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Canvas, Document, EngineError, Node, NodeRef, Number, Outcome, Point, Session, Text};

/// The layer of the AU units.
///
/// It needs the core, and it says so.
#[derive(Layer)]
#[layer(id = "au", name = "AU", requires("core"))]
pub struct AuLayer;

/// A **unit**: an identity, a library and the unit's portable class info.
///
/// The payload holds the library it came from, its class info as base64
/// and the most frames it takes in one slice. Nothing else: the instance
/// that said these things is gone, and the bytes are the portable shape
/// the tree wrote down.
#[derive(NodeKind)]
#[node_kind(kind = "au.plugin", label = "Unit", layer = "au", evaluates)]
pub struct PluginKind;

impl PluginKind {
    /// Not drawn.
    ///
    /// A unit is a program, and the kit cannot draw a program: what it can
    /// do is say what the unit is and what it holds.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn Canvas) {}

    /// Not hit.
    fn hit(_node: &Node, _document: &Document, _point: Point) -> bool {
        false
    }

    /// What a unit **means**: who it is, its audio shape and its
    /// parameters, decoded from the portable class info the node carries.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let payload = PluginPayload::from_json(&node.data).ok()?;
        let info = decode_state(&payload.state).ok()?;
        Some(json!({
            "library": payload.library,
            "state_bytes": payload.state.len(),
            "max_frames": payload.max_frames,
            "type": characters(info.unit_type),
            "subtype": characters(info.unit_subtype),
            "manufacturer": characters(info.manufacturer),
            "name": info.name,
            "version": info.version,
            "sample_rate_in": info.input.sample_rate,
            "sample_rate_out": info.output.sample_rate,
            "channels_in": info.input.channels_per_frame,
            "channels_out": info.output.channels_per_frame,
            "params": info.parameters.iter().map(parameter_json).collect::<Vec<_>>(),
        }))
    }
}

/// One **parameter** of a unit, as the document carries it.
fn parameter_json(parameter: &ParameterInfo) -> Json {
    json!({
        "id": parameter.id,
        "name": parameter.name,
        "value": parameter.value,
        "min": parameter.min,
        "max": parameter.max,
    })
}

/// A **unit**, as the document carries it.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginPayload {
    /// The library the unit is in.
    pub library: String,
    /// Its portable class info, as base64.
    pub state: String,
    /// The most frames it takes in one slice.
    pub max_frames: u32,
}

impl PluginPayload {
    /// The unit as it is written.
    pub fn to_json(&self) -> Json {
        json!({
            "library": self.library,
            "state": self.state,
            "max_frames": self.max_frames,
        })
    }

    /// The unit as it is read.
    pub fn from_json(value: &Json) -> Result<PluginPayload, String> {
        let library = value.get("library").and_then(|library| library.as_str()).unwrap_or("").to_string();
        if library.is_empty() {
            return Err("a unit says which library it is in".to_string());
        }
        let state = value.get("state").and_then(|state| state.as_str()).unwrap_or("").to_string();
        if state.is_empty() {
            return Err("a unit carries its class info".to_string());
        }
        let max_frames = value.get("max_frames").and_then(|frames| frames.as_u64()).unwrap_or(0) as u32;
        if max_frames == 0 {
            return Err("a unit takes at least one frame in a slice".to_string());
        }
        Ok(PluginPayload { library, state, max_frames })
    }
}

/// An error, in the kit's own shape.
fn fail(id: &str, message: String) -> EngineError {
    EngineError::Failed { id: id.to_string(), message }
}

/// The class info a node carries.
fn decode_state(state: &str) -> Result<ClassInfo, String> {
    let bytes = craftkit_sdk::bytes::decode(state)?;
    if bytes.len() > MAX_AU_CLASS_INFO_BYTES {
        return Err(format!(
            "the class info is {} bytes, and a portable class info is at most {MAX_AU_CLASS_INFO_BYTES}",
            bytes.len()
        ));
    }
    ClassInfo::decode(&bytes)
}

/// The class info as the payload carries it.
fn encode_state(info: &ClassInfo, id: &str) -> Result<String, EngineError> {
    let bytes = info.encode().map_err(|message| fail(id, message))?;
    Ok(craftkit_sdk::bytes::encode(&bytes))
}

/// Open the unit, give it the class info and the slice, and run `body`.
///
/// The bundle stays open for as long as the body runs and is closed when
/// the body returns: nothing here is kept.
fn with_instance<T>(
    path: &str,
    info: &ClassInfo,
    max_frames: u32,
    id: &str,
    body: impl FnOnce(&craftkit_au::AuInstance<'_>) -> Result<T, EngineError>,
) -> Result<T, EngineError> {
    let plugin = AuPlugin::open(path).map_err(|error| fail(id, error.to_string()))?;
    let instance = plugin.instance().map_err(|error| fail(id, error.to_string()))?;
    instance.set_class_info(info).map_err(|error| fail(id, error.to_string()))?;
    instance.set_maximum_frames(max_frames).map_err(|error| fail(id, error.to_string()))?;
    body(&instance)
}

/// **Attach** a unit to the document.
///
/// The node holds the unit's identity, its class info and its slice, and
/// the class info is the unit's own state: the document cannot read the
/// CoreFoundation list it came from, and it carries the tree's portable
/// serialization instead.
#[derive(Command)]
#[command(id = "au.attach", area = "au", layer = "au", icon = "plus", menu("AU"), mutates, undoable)]
pub struct AttachUnit {
    /// The shared library the unit is in.
    pub path: Text,
}

impl AttachUnit {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let path = self.path.0.trim().to_string();
        if path.is_empty() {
            return Err(fail("au.attach", "a library has a path".to_string()));
        }
        let plugin = AuPlugin::open(&path).map_err(|error| fail("au.attach", error.to_string()))?;
        let instance = plugin.instance().map_err(|error| fail("au.attach", error.to_string()))?;
        let info = instance.class_info().map_err(|error| fail("au.attach", error.to_string()))?;
        let max_frames = instance.maximum_frames().map_err(|error| fail("au.attach", error.to_string()))?;
        let state = encode_state(&info, "au.attach")?;
        let payload = PluginPayload { library: path.clone(), state, max_frames };
        let node = session.document_mut()?.add_node(info.name.clone(), "au.plugin", None);
        if let Some(node) = session.document_mut()?.node_mut(node) {
            node.data = payload.to_json();
        }
        Ok(Outcome::changed(format!("attached the unit `{}`", info.name)).with_data(json!({
            "id": node,
            "kind": "au.plugin",
            "library": path,
            "name": info.name,
            "type": characters(info.unit_type),
            "subtype": characters(info.unit_subtype),
            "manufacturer": characters(info.manufacturer),
            "version": info.version,
            "sample_rate": info.input.sample_rate,
            "channels_in": info.input.channels_per_frame,
            "channels_out": info.output.channels_per_frame,
            "max_frames": max_frames,
            "params": info.parameters.iter().map(parameter_json).collect::<Vec<_>>(),
        })))
    }
}

/// **Detach** a unit: take it out of the document.
///
/// The class info goes with it, because the class info is the unit's.
#[derive(Command)]
#[command(id = "au.detach", area = "au", layer = "au", icon = "minus", menu("AU"), mutates, undoable)]
pub struct DetachUnit {
    /// The unit node.
    pub node: NodeRef,
}

impl DetachUnit {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let node = self.node.0;
        let Some(existing) = session.document().node(node) else {
            return Err(fail("au.detach", format!("there is no node `{node}`")));
        };
        if existing.kind != "au.plugin" {
            return Err(fail("au.detach", format!("the node `{node}` is not a unit")));
        }
        let name = existing.name.clone();
        session.document_mut()?.remove_node(node);
        Ok(Outcome::changed(format!("detached the unit `{name}`")).with_data(json!({ "id": node })))
    }
}

/// **Set** a parameter of a unit, and keep the class info that follows.
///
/// The parameter is named by its UTF-8 name, and a value outside the
/// unit's range is **refused**: the tree refuses, it does not clamp.
#[derive(Command)]
#[command(id = "au.parameter.set", area = "au", layer = "au", icon = "list", menu("AU"), mutates, undoable)]
pub struct SetParameter {
    /// The unit node.
    pub node: NodeRef,
    /// Which parameter: the name the unit says.
    pub parameter: Text,
    /// What it is set to.
    pub value: Number,
}

impl SetParameter {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "au.parameter.set";
        let node = self.node.0;
        let payload = read_payload(session, node, id)?;
        let name = self.parameter.0.trim().to_string();
        if name.is_empty() {
            return Err(fail(id, "a parameter has a name".to_string()));
        }
        let value = self.value.0;
        if !value.is_finite() {
            return Err(fail(id, "a value is a number".to_string()));
        }
        let library = payload.library.clone();
        let max_frames = payload.max_frames;
        let mut info = decode_state(&payload.state).map_err(|message| fail(id, message))?;
        let Some(parameter) = info.parameters.iter_mut().find(|parameter| parameter.name == name) else {
            return Err(fail(id, format!("the unit has no parameter called `{name}`")));
        };
        if value < parameter.min || value > parameter.max {
            return Err(fail(
                id,
                format!(
                    "the parameter `{name}` is {value} and its range is {} to {}",
                    parameter.min, parameter.max
                ),
            ));
        }
        parameter.value = value;
        // The unit is given the new class info, and what the unit says is
        // what the document keeps.
        let back = with_instance(&library, &info, max_frames, id, |instance| {
            instance.class_info().map_err(|error| fail(id, error.to_string()))
        })?;
        let settled =
            back.parameters.iter().find(|parameter| parameter.name == name).map(|p| p.value).unwrap_or(value);
        let updated = PluginPayload { library, state: encode_state(&back, id)?, max_frames };
        write_payload(session, node, &updated)?;
        Ok(Outcome::changed(format!("set the parameter {name} of `{}`", back.name)).with_data(json!({
            "id": node,
            "parameter": name,
            "value": settled,
            "params": back.parameters.iter().map(parameter_json).collect::<Vec<_>>(),
        })))
    }
}

/// **Read** the state of a unit, as the unit reads it.
///
/// The host cannot read a CoreFoundation property list, so the unit is
/// given the portable class info the document holds and is asked what it
/// makes of it.
#[derive(Command)]
#[command(id = "au.state", area = "au", layer = "au", icon = "list", menu("AU"), no_journal)]
pub struct ReadState {
    /// The unit node.
    pub node: NodeRef,
}

impl ReadState {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "au.state";
        let node = self.node.0;
        let payload = read_payload(session, node, id)?;
        let info = decode_state(&payload.state).map_err(|message| fail(id, message))?;
        let (back, max_frames) =
            with_instance(&payload.library, &info, payload.max_frames, id, |instance| {
                let info = instance.class_info().map_err(|error| fail(id, error.to_string()))?;
                let frames = instance.maximum_frames().map_err(|error| fail(id, error.to_string()))?;
                Ok((info, frames))
            })?;
        let bytes = back.encode().map_err(|message| fail(id, message))?;
        Ok(Outcome::new(format!("`{}` holds {} bytes of class info", back.name, bytes.len())).with_data(
            json!({
                "id": node,
                "library": payload.library,
                "state_bytes": bytes.len(),
                "type": characters(back.unit_type),
                "subtype": characters(back.unit_subtype),
                "manufacturer": characters(back.manufacturer),
                "name": back.name,
                "version": back.version,
                "sample_rate": back.input.sample_rate,
                "channels_in": back.input.channels_per_frame,
                "channels_out": back.output.channels_per_frame,
                "max_frames": max_frames,
                "params": back.parameters.iter().map(parameter_json).collect::<Vec<_>>(),
            }),
        ))
    }
}

/// **Run** a block of audio through the unit.
///
/// The block is one channel of samples; the unit says how many channels
/// it has, and the kit asks rather than guesses. What comes out is what
/// the unit did to what went in.
#[derive(Command)]
#[command(id = "au.process", area = "au", layer = "au", icon = "list", menu("AU"), no_journal)]
pub struct ProcessBlock {
    /// The unit node.
    pub node: NodeRef,
    /// The samples that go in: a list of numbers.
    pub input: craftkit_sdk::serde_json::Value,
}

impl ProcessBlock {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = "au.process";
        let node = self.node.0;
        let payload = read_payload(session, node, id)?;
        let input = samples_of(&self.input, id)?;
        let info = decode_state(&payload.state).map_err(|message| fail(id, message))?;
        let mut output = vec![0.0f32; input.len()];
        with_instance(&payload.library, &info, payload.max_frames, id, |instance| {
            instance.initialize().map_err(|error| fail(id, error.to_string()))?;
            instance.render(&input, &mut output).map_err(|error| fail(id, error.to_string()))?;
            instance.uninitialize().map_err(|error| fail(id, error.to_string()))?;
            Ok(())
        })?;
        Ok(Outcome::new(format!("ran {} samples through `{}`", input.len(), info.name)).with_data(json!({
            "id": node,
            "frames": input.len(),
            "input": input,
            "output": output,
        })))
    }
}

/// The samples of a raw value, as numbers.
///
/// A block is a list of numbers, and anything else is refused: a value
/// that is not a number is not a sample.
fn samples_of(value: &Json, id: &str) -> Result<Vec<f32>, EngineError> {
    let Some(items) = value.as_array() else {
        return Err(fail(id, "a block is a list of numbers".to_string()));
    };
    if items.is_empty() {
        return Err(fail(id, "a block holds at least one sample".to_string()));
    }
    if items.len() > MAX_AU_BLOCK_SAMPLES {
        return Err(fail(
            id,
            format!(
                "a block holds at most {MAX_AU_BLOCK_SAMPLES} samples, and this one holds {}",
                items.len()
            ),
        ));
    }
    let mut samples = Vec::with_capacity(items.len());
    for item in items {
        let Some(number) = item.as_f64() else {
            return Err(fail(id, "a block is a list of numbers".to_string()));
        };
        if !number.is_finite() {
            return Err(fail(id, "a sample is a number".to_string()));
        }
        samples.push(number as f32);
    }
    Ok(samples)
}

/// The panel that shows the units.
#[derive(Panel)]
#[panel(
    id = "panel.au",
    label = "AU",
    layer = "au",
    commands("au.attach", "au.detach", "au.parameter.set", "au.state", "au.process")
)]
pub struct AuPanel;

/// The payload of a node, read.
fn read_payload(session: &Session, node: u64, id: &str) -> Result<PluginPayload, EngineError> {
    let Some(existing) = session.document().node(node) else {
        return Err(fail(id, format!("there is no node `{node}`")));
    };
    if existing.kind != "au.plugin" {
        return Err(fail(id, format!("the node `{node}` is not a unit")));
    }
    PluginPayload::from_json(&existing.data).map_err(|message| fail(id, message))
}

/// The payload of a node, written.
fn write_payload(session: &mut Session, node: u64, payload: &PluginPayload) -> Result<(), EngineError> {
    let document = session.document_mut()?;
    if let Some(node) = document.node_mut(node) {
        node.data = payload.to_json();
    }
    Ok(())
}

// The whole of the battery, on every target.
craftkit_sdk::plugin_anchor!(
    AuLayer,
    PluginKind,
    AttachUnit,
    DetachUnit,
    SetParameter,
    ReadState,
    ProcessBlock,
    AuPanel
);
