//! `craftkit-plugin-solid` — the document model of a **solid**.
//!
//! # What is ported
//!
//! A solid modeller's document is a **model**: a list of features that a
//! timeline rebuilds whenever a parameter changes. This battery is the
//! model's first piece: a **document** holding a **feature list**, and a
//! **body** the list rebuilds.
//!
//! - a **solid document** — a node whose children are its features;
//! - a **feature** — a node of a closed table of kinds: a `box` and a
//!   `cylinder`, each with its values and an optional place;
//! - the **solid** a feature makes — its volume, its surface area and its
//!   bounds, **derived** from the values;
//! - the **body** — the solids of the feature list, their volume and
//!   surface area summed, and the union of their bounds, **derived** every
//!   time it is asked for and never stored as a shape.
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
//!   merged into one shape, and their volumes are summed.
//!
//! - **four commands**: `solid.document.add` makes a solid document,
//!   `solid.feature.add` and `solid.feature.set` keep the feature list, and
//!   `solid.body.rebuild` rebuilds the body from the list.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod body;

pub use body::{
    DOCUMENT_KIND, FEATURE_KIND, KINDS, SolidBodyRebuild, SolidDocumentAdd, SolidDocumentKind,
    SolidFeatureAdd, SolidFeatureKind, SolidFeatureSet,
};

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
    SolidDocumentAdd,
    SolidFeatureAdd,
    SolidFeatureSet,
    SolidBodyRebuild
);
