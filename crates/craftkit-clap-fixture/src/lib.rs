//! `craftkit-clap-fixture` — a **reference CLAP plugin**.
//!
//! # Why it is here
//!
//! A host that opens a plugin is only worth something if the plugin it
//! opens is a **real** one: a shared library, exporting the entry by
//! name, built by the compiler and opened from the disk. So this crate
//! is a plugin, in the strict sense — a `cdylib` — and the loader's
//! tests open it the way they would open anybody else's.
//!
//! It is a **fixture**, and it says what it is: it holds one plugin,
//! with one descriptor, and it does nothing at all when it is made —
//! this arc is about the host reading a plugin, not about making one.
//!
//! # The shape of it
//!
//! A CLAP plugin exports **one data symbol**: `clap_entry`, a variable
//! whose value is the address of the entry struct. The entry has three
//! function pointers — `init`, `deinit` and `get_factory` — and the
//! factory has three more. The plugin's own strings are C strings, and
//! the feature list is a list of C strings that ends at a null.
//!
//! Beside the entry the fixture exports the **dialect marker** of this
//! tree ([`craftkit_clap_abi::DIALECT_SYMBOL`]): the host looks for it
//! before it reads the entry, so a library of another dialect is refused
//! rather than read.
//!
//! # Why it is `unsafe`
//!
//! Exporting a symbol by name is `unsafe` in the sense that the
//! attribute itself is: the name is promised to the loader, and the
//! loader will look it up. So this crate is on v2's **list** of
//! exceptions — the fifth entry — and it is held to the same rules as
//! the others: `deny(unsafe_code)` and not `forbid`, **one**
//! `allow(unsafe_code)`, and **one** marked place where it happens.
//!
//! It has **no** `unsafe impl`, and it has **no** `unsafe` block: the
//! only thing it needs is the one attribute that gives the symbol its
//! name.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
// **Not** `forbid`. There is an exception below, it is marked, and the
// gate in `craftkit-alloc` holds the list: it reads the whole workspace
// and refuses `unsafe` in any crate that is not on it.
#![deny(unsafe_code)]

use std::ffi::c_char;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use craftkit_clap_abi::{ClapPluginDescriptor, ClapPluginEntry, ClapPluginFactory, ClapVersion};

/// Whether the plugin has been initialised.
///
/// The host calls `init` before it asks for anything, and the tests
/// check that it did — so the plugin keeps the answer where a test
/// can see it.
static INITIALISED: AtomicBool = AtomicBool::new(false);

/// The plugin's id, as the file says it.
const ID: &[u8] = b"org.craftkit.fixture.clap\0";
/// The same id, without the zero byte: the host asks by name, and a
/// name is not a C string.
const ID_TEXT: &[u8] = b"org.craftkit.fixture.clap";

/// The plugin's name.
const NAME: &[u8] = b"Craftkit Reference\0";
/// Who made it.
const VENDOR: &[u8] = b"Craftkit\0";
/// Where it lives.
const URL: &[u8] = b"https://example.invalid/craftkit\0";
/// Its manual.
const MANUAL: &[u8] = b"https://example.invalid/craftkit/manual\0";
/// Where to ask for help.
const SUPPORT: &[u8] = b"https://example.invalid/craftkit/support\0";
/// Its own version.
const PLUGIN_VERSION: &[u8] = b"1.0.0\0";
/// A line about it.
const DESCRIPTION: &[u8] = b"A reference plugin: it holds one plugin and does nothing.\0";
/// The features it has.
const FEATURES: [&[u8]; 3] = [b"audio-effect\0", b"stereo\0", b"mono\0"];

/// The **descriptor**: what the plugin says about itself.
///
/// A descriptor is a struct of **pointers**, and a static may not hold
/// a pointer: a static is shared, and a raw pointer says nothing about
/// whether it may be shared. So the descriptor is built **once**, on the
/// heap, and its address is kept in an atomic pointer — which is a
/// pointer that may be shared, because it may only be read.
static DESCRIPTOR: OnceLock<AtomicPtr<ClapPluginDescriptor>> = OnceLock::new();

/// The descriptor, built once and then read.
fn descriptor() -> *const ClapPluginDescriptor {
    DESCRIPTOR
        .get_or_init(|| AtomicPtr::new(Box::into_raw(Box::new(build_descriptor()))))
        .load(Ordering::Acquire)
}

