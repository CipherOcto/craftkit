//! `craftkit-gates` — the rules of this tree, checked by a program.
//!
//! # Why this crate exists
//!
//! The outer tree has gates of its own — `cargo xtask lists` checks the
//! deny attribute in every crate root, and `cargo xtask layers` checks
//! the layering — but **`v2/` is excluded from the outer workspace**,
//! so none of them reach in here. The rules this tree lives by were
//! therefore **rules and not gates**: they were true, and nothing said
//! so.
//!
//! This crate is the gate. It has eleven rules:
//!
//! 1. **The deny attribute is the house one.** Every crate root carries
//!    the same six lints, in the same order, so that a deny list that
//!    varies between crates is a deny list nobody can reason about.
//! 2. **The layering holds.** A crate may depend only on crates in
//!    **strictly lower** layers. The apps are exempt: they depend on
//!    everything, by design, and every real layering mistake has been
//!    made in a library.
//! 3. **A plugin is a plugin.** A plugin may not depend on an app, and
//!    may not depend on another plugin: the seam is the SDK, the macro
//!    and the libraries, and nothing else.
//! 4. **The bounds are named in the prose.** Every public bound in the
//!    tree is named in this tree's README: a bound a reader cannot look
//!    up is a bound a reader cannot check. The outer tree has the same
//!    rule for its own tree (§71).
//! 5. **A front end is thin.** It reads the engine's state and acts
//!    through the registry, and it has no second path into the design.
//! 6. **A battery is a table.** A battery declares its commands as rows of
//!    a table — one `commands! { … }` per file, one row per command — and
//!    the compiler writes the struct, the reader and the registration for
//!    every row. A battery that declares a command the other way is a
//!    battery that is half one spelling, and the half that is not a table
//!    is the half a reader cannot see at a glance. §860–§869.
//! 7. **A test does not litter.** A test that writes into the system's
//!    temporary directory and leaves it there leaves **115 000 files** and
//!    a gigabyte of disk behind after one full run of the tree's tests.
//!    The **scratch** is the way: a path that is handed back when the
//!    thread that asked for it ends. A test that names the temporary
//!    directory itself is a finding. §873.
//! 8. **The recipes say what the tree does.** A recipe names the tree's
//!    crates, and a name that has drifted is a name that sends a person
//!    to a crate that is not there: the batteries the tree has are named
//!    in the recipe that adds one, and the recipe names no battery the
//!    tree does not have.
//! 9. **Every test file is a test the tree runs.** A file under a
//!    crate's `tests/` that cargo does not compile is a file that looks
//!    like coverage and is not, and a test file that is a copy of
//!    another is a copy and not a test.
//! 10. **A picture is read within a bound.** A picture is memory: four
//!     bytes a pixel, and the pixels are read before anybody knows how
//!     big the picture is. So every file of the tree that decodes a
//!     picture states a limit of its own, and does not read a file
//!     without a bound — the length is checked before the file is read,
//!     and a file that is too big is refused before a byte of it is
//!     read.
//! 11. **The doors' protocol tests are listed and name their breaking
//!     change.** Every test file of the six doors and the two transports
//!     is listed in [`PROTOCOL_TESTS`] with the one change that would
//!     make it fail, and the listing is checked both ways: a listed test
//!     that is not in the tree is a finding, a door's test that is not
//!     listed is a finding, the listing is sorted and holds no file
//!     twice, and a test with no change named is a finding.
//!
//! # The rule that moved, and why
//!
//! There was a sixth rule here: **the numbers agree with the prose**.
//! It checked the README's number for each bound against the number in
//! the code — and it did that by **re-parsing the code's text**, which
//! meant the tree's checker and the compiler could drift apart without
//! either of them noticing. A bound written in a form the checker could
//! not read was not a failure; it was a **skip**, and a skip looks
//! exactly like a pass.
//!
//! So the code hands the value over now: the SDK publishes each of its
//! bounds, and the number the prose is checked against is the constant
//! itself, which the compiler has already tied to it. That check lives
//! where the code is — `apps/craftkit-studio/tests/bounds.rs` — and a
//! number that cannot be worked out is a **failure** there, not a skip.
//! See §850.
//!
//! # Why the gate is a function and not a script
//!
//! Because a gate that can only be run on the tree cannot be **measured**:
//! you cannot ask it whether it would catch a mistake without making
//! the mistake. [`check`] takes a root and returns what it found, so a
//! test can point it at a tree that is broken **on purpose** and say
//! that the gate catches it. That is the whole of the mutation
//! instrument, and it needs no copy of the tree and no mutation of it.
//!
//! # The layering table
//!
//! [`LAYERS`] is the table, and it is the rule: a crate that is not in
//! it is a finding, so a new crate has to be given a layer rather than
//! quietly floating.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

/// The lints, in house order.
///
/// One list, so that there is nothing to choose between.
pub const LINTS: &[&str] = &[
    "clippy::unwrap_used",
    "clippy::expect_used",
    "clippy::panic",
    "clippy::unimplemented",
    "clippy::todo",
    "clippy::unreachable",
];

