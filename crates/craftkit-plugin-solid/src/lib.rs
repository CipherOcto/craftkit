//! `craftkit-plugin-solid` — the document model of a **solid**.
//!
//! # What is ported
//!
//! A solid modeller's document is a **model**: a list of features that a
//! timeline rebuilds whenever a parameter changes. This battery is the
//! model's first piece: a **document** holding a **feature list**, and a
//! **body** the list rebuilds.
//!
//! - a **solid document** — a node whose children are its features, its
//!   sketches and its configurations;
//! - a **feature** — a node of a closed table of kinds: a `box` and a
//!   `cylinder`, each with its values and an optional place;
//! - the **solid** a feature makes — its volume, its surface area and its
//!   bounds, **derived** from the values;
//! - the **body** — the solids of the feature list, their volume and
//!   surface area summed, and the union of their bounds, **derived** every
//!   time it is asked for and never stored as a shape;
//! - a **sketch** — a profile of named points and the constraints that hold
//!   them, from the closed table `fix`, `coincident`, `horizontal`,
//!   `vertical`, `distance`, `distance_x` and `distance_y`;
//! - the **solved** sketch — the geometry moved until every constraint holds
//!   together, or the sketch refused and its geometry left where it was;
//! - a **configuration** — parameters that each carry a unit, an expression
//!   and bounds, and settings applied in order so the last setting of a
//!   parameter holds; an expression with units of different kinds, a cycle
//!   and a parameter out of its bounds are refused rather than clamped;
//! - the **STEP exchange** — a body written as a Part 21 file of CSG
//!   primitives and read back as the same body, with a file that is not a
//!   body refused by name and an export that cannot represent the body
//!   writing nothing;
//! - the **IGES 5.3 exchange** — a body written as an IGES 5.3 fixed-format
//!   file of CSG primitives and read back as the same body, with a file of
//!   another version or another unit refused by name;
//! - a **mesh** — a container read into the tree's one neutral mesh model,
//!   and a closed mesh turned back into a body a feature list rebuilds: a
//!   box, a cylinder or a faceted solid;
//! - an **assembly** — occurrences of components held by joints, moved by
//!   studies, with contacts, interference and mass properties derived;
//! - a **sheet metal** — a folded strip of panels joined by bends, its flat
//!   pattern with a bend table and an outline, and the fold back into the
//!   same folded body, with the bend allowance derived from the angle, the
//!   radius and the K-factor.
//!
//! # The rules
//!
//! - the body is the **result** of the feature list and not the shape: the
//!   same list rebuilds the same body, and changing a feature changes the
//!   body;
//! - a list that **cannot be built** is refused, not half-built;
//! - an **unknown kind** and an unknown value are refused **by name**;
//! - a **length** is a finite number above zero and a **place** is a finite
//!   number — a value that is neither is refused, not clamped;
//! - the body is a **compound body**: the solids of its features are not
//!   merged into one shape, and their volumes are summed;
//! - a sketch whose constraints **cannot all hold** is refused, and the
//!   solver does not move the geometry to satisfy some of them and drop the
//!   rest;
//! - a sheet's **bend allowance** is derived, a flat pattern stores no
//!   derived value, and a tampered allowance or a station that leaves no room
//!   for a panel is refused by name.
//!
//! - **eighteen commands**: `solid.document.add` makes a solid document,
//!   `solid.feature.add` and `solid.feature.set` keep the feature list,
//!   `solid.body.rebuild` rebuilds the body from the list, `solid.sketch.add`
//!   puts a sketch of points and constraints in the document,
//!   `solid.sketch.solve` moves the geometry until its constraints hold,
//!   `solid.config.add` puts a configuration of parameters and settings in
//!   the document, `solid.config.evaluate` evaluates it, `solid.step.export`
//!   and `solid.step.import` write a body as STEP and read it back, and
//!   `solid.iges.export` and `solid.iges.import` write a body as IGES 5.3
//!   and read it back, `mesh.container.read` reads a mesh container into
//!   the neutral model, `solid.mesh.reconstruct` turns a closed mesh back
//!   into a body, `solid.assembly.build` assembles components with their
//!   joints and studies, `solid.sheet.add` puts a folded sheet in the
//!   document, and `solid.sheet.unfold` and `solid.sheet.fold` lay the sheet
//!   out as its flat pattern and fold the pattern back into a sheet.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod assembly;
mod body;
mod iges;
mod kernel;
mod params;
mod sheet;
mod sketch;
mod step;

pub use assembly::{ASSEMBLY_KIND, JOINT_KINDS, SolidAssemblyBuild, SolidAssemblyKind};
pub use body::{
    DOCUMENT_KIND, FEATURE_KIND, KINDS, SolidBodyRebuild, SolidDocumentAdd, SolidDocumentKind,
    SolidFeatureAdd, SolidFeatureKind, SolidFeatureSet,
};
pub use iges::{SolidIgesExport, SolidIgesImport};
pub use kernel::{MESH_KIND, MeshContainerRead, MeshModelKind, SolidMeshReconstruct};
pub use params::{CONFIG_KIND, SolidConfigAdd, SolidConfigEvaluate, SolidConfigKind, UNITS};
pub use sheet::{
    DIRECTIONS, PATTERN_KIND, SHEET_KIND, SolidPatternKind, SolidSheetAdd, SolidSheetFold, SolidSheetKind,
    SolidSheetUnfold,
};
pub use sketch::{CONSTRAINT_KINDS, SKETCH_KIND, SolidSketchAdd, SolidSketchKind, SolidSketchSolve};
pub use step::{SolidStepExport, SolidStepImport};

use craftkit_derive::Layer;

/// The solid layer.
///
/// It needs the core, and it says so.
#[derive(Layer)]
#[layer(id = "solid", name = "Solid", requires("core"))]
pub struct SolidLayer;

// The whole of the battery, on every target.
craftkit_sdk::plugin_anchor!(
    SolidLayer,
    SolidDocumentKind,
    SolidFeatureKind,
    SolidSketchKind,
    SolidConfigKind,
    SolidDocumentAdd,
    SolidFeatureAdd,
    SolidFeatureSet,
    SolidBodyRebuild,
    SolidSketchAdd,
    SolidSketchSolve,
    SolidConfigAdd,
    SolidConfigEvaluate,
    SolidStepExport,
    SolidStepImport,
    SolidIgesExport,
    SolidIgesImport,
    MeshModelKind,
    MeshContainerRead,
    SolidMeshReconstruct,
    SolidAssemblyKind,
    SolidAssemblyBuild,
    SolidSheetKind,
    SolidPatternKind,
    SolidSheetAdd,
    SolidSheetUnfold,
    SolidSheetFold
);
