//! `craftkit-webp` — the **WebP** container, read and written.
//!
//! # What is ported
//!
//! A WebP file is a **RIFF container**: a header that says how long
//! the file is, and a list of **chunks**, each of which is a name of
//! four letters and a payload. The container is what this crate reads
//! and writes:
//!
//! - the **canvas** — the size of the picture, which the file says in
//!   the **VP8X** chunk, or in the header of the frame itself;
//! - the **alpha** — whether the picture has an alpha channel, which
//!   the flags of the **VP8X** chunk say, and the **VP8L** header
//!   says in a bit of its own;
//! - the **animation** — the **ANIM** chunk and the **ANMF** chunks,
//!   which say where each frame is, how long it is shown and how it is
//!   put over the one before it.
//!
//! # What the port found
//!
//! - **The container is not the codec.** The upstream's crate reads the
//!   container and writes it, and the pixels come from a codec it does
//!   not have: its `frames` module asks the `image` crate to decode
//!   them, and its `vp8` feature asks another library of the upstream
//!   to encode them. This tree has neither, and this crate is the
//!   container and the container only.
//! - **The upstream reads the **ALPH** chunk not at all**: whether the
//!   picture has an alpha channel is said by the flags of the **VP8X**
//!   chunk and by a bit of the **VP8L** header, and by nothing else.
//!   So does this one.
//! - **A chunk the tree does not know is skipped**, and the rest of the
//!   file is read: the metadata chunks are there for other programs,
//!   and a file with one of them is not a file that is broken.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod writer;

pub use writer::{AnimFrame, AnimOptions, Extras, animation, still};

use std::fmt;

/// The name of the **lossy** frame chunk.
pub const VP8: &[u8; 4] = b"VP8 ";

/// The name of the **lossless** frame chunk.
pub const VP8L: &[u8; 4] = b"VP8L";

/// The name of the **extended** chunk: the one that says the size of
/// the picture and the flags.
pub const VP8X: &[u8; 4] = b"VP8X";

/// The name of the **alpha** chunk.
pub const ALPH: &[u8; 4] = b"ALPH";

/// The name of the **animation** chunk: the one that says how the
/// animation goes round.
pub const ANIM: &[u8; 4] = b"ANIM";

/// The name of a **frame** of an animation.
pub const ANMF: &[u8; 4] = b"ANMF";

/// The most **chunks** one file may hold.
///
/// The number is this crate's own, and a file with more chunks than
/// this is refused by name.
pub const MAX_WEBP_CHUNKS: usize = 4096;

/// The most **frames** one animation may hold.
///
/// The number is this crate's own, and an animation with more frames
/// than this is refused by name.
pub const MAX_WEBP_FRAMES: usize = 100_000;

/// The most **pixels** a side of a picture may have.
///
/// The number is this crate's own: the size of the canvas is written
/// in twenty-four bits, and a picture that asks for more is refused by
/// name.
pub const MAX_WEBP_CANVAS: u32 = 1 << 24;

/// The most **pixels** a side of a **lossy** frame may have.
///
/// The number is the format's own: the header of a lossy frame writes
/// the size in fourteen bits.
pub const MAX_WEBP_DIMENSION: u32 = 16383;

/// The most **bytes** one file may hold.
///
/// The number is the format's own: the size of the file is written in
/// thirty-two bits.
pub const MAX_WEBP_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not a WebP file at all.
    NotWebp,
    /// The file ends before the thing that is wanted.
    Truncated(u64),
    /// The file is not the WebP it says it is.
    Invalid(String),
    /// A bound of this crate was reached.
    Limit(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotWebp => write!(f, "these bytes are not a WebP file"),
            Error::Truncated(at) => write!(f, "the file ends before the byte at {at}"),
            Error::Invalid(message) => write!(f, "the file is not a WebP: {message}"),
            Error::Limit(what) => write!(f, "the file is past a bound of the reader: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// One **frame** of an animation.
///
/// The frame says where it is on the canvas, how big it is, how long it
/// is shown, and how it is put over the frame before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Where it starts, across, in pixels.
    pub x: u32,
    /// Where it starts, down, in pixels.
    pub y: u32,
    /// How wide it is, in pixels.
    pub width: u32,
    /// How tall it is, in pixels.
    pub height: u32,
    /// How long it is shown, in milliseconds.
    pub duration_ms: u32,
    /// Whether it is **blended** over the frame before it.
    pub blend: bool,
    /// Whether the canvas is cleared to the background before it is
    /// shown.
    pub dispose_to_background: bool,
}

/// What a WebP file says about the picture it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebP {
    /// The width of the picture, in pixels.
    pub width: u32,
    /// The height of the picture, in pixels.
    pub height: u32,
    /// Whether the picture has an alpha channel.
    pub alpha: bool,
    /// Whether the file is an animation.
    pub animated: bool,
    /// How the animation goes round: zero is for ever, and nothing at
    /// all means the file is not an animation.
    pub loop_count: Option<u16>,
    /// The frames of the animation.
    pub frames: Vec<Frame>,
    /// Whether the walk of the file reached the end it said it would.
    pub complete: bool,
}