/// The layering table: every crate of this workspace and its layer.
///
/// The names are the full package names, and the table is sorted by
/// layer and then by name, so that the table itself is reviewable as a
/// diff.
pub const LAYERS: &[(&str, u8)] = &[
    // L0 — the half that knows nothing about a document: the allocator
    // gate, the macro, the ABI, the build-time linker and the two
    // libraries that are arithmetic over plain numbers.
    ("craftkit-alloc", 0),
    ("craftkit-derive", 0),
    ("craftkit-ffi-abi", 0),
    // The **CLAP ABI**: the shapes a CLAP plugin is made of. It is here
    // for the same reason the other ABI is: a binary contract that two
    // sides share is data, and data belongs at the bottom.
    ("craftkit-clap-abi", 0),
    // The **VST3 ABI**: the shapes a VST3 plugin is made of. It is here
    // for the same reason the other ABI is: a binary contract that two
    // sides share is data, and data belongs at the bottom.
    ("craftkit-vst3-abi", 0),
    // The **AU ABI**: the shapes an Audio Unit is made of. It is here
    // for the same reason the other two are: a binary contract that two
    // sides share is data, and data belongs at the bottom.
    ("craftkit-au-abi", 0),
    ("craftkit-gates", 0),
    ("craftkit-link", 0),
    // The payload reader: a bounded reading of the values a document
    // carries. It knows nothing about the SDK and nothing about a
    // document: it reads a JSON value within limits.
    ("craftkit-image", 0),
    // The JPEG decoder: the family's own, and it depends on nothing.
    ("craftkit-jpeg", 0),
    // The **inflate**: DEFLATE, from RFC 1951. It is here because the
    // half is where a stream of bytes is read, and the picture reader
    // and the package reader both want it.
    ("craftkit-deflate", 0),
    // The **XML reader**: a part of a file, read as elements. It is
    // here because it depends on nothing and knows nothing.
    ("craftkit-xml", 0),
    ("craftkit-payload", 0),
    ("craftkit-sound-time", 0),
    // The line breaker: arithmetic over the widths a caller brings. It
    // knows nothing about a document, a font or the kit.
    ("craftkit-text-layout", 0),
    // The **hyphenation**: where a word may be broken. It knows nothing
    // about a document, a paragraph or the kit.
    ("craftkit-hyphen", 0),
    // The kit's own typeface: glyphs as strokes, drawn in code. It
    // knows nothing about a document, a canvas or the kit.
    ("craftkit-font", 0),
    // The **WAV reader**: the samples of a sound, from the file. It
    // knows nothing about a document, a canvas or the kit.
    ("craftkit-wav", 0),
    // The **mixer**: the samples of many tracks, summed into one. It
    // knows nothing about a document, a canvas or the kit.
    ("craftkit-audio", 0),
    // The **MIDI library**: the notes, the controllers and the
    // Standard MIDI File. It knows nothing about a document, a canvas
    // or the kit.
    ("craftkit-midi", 0),
    // The kit's own **audio plugins**: a catalogue of small programs
    // that change a signal. It knows nothing about a document, a canvas
    // or the kit.
    ("craftkit-plugins", 0),
    // The **scratch**: the file or the directory a test works in, taken
    // back when the thread that asked for it ends. It knows nothing
    // about a document, a canvas or the kit, and nothing that ships
    // links it.
    ("craftkit-scratch", 0),
    // The **PDF writer**: a file written as a PDF. It knows nothing
    // about a document, a canvas or the kit — it draws pages and
    // gives back bytes.
    ("craftkit-pdf-writer", 0),
    // The **Lottie library**: a file read and written as an animation.
    // It knows nothing about a document, a canvas or the kit — it reads
    // a format and writes it back. §1321.
    ("craftkit-lottie", 0),
    // The **MP4 container**: a movie of uncompressed frames, written
    // and read back. It knows nothing about a document, a canvas or the
    // kit — it carries frames and does not encode them. §1350.
    ("craftkit-video", 0),
    // The **TIFF container**: a picture file, read and written. It knows
    // nothing about a document, a canvas or the kit — it reads a format
    // and writes it back. §1254.
    ("craftkit-tiff", 0),
    // The **WebP container**: a picture file, read and written. It knows
    // nothing about a document, a canvas or the kit — it reads a format
    // and writes it back. §1255.
    ("craftkit-webp", 0),
    // The **metafile** container: the neutral vector picture, and the
    // two containers that fill it. It knows nothing about a document, a
    // canvas or the kit.
    ("craftkit-metafile", 0),
    // The **atomic replacement** of a file: a stage file and a rename.
    // It knows nothing about a document, a canvas or the kit.
    ("craftkit-atomic", 0),
    // The **audio codecs** that are arithmetic over bytes: the QOA codec
    // and the ADPCM family. It knows nothing about a document, a
    // container or the kit — it reads a stream and gives back samples.
    // §1357.
    ("craftkit-codec", 0),
    // The **colour spaces**, and the **ICC profiles** that say which
    // space a device is in. It knows nothing about a document, a canvas
    // or the kit — it is arithmetic over the numbers of a colour.
    // §1358.
    ("craftkit-cms", 0),
    // The **settings file**: the facts a program remembers. It is above
    // the atomic replacement, whose work its own save does.
    ("craftkit-settings", 1),
    // The **layered image format**: the stack of layers and the flat
    // picture of a drawing. It is above the inflate, whose zip stream it
    // reads, and it knows nothing about a document or a canvas. §1355.
    ("craftkit-psd", 1),
    // The **camera raw** containers: the mosaic of a sensor, and the
    // levels that say how to read it. It is above the TIFF reader,
    // whose containers most of the raw files are, and it knows nothing
    // about a document or a canvas. §1356.
    ("craftkit-raw", 1),
    // L1 — the door: opening a shared library and calling the table in
    // it. One `unsafe` block, and it is named.
    ("craftkit-ffi", 1),
    // The **CLAP host**: the same door, in another format's language.
    // A CLAP plugin's entry is a **data** symbol, so this door reads a
    // pointer where the other one calls a function. One `unsafe`
    // module, and it is named.
    ("craftkit-clap", 1),
    // A **reference CLAP plugin**: a shared library that exports the
    // entry the host looks for. It is a fixture, and it is here because
    // a host that has never opened a real plugin has not been tested.
    ("craftkit-clap-fixture", 1),
    // The **VST3 host**: the same door, in another format's language.
    // A VST3 plugin's entry is a **function**, so this door calls one
    // where the other one reads a pointer. One `unsafe` module, and it
    // is named.
    ("craftkit-vst3", 1),
    // A **reference VST3 plugin**: a shared library that exports the
    // entry the host looks for. It is a fixture, and it is here
    // because a host that has never opened a real plugin has not been
    // tested.
    ("craftkit-vst3-fixture", 1),
    // The **AU host**: the same door, in another format's language. An
    // AU exports **functions** and the platform's component manager
    // makes the instances, so this door reaches the tree's own door for
    // that one thing. One `unsafe` module, and it is named.
    ("craftkit-au", 1),
    // A **reference AU**: a shared library that exports the symbols the
    // host looks for. It is a fixture, and it is here because a host
    // that has never opened a real unit has not been tested.
    ("craftkit-au-fixture", 1),
    // The **PNG reader**: RFC 2083, and the pixels of a picture come
    // out of a zlib stream — which is the inflate, one layer down.
    ("craftkit-png", 1),
    // The **package reader**: a ZIP archive, and a part of it is a
    // compressed stream — which is the inflate, one layer down.
    ("craftkit-zip", 1),
    // L2 — the whole surface a plugin needs: the registry, the session,
    // the document and the format.
    ("craftkit-sdk", 2),
    // The **workbook reader**: an XLSX file, read as a workbook. It is
    // here and not at L1 because a workbook is a **package** — which is
    // one layer down — and the package is a reader of its own.
    ("craftkit-xlsx", 2),
    // The **word-processing document**: a DOCX file read and written,
    // and the office formats beside it. It is here and not at L1 for
    // the same reason: a document is a **package**, and the package is
    // a reader of its own.
    ("craftkit-word", 2),
    // The **OpenDocument workbook**: the office spreadsheet, read as a
    // workbook. It is here and not at L1 for the same reason: a
    // document is a **package**, and the package is a reader of its
    // own.
    ("craftkit-ods", 2),
    // The **foreign design containers**: another tool's own design file,
    // read into one neutral model. It is here and not at L1 for the
    // same reason: a design container is a **package**, and the package
    // is a reader of its own. §1359.
    ("craftkit-foreign", 2),
    // The **mesh model**: the neutral model of a shape, and the readers
    // that fill it. It is here and not at L1 because a container of a
    // shape may be a **package** — the 3MF file is a ZIP archive — and
    // the package is a reader of its own. §1362.
    ("craftkit-mesh", 2),
    // L3 — the things that sit above the SDK and are not plugins: the
    // MCP server, the control channel, and the vector geometry library,
    // which speaks the SDK's own types.
    ("craftkit-control", 3),
    ("craftkit-mcp", 3),
    // The **a2ui layer**: the protocol's types, the data model, the
    // bindings and the box layout. It is here and not at L4 because it
    // is a **library** and not a plugin — and a plugin may not depend
    // on another plugin, so a layout in a plugin could never be shared.
    ("craftkit-a2ui", 3),
    // The **widgets**: what the tree's own front ends draw, drawn once,
    // in code. It is here and not at L0 because a widget speaks the
    // kit's own types — the colours and the boxes it is made of. §1360.
    ("craftkit-ui", 3),
    // The numeric library is here and not at L0 because a **length** can
    // be a command's parameter, and that means implementing the kit's
    // own `ParamKind` — which is speaking the SDK's types. §56.
    ("craftkit-numeric", 3),
    // The rasteriser: the canvas the picture is drawn on. It is here and
    // not at L0 because it speaks the SDK's own types — the canvas
    // trait, the document's nodes and the camera.
    ("craftkit-raster", 3),
    ("craftkit-vector-geom", 3),
    // L4 — the batteries: the plugins, each one a document model of its
    // own. A plugin may not depend on another plugin, and that is a
    // rule and not a hope.
    ("craftkit-plugin-art", 4),
    ("craftkit-plugin-au", 4),
    ("craftkit-plugin-cad", 4),
    ("craftkit-plugin-clap", 4),
    ("craftkit-plugin-film", 4),
    ("craftkit-plugin-fx", 4),
    ("craftkit-plugin-grid", 4),
    // The **maths engine**: the source of an equation, laid out. It is
    // a battery like the rest: it holds a layer and a command, and the
    // batteries that use it ask it through the session.
    ("craftkit-plugin-maths", 4),
    ("craftkit-plugin-hello", 4),
    ("craftkit-plugin-image", 4),
    ("craftkit-plugin-layout", 4),
    ("craftkit-plugin-numeric", 4),
    ("craftkit-plugin-pdf", 4),
    ("craftkit-plugin-prose", 4),
    ("craftkit-plugin-shapes", 4),
    ("craftkit-plugin-text", 4),
    ("craftkit-plugin-shared", 4),
    // The **solid battery**: a feature list and a body rebuilt from it. It
    // is a battery like the rest: a node kind, a feature list and the
    // commands that keep it.
    ("craftkit-plugin-solid", 4),
    ("craftkit-plugin-sound", 4),
    ("craftkit-plugin-vector", 4),
    ("craftkit-plugin-vst3", 4),
    // The **a2ui plugin**: the eleven components and the five commands a
    // surface is made of. It is a plugin and not one of the nine
    // batteries.
    ("craftkit-plugin-a2ui", 4),
    // L5 — the applications. They depend on everything, and the layering
    // rule does not apply to them.
    ("craftkit-a2ui-server", 5),
    ("craftkit-bridge", 5),
    ("craftkit-hello-server", 5),
    ("craftkit-mcp-server", 5),
    ("craftkit-repl", 5),
    ("craftkit-studio", 5),
    // The **parity harness**: one program that drives the doors and
    // compares their answers. It is an application, because it asks
    // questions of other applications.
    ("craftkit-parity", 5),
    // The **window**: a front end over the same registry. It is an
    // application, and the gate holds it thin.
    ("craftkit-window", 5),
    // The **browser door**: the kit in a page. It is an application,
    // and it is the one application whose whole job is to be a
    // browser.
    ("craftkit-wasm", 5),
];