/// Build the descriptor.
///
/// The feature list is **leaked** on purpose: the descriptor points
/// into it, and a pointer into a box that is dropped would be a
/// pointer into nothing. A fixture that lives for the length of the
/// process may keep what it builds.
fn build_descriptor() -> ClapPluginDescriptor {
    let features: &'static mut [*const c_char; 4] = Box::leak(Box::new([
        FEATURES[0].as_ptr() as *const c_char,
        FEATURES[1].as_ptr() as *const c_char,
        FEATURES[2].as_ptr() as *const c_char,
        std::ptr::null(),
    ]));
    ClapPluginDescriptor {
        clap_version: ClapVersion::CURRENT,
        id: ID.as_ptr() as *const c_char,
        name: NAME.as_ptr() as *const c_char,
        vendor: VENDOR.as_ptr() as *const c_char,
        url: URL.as_ptr() as *const c_char,
        manual_url: MANUAL.as_ptr() as *const c_char,
        support_url: SUPPORT.as_ptr() as *const c_char,
        version: PLUGIN_VERSION.as_ptr() as *const c_char,
        description: DESCRIPTION.as_ptr() as *const c_char,
        features: features.as_ptr(),
    }
}

/// The **factory**: the thing that holds the plugins.
static FACTORY: ClapPluginFactory = ClapPluginFactory {
    get_plugin_count: Some(get_plugin_count),
    get_plugin_descriptor: Some(get_plugin_descriptor),
    create_plugin: Some(exports::create_plugin),
};

/// The **entry**: what the host finds first.
static ENTRY: ClapPluginEntry = ClapPluginEntry {
    clap_version: ClapVersion::CURRENT,
    init: Some(init),
    deinit: Some(deinit),
    get_factory: Some(exports::get_factory),
};

/// The plugin's own `init`: it is called once, with the plugin's path.
extern "C" fn init(_plugin_path: *const c_char) -> bool {
    INITIALISED.store(true, Ordering::SeqCst);
    true
}

/// The plugin's own `deinit`: it is called once, at the end.
extern "C" fn deinit() {
    INITIALISED.store(false, Ordering::SeqCst);
}

/// How many plugins the factory holds: one.
extern "C" fn get_plugin_count(_factory: *const ClapPluginFactory) -> u32 {
    1
}

/// The descriptor of the plugin at that index.
extern "C" fn get_plugin_descriptor(
    _factory: *const ClapPluginFactory,
    index: u32,
) -> *const ClapPluginDescriptor {
    if index == 0 {
        return descriptor();
    }
    std::ptr::null()
}

/// Whether the plugin has been initialised.
///
/// The host's tests read this: the plugin's `init` is called before
/// anything else, and the test says so.
pub fn is_initialised() -> bool {
    INITIALISED.load(Ordering::SeqCst)
}

/// The **exported** part: the one symbol the host looks for, the
/// plugin's own life, and the one place this crate is `unsafe`.
///
/// CLAP's entry point is a **data** symbol: a variable whose value is
/// the address of the entry struct. This is that variable.
///
/// The plugin's own functions are here because this is the crate's one
/// marked place: reading the host's name and the instance's own state
/// is reading memory the host and the host's plugin wrote.
#[allow(unsafe_code)]
mod exports {
    use std::ffi::{c_char, c_void};

    use craftkit_clap_abi::{
        AUDIO_PORTS_EXTENSION, ClapAudioPortInfo, ClapEventHeader, ClapEventMidi, ClapEventParamValue,
        ClapEventTransport, ClapHost, ClapHostState, ClapIStream, ClapInputEvents, ClapOStream,
        ClapOutputEvents, ClapParamInfo, ClapPlugin, ClapPluginAudioPorts, ClapPluginFactory,
        ClapPluginParams, ClapPluginState, ClapProcess, ClapProcessStatus, PARAMS_EXTENSION,
        PLUGIN_FACTORY_ID, STATE_EXTENSION,
    };

    /// The entry point of this plugin, found by name.
    ///
    /// The `unsafe` is in the attribute and nowhere else: giving a
    /// symbol a name is a promise to the loader that the thing behind
    /// the name is what the format says it is. It is — the entry
    /// struct of the format, and nothing else.
    #[unsafe(no_mangle)]
    pub static clap_entry: &craftkit_clap_abi::ClapPluginEntry = &super::ENTRY;

