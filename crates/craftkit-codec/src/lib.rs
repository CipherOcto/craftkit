//! `craftkit-codec` — the **audio codecs** that are arithmetic over
//! bytes.
//!
//! # What this is
//!
//! A sound file holds samples; a codec is the **rule** that turns a
//! stream of bytes into those samples, and the rule back again. The
//! codecs this crate holds are the ones whose rule is arithmetic and
//! nothing else — a predictor, a step size, a table — so that they can
//! be read and written without a framework under them.
//!
//! - the **QOA** codec: a whole file, read and written;
//! - the **ADPCM** family, in three of its four dialects:
//!   - the **IMA** one — the WAV blocks of format tag `0x0011`;
//!   - the **Microsoft** one — the WAV blocks of format tag `0x0002`;
//!   - the **Yamaha** one — the raw four-bit stream of the sound chips.
//!
//! Every codec here has both a **reader** and a **writer**: what a
//! decoder gives back, an encoder takes in.
//!
//! # What the port found
//!
//! - **The ADPCM family is one machine with four front ends.** The
//!   predictor, the step size and the table of steps are shared; what
//!   changes is the block layout, the number of bits a code takes and
//!   which channel a code belongs to. The IMA and the Microsoft
//!   dialects differ in the **header** (four bytes a channel against
//!   seven) and in the **nibble order** (low first against high
//!   first); the Yamaha one has no header at all.
//! - **The IMA and the Microsoft codecs begin with the samples they
//!   predict from.** The IMA block carries the first sample of its
//!   channel, and the Microsoft block carries the two samples before
//!   the block. So the samples a decoder gives back are one or two
//!   more than the codes it reads.
//! - **The upstream's crate holds far more codecs than these.** It
//!   decodes and writes the **MP3**, the **AAC**, the **ALAC**, the
//!   **Opus**, the **Vorbis**, the **FLAC**, the **AC-3**, the **SBC**
//!   and the **G.722**, **G.726** and **GSM** — and the container
//!   machinery that finds them. This crate is the codecs that are
//!   arithmetic, and the others are refused by name.
//!
//! # What is not here
//!
//! - **The Flash dialect of ADPCM** is not here: its codes are two to
//!   five bits wide, and a stream of codes that are not a whole number
//!   of bytes wide needs a **bit reader** under it. The tree has none
//!   yet, and this crate does not write a second one.
//! - **The containers are not here.** A file that holds these codes —
//!   the WAV blocks, the `qoaf` file — is read by the container: the
//!   tree's own WAV reader for a WAV file, and this crate for a QOA
//!   file.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

pub mod adpcm;
mod qoa;

pub use adpcm::MAX_ADPCM_CHANNELS;
pub use qoa::{MAX_QOA_CHANNELS, MAX_QOA_FRAME_SAMPLES, Qoa, decode_qoa, encode_qoa};

use std::fmt;

/// Why a stream could not be read, or not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not what they say they are.
    Malformed(String),
    /// The stream is one this crate does not read.
    Unsupported(String),
    /// The samples given to a writer cannot be written.
    InvalidInput(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed(message) => write!(f, "the stream is malformed: {message}"),
            Error::Unsupported(message) => write!(f, "this crate does not read that: {message}"),
            Error::InvalidInput(message) => write!(f, "this crate cannot write that: {message}"),
        }
    }
}

impl std::error::Error for Error {}