/// The prefix a plugin's name carries.
const PLUGIN_PREFIX: &str = "craftkit-plugin-";

/// The crates that are **front ends**: a program a person — or an agent —
/// looks at.
///
/// A front end reads the engine's state and acts through the registry,
/// and the rule is that it has no second path into the design.
///
/// These are the **doors** of the tree, and there are six:
///
/// | door | who looks at it |
/// |---|---|
/// | `craftkit-repl` — the terminal door | a person |
/// | `craftkit-window` — the window | a person |
/// | `craftkit-wasm` — the browser door | a person |
/// | `craftkit-mcp-server` — the agent door | an agent |
/// | `craftkit-bridge` — the bridge | an agent |
/// | `craftkit-a2ui-server` — the a2ui door | an agent |
///
/// The **transports** are not doors: `craftkit-mcp` and `craftkit-control`
/// are the libraries two of the doors speak over, and a transport has no
/// session of its own to keep thin.
pub const FRONT_ENDS: &[&str] = &[
    "craftkit-a2ui-server",
    "craftkit-bridge",
    "craftkit-mcp-server",
    "craftkit-repl",
    "craftkit-wasm",
    "craftkit-window",
];

/// The names a front end may **not** use.
///
/// - `document_mut` is the document's mutating door: a front end that
///   opens it is a front end that writes the document itself;
/// - `evaluators` is the evaluator's own registry: a front end that
///   reaches it is a front end that evaluates the document itself;
/// - `Plan` and `PlanItem` are the plan's own types: a front end that
///   holds one is a front end that keeps a value the evaluator
///   computed;
/// - `undo` and `redo` are the history's own doors: a front end that
///   opens one is a front end that changes the design without a
///   command, and **everything** is a command;
/// - `evaluate` is the evaluator's own door: the plan is a **command**
///   (`doc.plan`), and a front end that asks the session for the plan
///   itself has a second path to the same answer.
///
/// The plan itself is not forbidden: the command hands it out, and a
/// front end may read it. What it may not do is **keep** it.
///
/// The names are read from the **code** and not from the comments and
/// the strings: a name in a comment is not a call, and a name in a
/// string is not a call either.
pub const FRONT_END_FORBIDDEN: &[&str] =
    &["document_mut", "evaluators", "evaluate", "Plan", "PlanItem", "undo", "redo"];

/// The front-end **files** of a crate that is not a front end all through.
///
/// The **studio** is a host: its library holds the commands the studio
/// itself defines, and a command's body is allowed to open the document
/// — that is what a command is. Its **entry point** is a front end all
/// the same: it is the part a person looks at, and it reads the kit's
/// state and acts through the registry like any other.
///
/// So the rule is not the crate's but the **file's**, and this says
/// which file is the front end of a host. A crate that is a front end
/// all through needs no entry here: [`FRONT_ENDS`] is the whole of it.
pub const FRONT_END_FILES: &[(&str, &str)] = &[("craftkit-studio", "src/main.rs")];

/// The **batteries**: the crates whose commands are declared as a table.
///
/// A battery is a family of commands, and the tree writes a family as a
/// **table** — one `commands! { … }` per file, one row per command, and the
/// compiler writes the struct, the reader and the registration for every
/// row (§858, §860–§869).
///
/// These are the nine the README counts. The other plugins — the picture,
/// the shape, the typed value, the CLAP and the VST3 door — are **plugins**,
/// and a plugin's own commands are a struct with `#[derive(Command)]`.
pub const BATTERIES: &[&str] = &[
    "craftkit-plugin-grid",
    "craftkit-plugin-prose",
    "craftkit-plugin-pdf",
    "craftkit-plugin-film",
    "craftkit-plugin-layout",
    "craftkit-plugin-cad",
    "craftkit-plugin-fx",
    "craftkit-plugin-sound",
    "craftkit-plugin-vector",
];

/// The crates whose tests are the doors' **protocol tests**: the six doors
/// and the two transports they speak over.
///
/// A door's tests are its protocol tests — what it answers, and what it
/// refuses, at the boundary a caller looks at. The transports
/// (`craftkit-control` and `craftkit-mcp`) are not doors, because they keep
/// no session of their own, and their tests are the protocol tests of the
/// doors that speak over them.
pub const DOOR_CRATES: &[&str] = &[
    "craftkit-a2ui-server",
    "craftkit-bridge",
    "craftkit-control",
    "craftkit-mcp",
    "craftkit-mcp-server",
    "craftkit-repl",
    "craftkit-wasm",
    "craftkit-window",
];

/// One protocol test of a door: the test file, and the one change that
/// would break it.
///
/// The upstream's conformance corpus carries, per fixture, the one-line
/// change that must make it fail, because a fixture that cannot fail is
/// worse than no fixture. The tree is Rust only, so the fixture is a test
/// file and the name lives here, in the listing the gate reads.
#[derive(Debug, Clone, Copy)]
pub struct ProtocolTest {
    /// The test file, relative to the root of the tree.
    pub file: &'static str,
    /// The one change that would make the test fail.
    pub breaks: &'static str,
}

