//! `craftkit-cms` — the **colour spaces**, and the **profiles** that say
//! which one a device is in.
//!
//! # What this is
//!
//! A colour is not a colour on its own: it is a colour **in a space**,
//! and the space is what says what the numbers mean. This crate holds
//!
//! - the **spaces**: the spaces themselves — the primaries, the white
//!   point and the curve that maps the numbers of the space to the
//!   light — and the spaces the tree knows by name;
//! - the **conversions**: a colour in one space into a colour in
//!   another, and back;
//! - the **profiles**: the files a device carries to say which space it
//!   is in — the **ICC** profile — read and described;
//! - the **gamut**: whether a colour is inside a space at all.
//!
//! # The rules this crate holds to
//!
//! - **A colour outside the gamut is reported, not clamped.** A colour
//!   that no light of a space can make is said to be outside it, and
//!   the caller decides what to do about it. Clamping would turn an
//!   impossible colour into a possible one that is not the colour
//!   asked for.
//! - **A colour is never rounded to a device on the way through.** The
//!   numbers here are the numbers of the science, in full precision.
//!
//! # What the port found
//!
//! - **The ICC connection space is the D50 white point, and every
//!   profile is adapted to it.** A profile that says what its device
//!   space is in terms of the D50 white point needs no adaptation; one
//!   that says it in terms of another white point carries a **matrix**
//!   (`chad`) that adapts it, and this crate applies that matrix when
//!   it converts.
//! - **A profile says its colour space in its header, and nowhere
//!   else.** The header holds the four-letter signature of the space
//!   the profile is about, and the **PCS** it connects through. The
//!   upstream's crate has no `chrs` tag and no `chrm` tag: the space
//!   is the header, and the primaries are the three colourant tags.
//! - **The upstream's crate reads the whole transform machinery** —
//!   the LUTs, the pipelines, the gamut mapping and the black point
//!   compensation. This crate reads the profile and converts between
//!   spaces, and it says what it does not do.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod curve;
mod profile;
mod space;

pub use curve::{Curve, MAX_CMS_CURVE_SAMPLES};
pub use profile::{ColorSpace, Intent, MAX_CMS_PROFILE_BYTES, MAX_CMS_TAGS, Pcs, Profile, ProfileClass};

/// Read an ICC profile.
pub fn read_profile(bytes: &[u8]) -> Result<Profile, Error> {
    Profile::read(bytes)
}
pub use space::{
    D50, D65_XY, Lab, Matrix3, Rgb, Space, Xyz, apply, bradford, invert, lab_to_xyz, xyz_to_lab,
};

use std::fmt;

/// Why a colour could not be converted, or a profile not read.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The bytes are not an ICC profile.
    NotIcc,
    /// The file ends before the thing that is wanted.
    Truncated,
    /// The profile is malformed; the message says where.
    Malformed(String),
    /// The profile is one this crate does not read.
    Unsupported(String),
    /// A colour is outside the space it was put into.
    OutOfGamut {
        /// The space the colour is outside of.
        space: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotIcc => write!(f, "these bytes are not an ICC profile"),
            Error::Truncated => write!(f, "the file ends before the thing that is wanted"),
            Error::Malformed(message) => write!(f, "the profile is malformed: {message}"),
            Error::Unsupported(message) => write!(f, "this crate does not read that: {message}"),
            Error::OutOfGamut { space } => {
                write!(f, "the colour is outside the gamut of {space}")
            }
        }
    }
}

impl std::error::Error for Error {}