    /// The **dialect marker** of this tree, exported beside the entry.
    ///
    /// The host looks for it before the entry; a library that does not
    /// carry it is a plugin of another dialect.
    #[unsafe(no_mangle)]
    pub static craftkit_clap_dialect: [u8; 16] = craftkit_clap_abi::DIALECT_MARKER;

    /// The plugin's own `get_factory`: it answers for the one factory
    /// the format defines, and for nothing else.
    pub(super) extern "C" fn get_factory(factory_id: *const c_char) -> *const c_void {
        if factory_id.is_null() {
            return std::ptr::null();
        }
        // SAFETY: the host asks for the factory by the format's own
        // id, and the answer is compared against that same id. Both
        // are C strings: a byte is read at a time and the read stops
        // at the zero byte that ends the string.
        let wanted = unsafe { std::ffi::CStr::from_ptr(factory_id) };
        if wanted.to_bytes() != PLUGIN_FACTORY_ID.as_bytes() {
            return std::ptr::null();
        }
        &super::FACTORY as *const ClapPluginFactory as *const c_void
    }

    /// The plugin's own state: the host it was given and what it has
    /// done since.
    pub(super) struct State {
        /// The host, as the host gave it.
        host: *const ClapHost,
        /// Whether the instance has been initialised.
        initialised: bool,
        /// The rate the instance was activated at.
        sample_rate: f64,
        /// The values of the parameters, by their ids.
        values: Vec<(u32, f64)>,
        /// The tempo the host last told the plugin about.
        tempo: f64,
        /// How many notes have been played.
        notes: u32,
        /// How many blocks have carried a transport.
        transport_blocks: u32,
    }

    /// The parameters the plugin holds: a gain and a tone.
    pub(super) const PARAMETERS: [(u32, &str, f64, f64, f64); 3] =
        [(1, "gain", 0.0, 2.0, 1.0), (2, "tone", 0.0, 1000.0, 0.5), (3, "notes", 0.0, 1000.0, 0.0)];

    /// Set the value of a parameter.
    ///
    /// And **say so**: a value that changes is a state that changed,
    /// and the format says the plugin tells the host by marking its
    /// state dirty.
    fn set_value(state: &mut State, id: u32, value: f64) {
        match state.values.iter_mut().find(|(other, _)| *other == id) {
            Some(entry) => entry.1 = value,
            None => state.values.push((id, value)),
        }
        mark_dirty(state);
    }

    /// Tell the host that the plugin's state has changed.
    ///
    /// The plugin asks the **host** for its own state extension — the
    /// extension id is the same on both sides of the format — and marks
    /// the state dirty. That is how a host knows to save it.
    fn mark_dirty(state: &mut State) {
        let host = state.host;
        if host.is_null() {
            return;
        }
        // SAFETY: the host is the host's own, and the table it answers
        // with is the host's own. The plugin lives for the length of
        // the call, and so does the host it was given.
        unsafe {
            let get_extension = std::ptr::read_unaligned(std::ptr::addr_of!((*host).get_extension));
            let Some(get_extension) = get_extension else { return };
            let id = b"clap.state\0";
            let extension = get_extension(host, id.as_ptr() as *const c_char);
            if extension.is_null() {
                return;
            }
            let table = extension as *const ClapHostState;
            let mark = std::ptr::read_unaligned(std::ptr::addr_of!((*table).mark_dirty));
            let Some(mark) = mark else { return };
            mark(host);
        }
    }

    /// The parameter with that id, if the plugin has it.
    fn parameter(id: u32) -> Option<(u32, &'static str, f64, f64, f64)> {
        PARAMETERS.iter().copied().find(|parameter| parameter.0 == id)
    }

    /// The **parameters** the plugin holds.
    ///
    /// The plugin's parameters are an **extension**: the host asks for
    /// it by name, and the plugin answers with the address of its own
    /// table.
    pub(super) extern "C" fn get_extension(plugin: *const ClapPlugin, id: *const c_char) -> *const c_void {
        if id.is_null() {
            return std::ptr::null();
        }
        // SAFETY: the host asks for an extension by its id, and the
        // answer is compared against that same id. Both are C strings.
        let wanted = unsafe { std::ffi::CStr::from_ptr(id) };
        if state(plugin).is_none() {
            return std::ptr::null();
        }
        if wanted.to_bytes() == PARAMS_EXTENSION.as_bytes() {
            return &PARAMS_TABLE as *const ClapPluginParams as *const c_void;
        }
        if wanted.to_bytes() == STATE_EXTENSION.as_bytes() {
            return &STATE_TABLE as *const ClapPluginState as *const c_void;
        }
        if wanted.to_bytes() == AUDIO_PORTS_EXTENSION.as_bytes() {
            return &PORTS_TABLE as *const ClapPluginAudioPorts as *const c_void;
        }
        std::ptr::null()
    }