/// The doors' protocol tests, sorted by file: each test file with the one
/// change that would break it.
///
/// **Checked both ways** by rule 11: a listed file that is not in the tree
/// is a finding, and a door's test file that is not listed is a finding.
/// The person who adds a row makes the change named beside it and watches
/// the test go red — the gate holds the name to be there, and the red test
/// is the human check the upstream asks for.
pub const PROTOCOL_TESTS: &[ProtocolTest] = &[
    ProtocolTest {
        file: "apps/craftkit-a2ui-server/tests/door.rs",
        breaks: "the door answers a call that names another protocol version instead of refusing it",
    },
    ProtocolTest {
        file: "apps/craftkit-a2ui-server/tests/names.rs",
        breaks: "the door renames a name that breaks the identifier rules instead of refusing it by name",
    },
    ProtocolTest {
        file: "apps/craftkit-a2ui-server/tests/protocol.rs",
        breaks: "a call the door refuses is followed by a rendererFunctionResponse carrying its functionCallId",
    },
    ProtocolTest {
        file: "apps/craftkit-a2ui-server/tests/render.rs",
        breaks: "a click on a component edits the document directly instead of running its command",
    },
    ProtocolTest {
        file: "apps/craftkit-a2ui-server/tests/stream.rs",
        breaks: "an over-long request line is answered on the stream instead of refused",
    },
    ProtocolTest {
        file: "apps/craftkit-bridge/tests/bridge.rs",
        breaks: "the bridge runs a command its tool list pruned away",
    },
    ProtocolTest {
        file: "apps/craftkit-mcp-server/tests/protocol.rs",
        breaks: "a notification from the client is answered instead of left unanswered",
    },
    ProtocolTest {
        file: "apps/craftkit-mcp-server/tests/registry.rs",
        breaks: "a battery stops being linked into the MCP server, so its commands are not counted",
    },
    ProtocolTest {
        file: "apps/craftkit-repl/tests/repl.rs",
        breaks: "an unknown command at the prompt is ignored instead of refused",
    },
    ProtocolTest {
        file: "apps/craftkit-wasm/tests/door.rs",
        breaks: "a command longer than the door's bound is read instead of refused",
    },
    ProtocolTest {
        file: "apps/craftkit-window/tests/pointer.rs",
        breaks: "a drag on a resize handle moves the node instead of resizing it",
    },
    ProtocolTest {
        file: "apps/craftkit-window/tests/window.rs",
        breaks: "the window changes the document itself instead of running a command through the registry",
    },
    ProtocolTest {
        file: "crates/craftkit-control/tests/channel.rs",
        breaks: "a first request that names no protocol version is answered instead of refused",
    },
    ProtocolTest {
        file: "crates/craftkit-mcp/tests/limits.rs",
        breaks: "a line over MAX_MCP_LINE is answered instead of refused by name",
    },
    ProtocolTest {
        file: "crates/craftkit-mcp/tests/prompts.rs",
        breaks: "a prompt argument is not put into the prompt's message",
    },
    ProtocolTest {
        file: "crates/craftkit-mcp/tests/resources.rs",
        breaks: "a resource read changes the document, or a URI that names nothing is answered empty",
    },
    ProtocolTest {
        file: "crates/craftkit-mcp/tests/tools.rs",
        breaks: "a tool's schema stops being the JSON Schema the SDK builds for the command",
    },
];

/// What the gate found.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// Which rule was broken.
    pub rule: &'static str,
    /// Which crate it was broken in.
    pub crate_: String,
    /// What is wrong, in one line.
    pub message: String,
}

/// The deny attribute, in the form the formatter leaves it.
pub const DENY: &str = concat!(
    "#![deny(\n",
    "    clippy::unwrap_used,\n",
    "    clippy::expect_used,\n",
    "    clippy::panic,\n",
    "    clippy::unimplemented,\n",
    "    clippy::todo,\n",
    "    clippy::unreachable\n",
    ")]"
);

/// The deny attribute as it is compared: no whitespace, lower case, and
/// no `clippy::`.
///
/// The formatting of the attribute is the formatter's business and not
/// the gate's: one line and six lines are the same six lints.
pub fn normalise(body: &str) -> Option<String> {
    let start = body.find("#![deny(")?;
    let rest = &body[start + "#![deny(".len()..];
    let end = rest.find(")]")?;
    Some(strip(&rest[..end]))
}

/// The house list in the same form [`normalise`] gives.
pub fn canonical() -> String {
    let inner = DENY.strip_prefix("#![deny(").and_then(|rest| rest.strip_suffix(")]")).unwrap_or(DENY);
    strip(inner)
}

/// Strip what the comparison does not care about.
fn strip(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase().replace("clippy::", "")
}

/// A crate of the tree.
#[derive(Debug, Clone)]
struct Crate {
    /// Its package name.
    name: String,
    /// Where it lives.
    dir: PathBuf,
    /// Whether it is an application.
    app: bool,
    /// The crates it depends on, and the ones it only needs for its
    /// tests.
    ///
    /// The two are apart because a **dev** dependency is a testing
    /// arrangement: nothing that ships links it. The door's loader tests
    /// need a shared library to open, and that library is a plugin — and
    /// that is the right way round, because the plugin is not part of
    /// anything that ships.
    depends: Vec<String>,
    dev_depends: Vec<String>,
}

impl Crate {
    /// Its layer, if the table has it.
    fn layer(&self) -> Option<u8> {
        LAYERS.iter().find(|(name, _)| *name == self.name).map(|(_, layer)| *layer)
    }

    /// Its root: the library, or the binary when there is no library.
    fn root(&self) -> Option<PathBuf> {
        let lib = self.dir.join("src").join("lib.rs");
        if lib.exists() {
            return Some(lib);
        }
        let main = self.dir.join("src").join("main.rs");
        if main.exists() {
            return Some(main);
        }
        None
    }
}

/// Check the tree at `root`, and say what is wrong with it.
pub fn check(root: &Path) -> Vec<Finding> {
    let mut findings = Vec::new();
    let crates = crates(root);

    for crate_ in &crates {
        // Rule 1: the deny attribute is the house one.
        match crate_.root() {
            None => findings.push(Finding {
                rule: "deny",
                crate_: crate_.name.clone(),
                message: "the crate has no root: there is no `src/lib.rs` and no `src/main.rs`".to_string(),
            }),
            Some(path) => {
                let code = std::fs::read_to_string(&path).unwrap_or_default();
                match normalise(&code) {
                    None => findings.push(Finding {
                        rule: "deny",
                        crate_: crate_.name.clone(),
                        message: format!("`{}` has no deny attribute", path.display()),
                    }),
                    Some(found) if found == canonical() => {}
                    Some(found) => findings.push(Finding {
                        rule: "deny",
                        crate_: crate_.name.clone(),
                        message: format!("`{}` does not carry the house lints: {found}", path.display()),
                    }),
                }
            }
        }

        // The layer of a crate that is not in the table.
        if crate_.layer().is_none() {
            findings.push(Finding {
                rule: "layering",
                crate_: crate_.name.clone(),
                message: "the crate is not in the layering table".to_string(),
            });
        }
    }

    for crate_ in &crates {
        let Some(layer) = crate_.layer() else { continue };
        // A **dev** dependency is a testing arrangement and does not
        // ship, so the layering and the plugin rule do not apply to it.
        for dependency in crate_.depends.iter().chain(crate_.dev_depends.iter()) {
            let is_dev = crate_.dev_depends.contains(dependency);
            if is_dev {
                continue;
            }
            let Some(dependency_layer) = LAYERS.iter().find(|(name, _)| name == dependency).map(|(_, l)| *l)
            else {
                findings.push(Finding {
                    rule: "layering",
                    crate_: crate_.name.clone(),
                    message: format!("the dependency `{dependency}` is not in the layering table"),
                });
                continue;
            };
            // Rule 2: the layering holds. The apps are exempt.
            if !crate_.app && dependency_layer >= layer {
                findings.push(Finding {
                    rule: "layering",
                    crate_: crate_.name.clone(),
                    message: format!(
                        "depends on `{dependency}`, which is L{dependency_layer} and not lower than L{layer}"
                    ),
                });
            }
            // Rule 3: a plugin is a plugin.
            if crate_.name.starts_with(PLUGIN_PREFIX) {
                if dependency.starts_with(PLUGIN_PREFIX) {
                    findings.push(Finding {
                        rule: "plugin",
                        crate_: crate_.name.clone(),
                        message: format!("depends on the plugin `{dependency}`"),
                    });
                }
                if is_app(dependency) {
                    findings.push(Finding {
                        rule: "plugin",
                        crate_: crate_.name.clone(),
                        message: format!("depends on the application `{dependency}`"),
                    });
                }
            }
        }
    }

    // Rule 4: the bounds are named in the prose.
    bounds_named_in_the_prose(root, &mut findings);

    // Rule 5: a front end is thin.
    front_ends_are_thin(root, &mut findings);

    // Rule 6: a battery is a table.
    batteries_are_tables(root, &mut findings);

    // Rule 7: a test does not litter.
    tests_do_not_litter(root, &mut findings);

    // Rule 8: the recipes say what the tree does.
    recipes_name_the_batteries(root, &mut findings);

    // Rule 9: every test file is a test the tree runs.
    every_test_file_is_a_test(root, &mut findings);

    // Rule 10: a picture is read within a bound.
    pictures_are_read_within_a_bound(root, &mut findings);

    // Rule 11: the doors' protocol tests are listed and name their
    // breaking change.
    protocol_tests_are_listed(root, &mut findings);

    findings
}