impl WebP {
    /// Whether the bytes are a WebP file at all.
    pub fn is_webp(bytes: &[u8]) -> bool {
        bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
    }

    /// Read a WebP file.
    ///
    /// The file is read as far as it goes: a file that is cut short
    /// says so, and the answer says whether the walk reached the end
    /// the file promised.
    pub fn read(bytes: &[u8]) -> Result<WebP, Error> {
        if bytes.len() < 12 {
            return Err(Error::Truncated(bytes.len() as u64));
        }
        if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
            return Err(Error::NotWebp);
        }
        let declared = u64::from(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]));
        if declared > MAX_WEBP_FILE_BYTES {
            return Err(Error::Limit("file size"));
        }
        // The end of the file: what the header says, and never more
        // than the bytes there are.
        let end = (8 + declared).min(bytes.len() as u64);

        let mut width: Option<u32> = None;
        let mut height: Option<u32> = None;
        let mut alpha = false;
        let mut animated = false;
        let mut loop_count: Option<u16> = None;
        let mut frames: Vec<Frame> = Vec::new();
        let mut chunks = 0usize;

        let mut at = 12u64;
        while at + 8 <= end {
            let name = &bytes[at as usize..at as usize + 4];
            let size = u64::from(u32::from_le_bytes([
                bytes[at as usize + 4],
                bytes[at as usize + 5],
                bytes[at as usize + 6],
                bytes[at as usize + 7],
            ]));
            let body = at + 8;
            let body_end = body + size;
            if body_end > end {
                // A chunk that runs past the end of the file: the walk
                // ends here, and the file is not complete.
                return Ok(WebP {
                    width: width.unwrap_or(0),
                    height: height.unwrap_or(0),
                    alpha,
                    animated,
                    loop_count,
                    frames,
                    complete: false,
                });
            }
            let payload = &bytes[body as usize..body_end as usize];
            chunks += 1;
            if chunks > MAX_WEBP_CHUNKS {
                return Err(Error::Limit("chunk count"));
            }
            if name == VP8X {
                if payload.len() >= 10 {
                    let flags = payload[0];
                    alpha = flags & 0x10 != 0;
                    animated = flags & 0x02 != 0;
                    width = Some(u24_of(&payload[4..7]) + 1);
                    height = Some(u24_of(&payload[7..10]) + 1);
                }
            } else if name == VP8 {
                if width.is_none()
                    && let Some((across, down)) = lossy_size(payload)
                {
                    width = Some(across);
                    height = Some(down);
                }
            } else if name == VP8L {
                if width.is_none() && payload.len() >= 5 && payload[0] == 0x2f {
                    let bits = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
                    width = Some((bits & 0x3fff) + 1);
                    height = Some(((bits >> 14) & 0x3fff) + 1);
                    alpha = bits & (1 << 28) != 0;
                }
            } else if name == ANIM {
                animated = true;
                if payload.len() >= 6 {
                    loop_count = Some(u16::from_le_bytes([payload[4], payload[5]]));
                }
            } else if name == ANMF {
                animated = true;
                if let Some(frame) = frame_of(payload) {
                    frames.push(frame);
                    if frames.len() > MAX_WEBP_FRAMES {
                        return Err(Error::Limit("frame count"));
                    }
                }
            } else {
                // A chunk the tree does not know: it is skipped, and
                // the rest of the file is read.
            }
            at = body_end + (size & 1);
        }
        Ok(WebP {
            width: width.unwrap_or(0),
            height: height.unwrap_or(0),
            alpha,
            animated,
            loop_count,
            frames,
            complete: at >= end,
        })
    }
}

/// The size of a **lossy** frame, from its header.
///
/// The header of a key frame says the size in fourteen bits each way,
/// and it says so after the start code that a frame always begins
/// with.
fn lossy_size(payload: &[u8]) -> Option<(u32, u32)> {
    if payload.len() < 10 {
        return None;
    }
    if payload[0] & 1 != 0 {
        return None;
    }
    if payload[3..6] != [0x9d, 0x01, 0x2a] {
        return None;
    }
    let across = u16::from_le_bytes([payload[6], payload[7]]) & 0x3fff;
    let down = u16::from_le_bytes([payload[8], payload[9]]) & 0x3fff;
    if across == 0 || down == 0 {
        return None;
    }
    Some((u32::from(across), u32::from(down)))
}

/// One frame of an animation, from the header of its chunk.
///
/// The place of a frame is written in **half** pixels: the format says
/// a frame sits on an even pixel, and the reader doubles it.
fn frame_of(payload: &[u8]) -> Option<Frame> {
    if payload.len() < 16 {
        return None;
    }
    let flags = payload[15];
    Some(Frame {
        x: u24_of(&payload[0..3]) * 2,
        y: u24_of(&payload[3..6]) * 2,
        width: u24_of(&payload[6..9]) + 1,
        height: u24_of(&payload[9..12]) + 1,
        duration_ms: u24_of(&payload[12..15]),
        blend: flags & 0x02 == 0,
        dispose_to_background: flags & 0x01 != 0,
    })
}

/// Three bytes, as a number.
fn u24_of(bytes: &[u8]) -> u32 {
    u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16)
}