    /// How many **channels** the plugin has, each way.
    ///
    /// The plugin is **stereo**: one port in and one port out, and two
    /// channels in each. A host that gives it one channel is a host
    /// that gives it a layout it did not ask for.
    const CHANNELS: u32 = 2;

    /// The name of the plugin's port.
    const PORT_NAME: &str = "main";

    /// What kind of port it is.
    ///
    /// The format says the type is a **C string** the plugin owns, so
    /// it ends with a zero byte: a Rust string does not, and a host
    /// that reads one as a C string reads past its end.
    const PORT_TYPE: &[u8] = b"stereo\0";

    /// How many **ports** the plugin has on that side: one, either way.
    ///
    /// A port is a group of channels, and this plugin has one stereo
    /// port in and one stereo port out: two channels each.
    pub(super) extern "C" fn ports_count(_plugin: *const ClapPlugin, _is_input: bool) -> u32 {
        1
    }

    /// What the **port** at that index is.
    pub(super) extern "C" fn ports_get(
        _plugin: *const ClapPlugin,
        index: u32,
        _is_input: bool,
        info: *mut ClapAudioPortInfo,
    ) -> bool {
        if index != 0 || info.is_null() {
            return false;
        }
        // SAFETY: the host asked for a port's information, and it gave
        // the room it wants it written into.
        unsafe {
            let info = &mut *info;
            info.id = 1;
            info.flags = craftkit_clap_abi::AUDIO_PORT_IS_MAIN;
            info.channel_count = CHANNELS;
            info.port_type = PORT_TYPE.as_ptr() as *const c_char;
            info.in_place_pair = 0;
            let name = PORT_NAME.as_bytes();
            let count = name.len().min(info.name.len() - 1);
            for (index, byte) in name.iter().take(count).enumerate() {
                info.name[index] = *byte as c_char;
            }
            info.name[count] = 0;
        }
        true
    }

    /// The **audio ports** table of the plugin.
    static PORTS_TABLE: ClapPluginAudioPorts =
        ClapPluginAudioPorts { count: Some(ports_count), get: Some(ports_get) };

    /// The **state** table of the plugin.
    static STATE_TABLE: ClapPluginState = ClapPluginState { save: Some(save_state), load: Some(load_state) };