/// Rule 11: **the doors' protocol tests are listed and name their
/// breaking change**.
fn protocol_tests_are_listed(root: &Path, findings: &mut Vec<Finding>) {
    findings.extend(protocol_test_findings(root, PROTOCOL_TESTS));
}

/// The findings of rule 11 for a listing.
///
/// Public so that a test can hand it a listing that is unsorted, names a
/// file that is not in the tree, or leaves a door's test out, and watch the
/// rule bite.
pub fn protocol_test_findings(root: &Path, listing: &[ProtocolTest]) -> Vec<Finding> {
    let mut findings = Vec::new();
    // The doors and transports this root holds. A tree that holds no door
    // at all is a fragment (a test's own tree), and the listing is about
    // the doors and not about the fragment; a tree that holds one is
    // checked in both directions.
    let doors: Vec<(String, PathBuf)> =
        test_crates(root).into_iter().filter(|(name, _)| DOOR_CRATES.contains(&name.as_str())).collect();
    let mut previous: Option<&str> = None;
    for entry in listing {
        if entry.breaks.trim().is_empty() {
            findings.push(Finding {
                rule: "protocol-test",
                crate_: "craftkit-gates".to_string(),
                message: format!("the protocol test `{}` names no change that would break it", entry.file),
            });
        }
        match previous {
            Some(previous) if previous == entry.file => findings.push(Finding {
                rule: "protocol-test",
                crate_: "craftkit-gates".to_string(),
                message: format!("the protocol test `{}` is listed twice", entry.file),
            }),
            Some(previous) if previous > entry.file => findings.push(Finding {
                rule: "protocol-test",
                crate_: "craftkit-gates".to_string(),
                message: format!(
                    "the protocol tests are not listed in sorted order: `{}` comes after `{previous}`",
                    entry.file
                ),
            }),
            _ => {}
        }
        previous = Some(entry.file);
        if !doors.is_empty() && !root.join(entry.file).is_file() {
            findings.push(Finding {
                rule: "protocol-test",
                crate_: "craftkit-gates".to_string(),
                message: format!("the listed protocol test `{}` is not in the tree", entry.file),
            });
        }
    }
    for (name, dir) in doors {
        let Ok(entries) = std::fs::read_dir(dir.join("tests")) else { continue };
        let mut files: Vec<String> = Vec::new();
        for entry in entries.filter_map(|entry| entry.ok()) {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
                continue;
            }
            let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            files.push(relative);
        }
        files.sort();
        for file in files {
            if !listing.iter().any(|entry| entry.file == file) {
                findings.push(Finding {
                    rule: "protocol-test",
                    crate_: name.clone(),
                    message: format!(
                        "the door's protocol test `{file}` is not listed in PROTOCOL_TESTS: a test that is not listed names no change that would break it"
                    ),
                });
            }
        }
    }
    findings
}

/// Rule 9: **every test file is a test the tree runs**.
///
/// A file that looks like a test and is not one is a lie about coverage:
/// a reader counts the test files and believes the count. There are two
/// ways that happens, and both are visible in the tree as text.
///
/// - **A file in a directory under `tests/`.** Cargo compiles the files
///   that are **directly** under a crate's `tests/`, and the `main.rs` of
///   a directory that is directly under it. A file in
///   `tests/somewhere/else/thing.rs` is a file the tree never runs, and
///   it is a file nobody notices.
/// - **A copy of a test.** Two test files with the same bytes are one
///   test and one copy — and the copy is either run twice, for nothing,
///   or not at all.
/// - **An empty test file.** A file that holds only whitespace carries
///   no test, so it is not a test — and a reader who counts test files
///   counts it.
/// - **A file with text and no test.** A file that holds a comment, a
///   helper or prose and no test attribute carries no test either; the
///   rule reads the text and looks for a test attribute, so a file that
///   is not a test is a finding whatever else it holds.
///
/// The rule knows the two ways cargo compiles a file of its own accord:
/// the `main.rs` of a directory under `tests/`, and a `[[test]]` a
/// manifest declares with a `path`. A file that is one of those is a
/// test, and the rule leaves it alone.
///
/// The rule is about the **tests directory**, and not about the source:
/// a module under `src/` that is not used is the compiler's business,
/// and it says so.
fn every_test_file_is_a_test(root: &Path, findings: &mut Vec<Finding>) {
    // Every test file the tree has, and the bytes it holds.
    let mut seen: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for (name, dir) in test_crates(root) {
        // The targets the manifest declares: a manifest may name a test
        // of its own, and that file is a test wherever it is.
        let declared = declared_test_targets(&dir);
        let tests = dir.join("tests");
        let Ok(entries) = std::fs::read_dir(&tests) else { continue };
        for entry in entries.filter_map(|entry| entry.ok()) {
            let path = entry.path();
            // A directory under `tests/`: cargo compiles its `main.rs`
            // and nothing else.
            if path.is_dir() {
                let mut files = Vec::new();
                test_files_under(&path, 0, &mut files);
                for (file, is_target) in files {
                    // The manifest's paths are canonical, so this one is
                    // too: `./tests/x.rs` and `tests/x.rs` are one file.
                    let canonical = file.canonicalize().unwrap_or_else(|_| file.clone());
                    if is_target || declared.contains(&canonical) {
                        continue;
                    }
                    findings.push(Finding {
                        rule: "test-file",
                        crate_: name.clone(),
                        message: format!(
                            "{} is a test file the tree never runs: cargo compiles the files that \
                             are directly under `tests/`, and the `main.rs` of a directory that \
                             is directly under it, and nothing else",
                            file.display()
                        ),
                    });
                }
                continue;
            }
            if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            // A file that holds only whitespace carries no test, and a
            // test file with no test is a lie about coverage.
            if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
                findings.push(Finding {
                    rule: "test-file",
                    crate_: name.clone(),
                    message: format!(
                        "{} is an empty test file: a file with no test is not a test",
                        path.display()
                    ),
                });
                continue;
            }
            // And a file that holds other text and no test attribute
            // carries no test either: the rule reads the text and not
            // the program, and it looks for the attribute the tree's
            // tests are written with.
            if !carries_a_test(&String::from_utf8_lossy(&bytes)) {
                findings.push(Finding {
                    rule: "test-file",
                    crate_: name.clone(),
                    message: format!(
                        "{} is a test file with no test: a file with no test is not a test",
                        path.display()
                    ),
                });
                continue;
            }
            if let Some((first, _)) = seen.iter().find(|(_, other)| other == &bytes) {
                findings.push(Finding {
                    rule: "test-file",
                    crate_: name.clone(),
                    message: format!(
                        "{} is a copy of {}: one test and one copy, and a copy is not a test",
                        path.display(),
                        first.display()
                    ),
                });
                continue;
            }
            seen.push((path.clone(), bytes));
        }
    }
}

/// Whether a test file carries a **test attribute**: `#[test]`, or an
/// attribute whose path ends in `::test` (a runtime's own test attribute).
///
/// The rule reads text and not a program, so it looks for the attribute
/// the tree's tests are written with; a test generated by a macro the
/// file never names is not seen.
fn carries_a_test(text: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.find("#[") {
        let after = &rest[at + 2..];
        let Some(end) = after.find(']') else { return false };
        let inside = &after[..end];
        let path = inside.split(['(', '=']).next().unwrap_or("").trim();
        if path == "test" || path.ends_with("::test") {
            return true;
        }
        rest = &after[end + 1..];
    }
    false
}

/// The **decoders of a picture**: the calls that turn a picture's bytes
/// into a picture's pixels.
///
/// A decoder is the tree's own — the PNG reader and the JPEG decoder —
/// and each of them takes a limit: a decoder's default limit is a limit
/// on **one call**, and a picture is memory before anybody knows how big
/// it is.
const PICTURE_DECODERS: &[&str] =
    &["craftkit_png::read(", "craftkit_png::inflate_bytes(", "craftkit_jpeg::decode("];

/// The **limits** a decoder is given: the fields of the tree's own
/// limit types.
///
/// A decoder that is given no limit of its own is a decoder that is
/// given the default one, and the default one is a number written for
/// the library and not for the program.
const PICTURE_LIMITS: &[&str] = &["max_output", "max_pixels", "max_alloc"];

/// Whether the code **states a limit** of its own.
///
/// A limit is stated when the field is **given a value**: `limits.max_output
/// = 1024` and `Limits { max_output: 1024 }` are the same statement, and
/// a field that is only read is not a statement.
fn states_a_limit(code: &str) -> bool {
    PICTURE_LIMITS.iter().any(|limit| {
        let mut rest = code;
        while let Some(at) = rest.find(limit) {
            let after = rest[at + limit.len()..].trim_start();
            if after.starts_with('=') || after.starts_with(':') {
                return true;
            }
            rest = &rest[at + limit.len()..];
        }
        false
    })
}

/// Rule 10: **a picture is read within a bound**.
///
/// A picture is **memory**: four bytes a pixel, and the pixels are read
/// before anybody knows how big the picture is. A file that says it is a
/// hundred thousand by a hundred thousand pixels is a bomb, and a
/// program that reads it takes the machine's memory first and says so
/// afterwards.
///
/// The tree's rule is the one every other reader of a file from outside
/// already keeps: **the length is checked before the file is read**, and
/// the decoder is given a limit of the program's own. So this rule says
/// two things about every file of the tree that decodes a picture:
///
/// - it **states a limit** of its own — a decoder called with no limit
///   is a decoder called with the library's default, and the library's
///   default is not the program's promise;
/// - it does not **read a file without a bound** — an unbounded read is
///   a read that takes the file's whole size, whatever the file says it
///   is.
///
/// The rule reads the **code**: a name in a comment is not a call, and a
/// name in a string is not a call either.
fn pictures_are_read_within_a_bound(root: &Path, findings: &mut Vec<Finding>) {
    for crate_ in crates(root) {
        for file in rust_files(&crate_.dir) {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let code = code_only(&text);
            if !PICTURE_DECODERS.iter().any(|decoder| code.contains(decoder)) {
                continue;
            }
            if !states_a_limit(&code) {
                findings.push(Finding {
                    rule: "picture",
                    crate_: crate_.name.clone(),
                    message: format!(
                        "{} decodes a picture and states no limit of its own: a decoder's default \
                         limit is a limit on one call, and a picture is memory before anybody knows \
                         how big it is",
                        file.display()
                    ),
                });
            }
            if code.contains("std::fs::read(") {
                findings.push(Finding {
                    rule: "picture",
                    crate_: crate_.name.clone(),
                    message: format!(
                        "{} reads a file without a bound: the length is checked before the file \
                         is read, and a file that is too big is refused before a byte of it is read",
                        file.display()
                    ),
                });
            }
        }
    }
}

/// The crates whose **tests** the rule reads.
///
/// The tree's crates are under `crates/` and `apps/`, and the **xtask**
/// is the one that is not — it is the gate's own tool, and it has tests
/// of its own, and a rule that read the tree and not the xtask would be
/// a rule with a hole in it.
fn test_crates(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> =
        crates(root).into_iter().map(|crate_| (crate_.name, crate_.dir)).collect();
    let xtask = root.join("xtask");
    if xtask.join("Cargo.toml").exists() {
        let name = std::fs::read_to_string(xtask.join("Cargo.toml"))
            .ok()
            .and_then(|manifest| package_name(&manifest))
            .unwrap_or_else(|| "xtask".to_string());
        out.push((name, xtask));
    }
    out
}

/// The test targets a manifest declares of its own.
///
/// A `[[test]]` with a `path` names a file cargo compiles whatever the
/// layout says, and so does the `[target.'cfg(…)'.test]` form of the
/// same thing. The rule leaves those files alone.
///
/// The paths are **canonicalised** before they are compared: a manifest
/// may write `./tests/x.rs`, and that is the same file as
/// `tests/x.rs`, and a rule that says otherwise would report a file that
/// is a test.
fn declared_test_targets(dir: &Path) -> Vec<PathBuf> {
    let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else { return Vec::new() };
    let mut out = Vec::new();
    let mut in_test = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            // `[[test]]`, and the `cfg` form of a target.
            in_test = line == "[[test]]" || (line.starts_with("[target.") && line.ends_with(".test]"));
            continue;
        }
        if !in_test {
            continue;
        }
        if let Some((key, value)) = line.split_once('=')
            && key.trim() == "path"
        {
            let path = dir.join(value.trim().trim_matches('"'));
            if let Ok(canonical) = path.canonicalize() {
                out.push(canonical);
            }
        }
    }
    out
}

/// The Rust files under a directory under `tests/`, and whether each one
/// is a target cargo compiles.
///
/// Cargo compiles the files that are **directly** under `tests/`, and
/// the `main.rs` of a directory that is directly under it. A file deeper
/// than that is not a target — so `depth` counts the directories between
/// the file and `tests/`, and only a `main.rs` at depth zero is one.
fn test_files_under(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, bool)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.is_dir() {
            test_files_under(&path, depth + 1, out);
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }
        let is_target = depth == 0 && path.file_name().and_then(|name| name.to_str()) == Some("main.rs");
        out.push((path, is_target));
    }
    out.sort_by(|one, other| one.0.cmp(&other.0));
}

/// The recipe that names the batteries.
const BATTERY_RECIPE: &str = "docs/recipes/add-a-battery.md";

/// The line of the recipe that carries the list.
///
/// The rule is a **stated** one and not a guess: the recipe says which
/// line holds the list, and the gate reads that line. A gate that
/// guessed where the list is would be a gate that breaks when the prose
/// is reworded.
const BATTERY_LIST: &str = "The batteries in this tree are";

/// Rule 8: **the recipes say what the tree does**.
///
/// A recipe is a document that tells a person how to change the tree,
/// and it names the tree's crates. A recipe that names a battery the
/// tree does not have sends a person to a crate that is not there, and
/// a battery the tree has that no recipe names is a battery nobody
/// knows how to add a command to.
///
/// The **link** half of this was already checked: the outer gate walks
/// the prose and fails on a broken path. What is checked here is the
/// **claim**: the list of batteries is a fact about the tree, and a fact
/// that drifts is a fact nobody looks at.
fn recipes_name_the_batteries(root: &Path, findings: &mut Vec<Finding>) {
    let Ok(text) = std::fs::read_to_string(root.join(BATTERY_RECIPE)) else { return };
    let named = named_batteries(&text);
    let batteries: Vec<String> = crates(root)
        .iter()
        .filter(|crate_| crate_.name.starts_with(PLUGIN_PREFIX))
        .map(|crate_| crate_.name[PLUGIN_PREFIX.len()..].to_string())
        .collect();
    for battery in &batteries {
        if named.contains(battery) {
            continue;
        }
        findings.push(Finding {
            rule: "recipe",
            crate_: format!("{PLUGIN_PREFIX}{battery}"),
            message: format!("the tree has the battery `{battery}` and `{BATTERY_RECIPE}` does not name it"),
        });
    }
    for name in &named {
        if batteries.contains(name) {
            continue;
        }
        findings.push(Finding {
            rule: "recipe",
            crate_: format!("{PLUGIN_PREFIX}{name}"),
            message: format!(
                "`{BATTERY_RECIPE}` names the battery `{name}` and the tree has no such battery"
            ),
        });
    }
}