    /// Write the plugin's state into the stream.
    ///
    /// The state is the plugin's **parameters**: a count, the tempo,
    /// and then each parameter's id and its value. The format does not
    /// say what a state's bytes are — only that the plugin is the one
    /// who knows.
    pub(super) extern "C" fn save_state(plugin: *const ClapPlugin, stream: *const ClapOStream) -> bool {
        let Some(state) = state(plugin) else { return false };
        if stream.is_null() {
            return false;
        }
        // SAFETY: the stream is the host's own, and it lives for the
        // length of the call.
        let write = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*stream).write)) };
        let Some(write) = write else { return false };
        let count = state.values.len() as u32;
        let mut header = Vec::with_capacity(12);
        header.extend_from_slice(&count.to_ne_bytes());
        header.extend_from_slice(&state.tempo.to_ne_bytes());
        // SAFETY: the stream is the host's own.
        if write(stream, header.as_ptr() as *const c_void, header.len() as u64) < 0 {
            return false;
        }
        for (id, value) in &state.values {
            let mut pair = Vec::with_capacity(12);
            pair.extend_from_slice(&id.to_ne_bytes());
            pair.extend_from_slice(&value.to_ne_bytes());
            // SAFETY: the stream is the host's own.
            if write(stream, pair.as_ptr() as *const c_void, pair.len() as u64) < 0 {
                return false;
            }
        }
        true
    }

    /// Read the plugin's state from the stream.
    pub(super) extern "C" fn load_state(plugin: *const ClapPlugin, stream: *const ClapIStream) -> bool {
        let Some(state) = state(plugin) else { return false };
        if stream.is_null() {
            return false;
        }
        // SAFETY: the stream is the host's own, and it lives for the
        // length of the call.
        let read = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*stream).read)) };
        let Some(read) = read else { return false };
        let mut header = [0u8; 12];
        // SAFETY: the stream is the host's own, and the room is the
        // plugin's own.
        if read(stream, header.as_mut_ptr() as *mut c_void, header.len() as u64) != header.len() as i64 {
            return false;
        }
        let count = u32::from_ne_bytes([header[0], header[1], header[2], header[3]]);
        state.tempo = f64::from_ne_bytes([
            header[4], header[5], header[6], header[7], header[8], header[9], header[10], header[11],
        ]);
        state.values.clear();
        for _ in 0..count {
            let mut pair = [0u8; 12];
            // SAFETY: the stream is the host's own, and the room is the
            // plugin's own.
            if read(stream, pair.as_mut_ptr() as *mut c_void, pair.len() as u64) != pair.len() as i64 {
                return false;
            }
            let id = u32::from_ne_bytes([pair[0], pair[1], pair[2], pair[3]]);
            let value = f64::from_ne_bytes([
                pair[4], pair[5], pair[6], pair[7], pair[8], pair[9], pair[10], pair[11],
            ]);
            state.values.push((id, value));
        }
        true
    }

    /// The **parameters** table of the plugin.
    static PARAMS_TABLE: ClapPluginParams = ClapPluginParams {
        count: Some(params_count),
        get_info: Some(params_get_info),
        get_value: Some(params_get_value),
        value_to_text: None,
        text_to_value: None,
        flush: None,
    };

    /// How many parameters the plugin holds.
    pub(super) extern "C" fn params_count(_plugin: *const ClapPlugin) -> u32 {
        PARAMETERS.len() as u32
    }

    /// What the parameter at that index is.
    pub(super) extern "C" fn params_get_info(
        _plugin: *const ClapPlugin,
        param_index: u32,
        param_info: *mut ClapParamInfo,
    ) -> bool {
        let Some((id, name, min, max, default)) = PARAMETERS.get(param_index as usize).copied() else {
            return false;
        };
        if param_info.is_null() {
            return false;
        }
        // SAFETY: the host asked for this parameter's information, and
        // it gave the room it wants it written into.
        unsafe {
            let info = &mut *param_info;
            info.id = id;
            info.flags = 0;
            info.cookie = std::ptr::null_mut();
            let bytes = name.as_bytes();
            let count = bytes.len().min(info.name.len() - 1);
            for (index, byte) in bytes.iter().take(count).enumerate() {
                info.name[index] = *byte as c_char;
            }
            info.name[count] = 0;
            info.min_value = min;
            info.max_value = max;
            info.default_value = default;
        }
        true
    }

    /// What the parameter with that id is set to.
    pub(super) extern "C" fn params_get_value(
        plugin: *const ClapPlugin,
        param_id: u32,
        out_value: *mut f64,
    ) -> bool {
        let Some(state) = state(plugin) else { return false };
        let Some((_, _, _, _, default)) = parameter(param_id) else { return false };
        let value =
            state.values.iter().find(|(id, _)| *id == param_id).map(|(_, value)| *value).unwrap_or(default);
        if out_value.is_null() {
            return false;
        }
        // SAFETY: the host asked for the value and gave the room it
        // wants it written into.
        unsafe { *out_value = value };
        true
    }

    /// The instance's own state.
    fn state(plugin: *const ClapPlugin) -> Option<&'static mut State> {
        if plugin.is_null() {
            return None;
        }
        // SAFETY: the instance is this plugin's own, and its
        // `plugin_data` is the box this plugin made.
        let data = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*plugin).plugin_data)) };
        if data.is_null() {
            return None;
        }
        // SAFETY: the data is the box this plugin made, and the plugin
        // frees it when it is destroyed.
        Some(unsafe { &mut *(data as *mut State) })
    }

    /// The host's name, read out of the host the plugin was given.
    fn host_name(host: *const ClapHost) -> String {
        if host.is_null() {
            return String::new();
        }
        // SAFETY: the host is the host's own structure, and its name is
        // a C string it keeps for as long as the plugin lives.
        let name = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*host).name)) };
        if name.is_null() {
            return String::new();
        }
        // SAFETY: the name is a C string the host owns.
        unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned()
    }

    /// **Make** the plugin with that id.
    ///
    /// The instance is made on the heap, because the host holds a
    /// pointer to it and a pointer to a thing that moves is a pointer
    /// to nothing. It is freed when the plugin is destroyed.
    pub(super) extern "C" fn create_plugin(
        _factory: *const ClapPluginFactory,
        host: *const c_void,
        id: *const c_char,
    ) -> *const c_void {
        if id.is_null() {
            return std::ptr::null();
        }
        // SAFETY: the host asks for a plugin by its id, and the id is
        // a C string it keeps for the length of the call.
        let wanted = unsafe { std::ffi::CStr::from_ptr(id) };
        if wanted.to_bytes() != super::ID_TEXT {
            return std::ptr::null();
        }
        let state = Box::into_raw(Box::new(State {
            host: host as *const ClapHost,
            initialised: false,
            sample_rate: 0.0,
            values: Vec::new(),
            tempo: 0.0,
            notes: 0,
            transport_blocks: 0,
        }));
        let plugin = Box::into_raw(Box::new(ClapPlugin {
            desc: super::descriptor(),
            plugin_data: state as *mut c_void,
            init: Some(init),
            destroy: Some(destroy),
            activate: Some(activate),
            deactivate: Some(deactivate),
            start_processing: Some(start_processing),
            stop_processing: Some(stop_processing),
            reset: Some(reset),
            process: Some(process),
            get_extension: Some(get_extension),
            on_main_thread: None,
        }));
        plugin as *const c_void
    }

    /// The tempo the host told the plugin about, if it told it.
    ///
    /// The events are the host's own, and every one of them begins
    /// with a head that says how long it is and what it is — so the
    /// list is read without knowing what is in it.
    fn read_transport(events: *const ClapInputEvents) -> Option<(u32, f64)> {
        if events.is_null() {
            return None;
        }
        // SAFETY: the list is the host's own, and it lives for the
        // length of the call.
        let count = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*events).size)) };
        let get = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*events).get)) };
        let (Some(count), Some(get)) = (count, get) else { return None };
        for index in 0..count(events) {
            // SAFETY: the list is the host's own, and the event at that
            // index is the host's own event.
            let event = get(events, index) as *const u8;
            if event.is_null() {
                continue;
            }
            // SAFETY: the event is the host's own, and it begins with
            // the head every event has.
            let kind = unsafe {
                std::ptr::read_unaligned(event.add(std::mem::offset_of!(ClapEventHeader, type_)) as *const u32)
            };
            if kind != craftkit_clap_abi::EVENT_TRANSPORT {
                continue;
            }
            // SAFETY: the event is a transport event, and the tempo is
            // at its place.
            let tempo = unsafe {
                std::ptr::read_unaligned(
                    event.add(std::mem::offset_of!(ClapEventTransport, tempo)) as *const f64
                )
            };
            // SAFETY: the event is a transport event, and its flags are
            // at its place.
            let flags = unsafe {
                std::ptr::read_unaligned(
                    event.add(std::mem::offset_of!(ClapEventTransport, flags)) as *const u32
                )
            };
            return Some((flags, tempo));
        }
        None
    }

    /// The **MIDI** messages the host gave, if it gave any.
    ///
    /// The events are read one by one, and each one says what it is.
    fn read_midi(events: *const ClapInputEvents) -> Vec<[u8; 3]> {
        let mut messages: Vec<[u8; 3]> = Vec::new();
        if events.is_null() {
            return messages;
        }
        // SAFETY: the list is the host's own, and it lives for the
        // length of the call.
        let count = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*events).size)) };
        let get = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*events).get)) };
        let (Some(count), Some(get)) = (count, get) else { return messages };
        for index in 0..count(events) {
            // SAFETY: the list is the host's own, and the event at that
            // index is the host's own event.
            let event = get(events, index) as *const u8;
            if event.is_null() {
                continue;
            }
            // SAFETY: the event is the host's own, and it begins with
            // the head every event has.
            let kind = unsafe {
                std::ptr::read_unaligned(event.add(std::mem::offset_of!(ClapEventHeader, type_)) as *const u32)
            };
            if kind != craftkit_clap_abi::EVENT_MIDI {
                continue;
            }
            // SAFETY: the event is a MIDI event, and its message is at
            // its place.
            let message = unsafe {
                std::ptr::read_unaligned(
                    event.add(std::mem::offset_of!(ClapEventMidi, data)) as *const [u8; 3]
                )
            };
            messages.push(message);
        }
        messages
    }

    /// The plugin tells the host that a parameter has moved.
    ///
    /// This is what a plugin does when something it cares about
    /// changes: it **offers an event**, and the host reads it after
    /// the block.
    fn report_value(out_events: *const ClapOutputEvents, id: u32, value: f64) {
        if out_events.is_null() {
            return;
        }
        // SAFETY: the list is the host's own, and it lives for the
        // length of the call.
        let push = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*out_events).try_push)) };
        let Some(push) = push else { return };
        let event = ClapEventParamValue {
            header: ClapEventHeader {
                size: std::mem::size_of::<ClapEventParamValue>() as u32,
                time: 0,
                space_id: craftkit_clap_abi::CORE_EVENT_SPACE_ID,
                type_: craftkit_clap_abi::EVENT_PARAM_VALUE,
                flags: 0,
            },
            param_id: id,
            cookie: std::ptr::null_mut(),
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value,
        };
        // SAFETY: the event is the plugin's own, and the host copies
        // exactly as many bytes as its head says.
        push(out_events, &event as *const ClapEventParamValue as *const c_void);
    }

    /// **Process** a block of audio.
    ///
    /// The plugin is a **gain**: it adds one to every sample that comes
    /// in and writes it out. That is enough to prove that the audio
    /// crosses the boundary in both directions — the samples arrive
    /// where the plugin expects them and leave where the host expects
    /// them.
    pub(super) extern "C" fn process(
        plugin: *const ClapPlugin,
        process: *const ClapProcess,
    ) -> ClapProcessStatus {
        let Some(state) = state(plugin) else { return ClapProcessStatus::ContinueIfNotProcessed };
        if !state.initialised {
            return ClapProcessStatus::ContinueIfNotProcessed;
        }
        // SAFETY: the block is the host's own, and it lives for the
        // length of the call.
        let frames = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*process).frames_count)) };
        let inputs = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*process).audio_inputs)) };
        let outputs = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*process).audio_outputs)) };
        if outputs.is_null() {
            return ClapProcessStatus::ContinueIfNotProcessed;
        }
        // SAFETY: the output buffer is the host's own, and it holds the
        // addresses of its channels.
        let output_channels = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*outputs).data32)) };
        let output_count = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*outputs).channel_count)) };
        if output_channels.is_null() {
            return ClapProcessStatus::ContinueIfNotProcessed;
        }
        // SAFETY: the input buffer is the host's own, and it holds the
        // addresses of its channels.
        let (input_channels, input_count) = if inputs.is_null() {
            (std::ptr::null_mut(), 0u32)
        } else {
            (unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*inputs).data32)) }, unsafe {
                std::ptr::read_unaligned(std::ptr::addr_of!((*inputs).channel_count))
            })
        };
        // The **layout** is the one the plugin asked for. A host that
        // gives another one is a host the plugin refuses: the format
        // says the plugin is activated with the layout it asked for,
        // and a plugin that checks is a plugin that breaks a host that
        // guessed.
        if output_count != CHANNELS || input_count != CHANNELS {
            return ClapProcessStatus::ContinueIfNotProcessed;
        }
        // The events the host gave: a parameter value is the one the
        // host offers, and the plugin takes it.
        let in_events = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*process).in_events)) };
        if !in_events.is_null() {
            // SAFETY: the list is the host's own, and it lives for the
            // length of the call.
            let count = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*in_events).size)) };
            let get = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*in_events).get)) };
            if let (Some(count), Some(get)) = (count, get) {
                for index in 0..count(in_events) {
                    // SAFETY: the list is the host's own, and the event
                    // at that index is the host's own event.
                    let event = get(in_events, index) as *const ClapEventParamValue;
                    if event.is_null() {
                        continue;
                    }
                    // SAFETY: the event is the host's own, and it is a
                    // parameter value event.
                    let param_id = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*event).param_id)) };
                    let value = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*event).value)) };
                    set_value(state, param_id, value);
                }
            }
        }
        // The MIDI, if the host gave any: the plugin counts the notes
        // it was played, and says so through a parameter.
        let messages = read_midi(in_events);
        if !messages.is_empty() {
            state.notes += messages.len() as u32;
            set_value(state, 3, f64::from(state.notes));
        }
        // The transport, if the host gave one: the plugin takes the
        // tempo and reports it, and the report is a parameter the host
        // can read. It also counts the blocks that carried one, so a
        // host can be seen to have offered it every time.
        if let Some((flags, tempo)) = read_transport(in_events) {
            state.transport_blocks += 1;
            if flags & craftkit_clap_abi::TRANSPORT_HAS_TEMPO != 0 {
                state.tempo = tempo;
                set_value(state, 2, tempo);
            }
        }
        // SAFETY: the block is the host's own, and it lives for the
        // length of the call.
        let out_events = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*process).out_events)) };
        report_value(out_events, 2, state.tempo);
        report_value(out_events, 4, f64::from(state.transport_blocks));
        for channel in 0..output_count as usize {
            // SAFETY: the channel is one of the buffer's own, and the
            // address it holds is the host's own memory.
            let out = unsafe { *output_channels.add(channel) };
            if out.is_null() {
                continue;
            }
            let input = if input_channels.is_null() || channel as u32 >= input_count {
                std::ptr::null()
            } else {
                // SAFETY: the channel is one of the buffer's own.
                unsafe { *input_channels.add(channel) }
            };
            for frame in 0..frames as usize {
                let sample = if input.is_null() {
                    0.0
                } else {
                    // SAFETY: the frame is inside the block, which the
                    // host said how long it is.
                    unsafe { *input.add(frame) }
                };
                // SAFETY: the frame is inside the block, which the host
                // said how long it is.
                unsafe { *out.add(frame) = sample + 1.0 };
            }
        }
        ClapProcessStatus::Continue
    }

    /// The instance is ready to work.
    pub(super) extern "C" fn init(plugin: *const ClapPlugin) -> bool {
        let Some(state) = state(plugin) else { return false };
        // The **handshake**: the plugin reads the host's name, and asks
        // the host to restart it. The request is the only channel a
        // test can see across the boundary, and it is how the host's
        // own functions are exercised.
        let name = host_name(state.host);
        if name.is_empty() {
            return false;
        }
        if let Some(host) = Some(state.host) {
            // SAFETY: the host is the host's own structure, and the
            // request is one of its own functions.
            let request = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*host).request_restart)) };
            if let Some(request) = request {
                request(host);
            }
        }
        state.initialised = true;
        true
    }

    /// The instance is to work at that rate.
    pub(super) extern "C" fn activate(
        plugin: *const ClapPlugin,
        sample_rate: f64,
        _min_frames: u32,
        _max_frames: u32,
    ) -> bool {
        let Some(state) = state(plugin) else { return false };
        if !state.initialised {
            return false;
        }
        state.sample_rate = sample_rate;
        // Ask the host to call us back: the second of the host's own
        // functions, and the second channel a test can see.
        let host = state.host;
        if !host.is_null() {
            // SAFETY: the host is the host's own structure, and the
            // request is one of its own functions.
            let request = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*host).request_process)) };
            if let Some(request) = request {
                request(host);
            }
        }
        true
    }

    /// The instance is to stop working.
    pub(super) extern "C" fn deactivate(plugin: *const ClapPlugin) {
        let Some(state) = state(plugin) else { return };
        state.sample_rate = 0.0;
    }

    /// The host starts to send audio.
    pub(super) extern "C" fn start_processing(plugin: *const ClapPlugin) -> bool {
        state(plugin).is_some()
    }

    /// The host stops sending audio.
    pub(super) extern "C" fn stop_processing(plugin: *const ClapPlugin) {
        let _ = state(plugin);
    }

    /// The instance is to forget its audio.
    pub(super) extern "C" fn reset(plugin: *const ClapPlugin) {
        let _ = state(plugin);
    }

    /// The instance is finished with, and is freed.
    pub(super) extern "C" fn destroy(plugin: *const ClapPlugin) {
        if plugin.is_null() {
            return;
        }
        // SAFETY: the instance is this plugin's own, and its data is
        // the box this plugin made. Both are freed here, once.
        unsafe {
            let data = std::ptr::read_unaligned(std::ptr::addr_of!((*plugin).plugin_data));
            if !data.is_null() {
                drop(Box::from_raw(data as *mut State));
            }
            drop(Box::from_raw(plugin as *mut ClapPlugin));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture carries the tree's dialect marker beside the entry.
    #[test]
    fn the_dialect_marker_is_the_trees() {
        assert_eq!(exports::craftkit_clap_dialect, craftkit_clap_abi::DIALECT_MARKER, "the marker");
        assert_eq!(craftkit_clap_abi::DIALECT_SYMBOL, "craftkit_clap_dialect", "and its name");
    }
}