/// The batteries the recipe names.
///
/// The list is the paragraph that starts with the recipe's own line, and
/// the names in it are the **backticked** ones: a name is a name and not
/// a path, so `crates/craftkit-plugin-*` is the shape and not a name.
fn named_batteries(recipe: &str) -> Vec<String> {
    let mut paragraph = String::new();
    let mut inside = false;
    for line in recipe.lines() {
        if line.starts_with(BATTERY_LIST) {
            inside = true;
        }
        if !inside {
            continue;
        }
        if line.trim().is_empty() {
            break;
        }
        paragraph.push_str(line);
        paragraph.push(' ');
    }
    let mut out = Vec::new();
    for (index, piece) in paragraph.split('`').enumerate() {
        // The pieces between the backticks are the odd ones.
        if index % 2 == 0 {
            continue;
        }
        let name = piece.trim();
        if name.is_empty() {
            continue;
        }
        if !name
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

/// The crate that owns the temporary directory: the **scratch**.
///
/// It is the one crate that may name the temporary directory, because
/// handing out a path is its whole job.
pub const SCRATCH: &str = "craftkit-scratch";

/// Rule 7: **a test does not litter**.
///
/// A test that writes a file into the system's temporary directory and
/// does not take it away has left litter: one full run of this tree's
/// tests wrote **115 167 files** and about a gigabyte into `/tmp`, and
/// nothing in the tree said so, because a file that is written and
/// forgotten is not a thing a gate can see.
///
/// The **scratch** is the way. It hands out a path that is unique — the
/// process and a counter, so two tests never fight over one — and it
/// takes the path back when the thread that asked for it ends.
///
/// The rule is checked against the **code**: a name in a comment is not a
/// call, and a name in a string is not a call either. And it is checked
/// against the **tests** only: a program that needs a temporary
/// directory at runtime is a program that has business there, and it
/// takes its own directory away.
fn tests_do_not_litter(root: &Path, findings: &mut Vec<Finding>) {
    for crate_ in crates(root) {
        if crate_.name == SCRATCH {
            continue;
        }
        for (file, code) in test_code(&crate_.dir) {
            if !has_word(&code, "temp_dir") {
                continue;
            }
            findings.push(Finding {
                rule: "litter",
                crate_: crate_.name.clone(),
                message: format!(
                    "{} names the temporary directory: a test's scratch is the scratch crate's, and \
                     it is taken back when the test ends",
                    file.display()
                ),
            });
        }
    }
}

/// The **test code** of a crate: the integration tests, and the unit
/// tests inside the source.
///
/// The integration tests are test code from their first line. The unit
/// tests are the source from its `#[cfg(test)]` onwards — which is a
/// slice and not a parse, and the slice is the **whole** of the rest of
/// the file, because a gate that is sure is worth more than a gate that
/// is exact.
fn test_code(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir.join("tests")) {
        for entry in entries.filter_map(|entry| entry.ok()) {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            out.push((path, code_only(&text)));
        }
    }
    for path in rust_files(dir) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let code = code_only(&text);
        let Some(at) = code.find("#[cfg(test)]") else { continue };
        out.push((path, code[at..].to_string()));
    }
    out.sort_by(|one, other| one.0.cmp(&other.0));
    out
}

/// Rule 6: **a battery is a table**.
///
/// A battery declares its commands as rows of a table, and the compiler
/// writes the struct, the reader and the registration for every row. A
/// battery that declares a command the **other** way — a struct with
/// `#[derive(Command)]` — is a battery that is half one spelling, and the
/// half that is not a table is the half a reader cannot see at a glance.
///
/// The check is against the **code**: a name in a comment is not a
/// declaration, and a name in a string is not a declaration either — so a
/// battery that *talks* about the derive is not a battery that uses it.
fn batteries_are_tables(root: &Path, findings: &mut Vec<Finding>) {
    for crate_ in crates(root) {
        if !BATTERIES.contains(&crate_.name.as_str()) {
            continue;
        }
        for file in rust_files(&crate_.dir) {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            if !code_only(&text).contains("derive(Command)") {
                continue;
            }
            findings.push(Finding {
                rule: "battery",
                crate_: crate_.name.clone(),
                message: format!(
                    "{} declares a command with `#[derive(Command)]`: a battery declares its \
                     commands as rows of a table",
                    file.display()
                ),
            });
        }
    }
}

/// Rule 5: **a front end is thin**.
///
/// It reads the engine's state and acts through the registry, and it
/// has no second path into the design: it does not write the document,
/// it does not evaluate the document itself, and it does not keep what
/// the evaluator computed.
///
/// The rule is checked against the **text**, as the outer tree's rule
/// for its own shell is: the names are whole words, so `PlanRow` is not
/// `Plan`, and a name inside a string is not a call.
///
/// A crate that is a front end **all through** is checked in all of its
/// files, and a **host** is checked in the files that are its front end
/// — [`FRONT_END_FILES`] says which those are.
fn front_ends_are_thin(root: &Path, findings: &mut Vec<Finding>) {
    for crate_ in crates(root) {
        let files = if FRONT_ENDS.contains(&crate_.name.as_str()) {
            rust_files(&crate_.dir)
        } else {
            FRONT_END_FILES
                .iter()
                .filter(|(name, _)| *name == crate_.name)
                .map(|(_, relative)| crate_.dir.join(relative))
                .collect()
        };
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let code = code_only(&text);
            for name in FRONT_END_FORBIDDEN {
                if !has_word(&code, name) {
                    continue;
                }
                findings.push(Finding {
                    rule: "front-end",
                    crate_: crate_.name.clone(),
                    message: format!(
                        "{} names `{name}`: a front end reads the engine's state and acts through the \
                         registry, and it has no second path into the design",
                        file.display()
                    ),
                });
            }
        }
    }
}

/// The **code** of a file: what is left when the comments and the
/// strings are taken away.
///
/// A gate reads what a program **does**, and not what it says about
/// itself: a name inside a comment is not a call, and a name inside a
/// string is not a call either — a front end that runs the command
/// `doc.undo` says "undo" in a string, and that is the one way it is
/// allowed to.
///
/// The comments and the strings keep their **lines**, so that a
/// message that names a line names the file's line.
pub fn code_only(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut characters = source.chars().peekable();
    let mut in_line = false;
    let mut in_block = false;
    let mut in_string = false;
    let mut in_raw = false;
    let mut escaped = false;
    let mut raw_hashes = 0usize;
    while let Some(character) = characters.next() {
        if in_line {
            if character == '\n' {
                in_line = false;
                out.push('\n');
            } else {
                out.push(' ');
            }
            continue;
        }
        if in_block {
            if character == '*' && characters.peek() == Some(&'/') {
                characters.next();
                in_block = false;
                out.push(' ');
                out.push(' ');
            } else if character == '\n' {
                out.push('\n');
            } else {
                out.push(' ');
            }
            continue;
        }
        if in_string {
            if escaped {
                escaped = false;
                out.push(' ');
                continue;
            }
            match character {
                '\\' => {
                    escaped = true;
                    out.push(' ');
                }
                '"' => {
                    in_string = false;
                    out.push(' ');
                }
                '\n' => out.push('\n'),
                _ => out.push(' '),
            }
            continue;
        }
        if in_raw {
            if character == '"' {
                let mut hashes = 0;
                while hashes < raw_hashes && characters.peek() == Some(&'#') {
                    characters.next();
                    hashes += 1;
                    out.push(' ');
                }
                if hashes == raw_hashes {
                    in_raw = false;
                } else {
                    out.push(' ');
                }
            } else if character == '\n' {
                out.push('\n');
            } else {
                out.push(' ');
            }
            continue;
        }
        match character {
            '/' if characters.peek() == Some(&'/') => {
                characters.next();
                in_line = true;
                out.push(' ');
                out.push(' ');
            }
            '/' if characters.peek() == Some(&'*') => {
                characters.next();
                in_block = true;
                out.push(' ');
                out.push(' ');
            }
            'r' if !ends_with_word(&out) => {
                // A raw string: `r"…"`, `r#"…"#`. The scanner that
                // blanks an ordinary string would end a raw one at the
                // first quote inside it and read the rest of the file
                // as code.
                let mut ahead = characters.clone();
                let mut hashes = 0;
                while ahead.peek() == Some(&'#') {
                    ahead.next();
                    hashes += 1;
                }
                if ahead.peek() != Some(&'"') {
                    // An identifier that starts with `r`.
                    out.push('r');
                    continue;
                }
                for _ in 0..hashes {
                    characters.next();
                    out.push(' ');
                }
                characters.next();
                out.push(' ');
                in_raw = true;
                raw_hashes = hashes;
            }
            '"' => {
                in_string = true;
                out.push(' ');
            }
            _ => out.push(character),
        }
    }
    out
}

/// Whether the text so far ends in a word.
///
/// A `r` after a word is part of it — `bar` is not a raw string — and
/// a `r` after a space or a bracket is.
fn ends_with_word(out: &str) -> bool {
    match out.chars().last() {
        Some(last) => last.is_alphanumeric() || last == '_',
        None => false,
    }
}

/// Whether the code names the word, **whole**.
///
/// The pieces are the code's words: a name inside a longer name is a
/// different name, and `PlanRow` is not `Plan`.
fn has_word(code: &str, word: &str) -> bool {
    code.split(|character: char| !character.is_alphanumeric() && character != '_').any(|piece| piece == word)
}

/// Rule 4: **the bounds are named in the prose**.
///
/// A bound that no document names is a bound a reader cannot check: the
/// number is in the code and the reason for it is nowhere. The outer
/// tree has this rule for its own tree; this is the same rule for this
/// one, and the prose it checks is **this** tree's README.
///
/// Only the **public** bounds are checked: a private cap is the
/// program's own, and the README names those too — but a private cap is
/// not a promise anybody else may rely on, and the rule is about the
/// promises.
fn bounds_named_in_the_prose(root: &Path, findings: &mut Vec<Finding>) {
    // A tree with no README has no prose, and a bound with no prose is
    // a bound no reader can look up: the rule is about the bounds, and
    // it fires for each of them.
    let prose = std::fs::read_to_string(root.join("README.md")).unwrap_or_default();
    let mut names: Vec<(String, String)> = Vec::new();
    for crate_ in crates(root) {
        for file in rust_files(&crate_.dir) {
            let Ok(code) = std::fs::read_to_string(&file) else { continue };
            for name in public_bounds(&code) {
                let found = name.clone();
                if !names.iter().any(|(other, _)| *other == found) {
                    names.push((found, file.display().to_string()));
                }
            }
        }
    }
    for (name, file) in &names {
        if !names_the_prose(&prose, name) {
            findings.push(Finding {
                rule: "prose",
                crate_: "the tree".to_string(),
                message: format!(
                    "{file} has the public bound `{name}` and no document in the tree names it; a bound a reader cannot look up is a bound a reader cannot check"
                ),
            });
        }
    }
}

/// The public bounds a file declares.
///
/// A bound is a `MAX_` constant whose name says what it bounds: bytes,
/// memory or steps. The names are the ones the outer tree's rule uses,
/// so that a reader of either tree knows what is being looked for.
fn public_bounds(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in code.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("pub const ") else { continue };
        let Some((name, _)) = rest.split_once(':') else { continue };
        let name = name.trim();
        if !name.starts_with("MAX_") {
            continue;
        }
        if !(name.ends_with("BYTES") || name.ends_with("MEMORY") || name.ends_with("STEPS")) {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

/// Whether the prose names that bound.
///
/// A name is named when it is in the text as a **word**: a bound that
/// is a prefix of another bound's name is not named.
fn names_the_prose(prose: &str, name: &str) -> bool {
    prose.split(|character: char| !character.is_alphanumeric() && character != '_').any(|word| word == name)
}

/// The Rust files of a crate.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir.join("src")) else { return out };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// Whether a package name is one of the applications.
fn is_app(name: &str) -> bool {
    LAYERS.iter().find(|(crate_name, _)| *crate_name == name).map(|(_, layer)| *layer == 5).unwrap_or(false)
}

/// The crates of the tree at `root`.
fn crates(root: &Path) -> Vec<Crate> {
    let mut out = Vec::new();
    for (folder, app) in [("crates", false), ("apps", true)] {
        let Ok(entries) = std::fs::read_dir(root.join(folder)) else { continue };
        let mut folders: Vec<PathBuf> =
            entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        folders.sort();
        for dir in folders {
            let manifest = dir.join("Cargo.toml");
            let Ok(text) = std::fs::read_to_string(&manifest) else { continue };
            let Some(name) = package_name(&text) else { continue };
            out.push(Crate {
                name,
                dir,
                app,
                depends: dependencies(&text, &["dependencies", "build-dependencies"]),
                dev_depends: dependencies(&text, &["dev-dependencies"]),
            });
        }
    }
    out
}

/// The package's name, from its manifest.
fn package_name(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some((name, value)) = line.split_once('=')
            && name.trim() == "name"
        {
            return Some(value.trim().trim_matches('"').to_string());
        }
    }
    None
}

/// The crates a manifest depends on, in the sections that are named.
fn dependencies(manifest: &str, sections: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut section = "";
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if !sections.contains(&section) {
            continue;
        }
        if let Some((name, _)) = line.split_once('=') {
            let name = name.trim();
            if name.starts_with("craftkit-") && !out.contains(&name.to_string()) {
                out.push(name.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deny_attribute_is_matched_whatever_the_formatting() {
        let one_line = "#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]";
        assert_eq!(normalise(one_line).as_deref(), Some(canonical().as_str()));
        assert_eq!(normalise(DENY).as_deref(), Some(canonical().as_str()));
    }

    #[test]
    fn a_deny_of_a_different_set_of_lints_is_not_the_house_one() {
        let shorter = "#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::unreachable)]";
        assert_ne!(normalise(shorter).as_deref(), Some(canonical().as_str()));
    }

    #[test]
    fn a_deny_in_a_different_order_is_not_the_house_one() {
        let swapped = "#![deny(clippy::expect_used, clippy::unwrap_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]";
        assert_ne!(normalise(swapped).as_deref(), Some(canonical().as_str()));
    }

    #[test]
    fn a_crate_with_no_deny_attribute_is_not_the_house_one() {
        assert_eq!(normalise("fn main() {}"), None);
    }

    #[test]
    fn the_dependencies_of_a_manifest_are_read() {
        let manifest = "[package]\nname = \"thing\"\n\n[dependencies]\ncraftkit-sdk = { path = \"../sdk\" }\nserde_json = \"1\"\n\n[dev-dependencies]\ncraftkit-alloc = { path = \"../alloc\" }\n";
        let deps = dependencies(manifest, &["dependencies", "dev-dependencies"]);
        assert!(deps.contains(&"craftkit-sdk".to_string()));
        assert!(deps.contains(&"craftkit-alloc".to_string()));
        assert!(!deps.contains(&"serde_json".to_string()));
    }

    #[test]
    fn the_package_name_is_read() {
        let manifest = "[package]\nname = \"craftkit-thing\"\nversion = \"0.1.0\"\n\n[dependencies]\n";
        assert_eq!(package_name(manifest).as_deref(), Some("craftkit-thing"));
    }
}
