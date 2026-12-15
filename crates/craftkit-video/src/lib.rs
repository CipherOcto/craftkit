//! The **MP4 container**: a movie of uncompressed frames, written and read
//! back.
//!
//! # What it is
//!
//! - a **movie**: a width, a height, a frame rate and the frames — each
//!   four bytes a pixel, red, green, blue and alpha, in a row;
//! - a **writer**: the movie as an MP4 file, `ftyp`, `mdat` and `moov`;
//! - a **reader**: an MP4 file this crate wrote, read back as the movie
//!   it holds.
//!
//! # What it is not
//!
//! - **There is no compression.** The frames are stored as they are,
//!   under the `raw ` sample entry: this crate carries frames into a
//!   container and out again, and it does not encode a picture. A codec
//!   — H.264, VP8, VP9, AV1 — is a different piece of work, and a file
//!   that needs one is refused by name by the crate that asks for it.
//! - **There is no audio.** A movie is a picture track; a sound track is
//!   not carried.
//! - **There is no seeking index beyond the one chunk the writer
//!   writes**: the reader reads the one chunk the writer writes, and a
//!   file whose samples are spread over several chunks is refused by
//!   name.
//!
//! # The bounds
//!
//! A frame is at most [`MAX_VIDEO_SIDE`] pixels a side, a movie holds at
//! most [`MAX_VIDEO_FRAMES`] frames, and a movie is at most
//! [`MAX_VIDEO_BYTES`] bytes. A movie outside a bound is refused by name
//! and not made smaller.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use std::fmt;

/// The most frames one movie may hold.
pub const MAX_VIDEO_FRAMES: usize = 100_000;

/// The most pixels a side of a frame may have.
pub const MAX_VIDEO_SIDE: u32 = 16_384;

/// The most bytes the frames of one movie may hold.
pub const MAX_VIDEO_BYTES: usize = 128 * 1024 * 1024;

/// Something that is not a movie, or a movie this crate will not write.
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "video: {}", self.0)
    }
}

impl std::error::Error for Error {}

/// An error with its message.
fn error(message: impl Into<String>) -> Error {
    Error(message.into())
}

/// A **movie**: frames of one size, at one rate, shown one after another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movie {
    /// How wide a frame is, in pixels.
    pub width: u32,
    /// How tall a frame is, in pixels.
    pub height: u32,
    /// How many frames there are in a second.
    pub fps: u32,
    /// The frames: each `width * height * 4` bytes, red, green, blue and
    /// alpha a pixel.
    pub frames: Vec<Vec<u8>>,
}

/// How many bytes one frame of that size is, and a refusal when the size
/// is not one a frame may have.
fn frame_bytes(width: u32, height: u32) -> Result<usize, Error> {
    if width == 0 || height == 0 || width > MAX_VIDEO_SIDE || height > MAX_VIDEO_SIDE {
        return Err(error(format!(
            "a frame is 1 to {MAX_VIDEO_SIDE} pixels a side, and this one is {width} by {height}"
        )));
    }
    let pixels = u64::from(width) * u64::from(height);
    let bytes = pixels * 4;
    usize::try_from(bytes)
        .map_err(|_| error(format!("a frame of {width} by {height} is larger than a frame may be")))
}

/// A **movie**, written as an MP4 file.
///
/// The layout is `ftyp`, `mdat`, `moov`: the brand, the frames and the
/// index that says where the frames are. The one track is video, with
/// one sample entry, `raw `, of this crate's own pixel order.
pub fn write(movie: &Movie) -> Result<Vec<u8>, Error> {
    let frame = frame_bytes(movie.width, movie.height)?;
    if movie.fps == 0 {
        return Err(error("a movie has at least one frame a second"));
    }
    if movie.frames.is_empty() {
        return Err(error("a movie has at least one frame"));
    }
    if movie.frames.len() > MAX_VIDEO_FRAMES {
        return Err(error(format!("a movie holds at most {MAX_VIDEO_FRAMES} frames")));
    }
    let total = movie
        .frames
        .len()
        .checked_mul(frame)
        .ok_or_else(|| error("the frames of the movie are larger than a movie may be"))?;
    if total > MAX_VIDEO_BYTES {
        return Err(error(format!("a movie holds at most {MAX_VIDEO_BYTES} bytes of frames")));
    }
    for (index, pixels) in movie.frames.iter().enumerate() {
        if pixels.len() != frame {
            return Err(error(format!(
                "the frame {index} is {} bytes, and a frame of {} by {} is {frame} bytes",
                pixels.len(),
                movie.width,
                movie.height
            )));
        }
    }

    // The brand: what the file is, and what reads it.
    let mut ftyp = Vec::new();
    ftyp.extend_from_slice(b"isom");
    ftyp.extend_from_slice(&0x0000_0200u32.to_be_bytes());
    for brand in [&b"isom"[..], &b"iso2"[..], &b"mp41"[..]] {
        ftyp.extend_from_slice(brand);
    }
    let ftyp = boxed(b"ftyp", &ftyp);
    // The frames: one chunk, and the offset the chunk is at.
    let chunk_offset =
        u32::try_from(ftyp.len() + 8).map_err(|_| error("the file is larger than an MP4 index can name"))?;
    let mut mdat = Vec::with_capacity(total);
    for pixels in &movie.frames {
        mdat.extend_from_slice(pixels);
    }
    let mdat = boxed(b"mdat", &mdat);

    let count = movie.frames.len() as u32;
    let movie_header = {
        let mut body = Vec::new();
        body.extend_from_slice(&0u32.to_be_bytes()); // creation time
        body.extend_from_slice(&0u32.to_be_bytes()); // modification time
        body.extend_from_slice(&movie.fps.to_be_bytes()); // timescale: frames in a second
        body.extend_from_slice(&count.to_be_bytes()); // duration: the frames
        body.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // rate: 1.0
        body.extend_from_slice(&0x0100u16.to_be_bytes()); // volume: 1.0
        body.extend_from_slice(&[0u8; 2]); // reserved
        body.extend_from_slice(&[0u8; 8]); // reserved
        body.extend_from_slice(&MATRIX);
        body.extend_from_slice(&[0u8; 24]); // pre-defined
        body.extend_from_slice(&2u32.to_be_bytes()); // the next track id
        full_box(b"mvhd", 0, 0, &body)
    };
    let track_header = {
        let mut body = Vec::new();
        body.extend_from_slice(&0u32.to_be_bytes()); // creation time
        body.extend_from_slice(&0u32.to_be_bytes()); // modification time
        body.extend_from_slice(&1u32.to_be_bytes()); // track id
        body.extend_from_slice(&0u32.to_be_bytes()); // reserved
        body.extend_from_slice(&count.to_be_bytes()); // duration
        body.extend_from_slice(&[0u8; 8]); // reserved
        body.extend_from_slice(&0u16.to_be_bytes()); // layer
        body.extend_from_slice(&0u16.to_be_bytes()); // alternate group
        body.extend_from_slice(&0u16.to_be_bytes()); // volume: video
        body.extend_from_slice(&0u16.to_be_bytes()); // reserved
        body.extend_from_slice(&MATRIX);
        body.extend_from_slice(&(movie.width << 16).to_be_bytes());
        body.extend_from_slice(&(movie.height << 16).to_be_bytes());
        full_box(b"tkhd", 0, 0x0000_0003, &body)
    };
    let media_header = {
        let mut body = Vec::new();
        body.extend_from_slice(&0u32.to_be_bytes()); // creation time
        body.extend_from_slice(&0u32.to_be_bytes()); // modification time
        body.extend_from_slice(&movie.fps.to_be_bytes()); // timescale
        body.extend_from_slice(&count.to_be_bytes()); // duration
        body.extend_from_slice(&0x55C4u16.to_be_bytes()); // language: und
        body.extend_from_slice(&0u16.to_be_bytes()); // pre-defined
        full_box(b"mdhd", 0, 0, &body)
    };
    let handler = {
        let mut body = Vec::new();
        body.extend_from_slice(&0u32.to_be_bytes()); // pre-defined
        body.extend_from_slice(b"vide");
        body.extend_from_slice(&[0u8; 12]); // reserved
        body.extend_from_slice(b"VideoHandler\0");
        full_box(b"hdlr", 0, 0, &body)
    };
    let video_header = {
        let body = [0u8; 6]; // no graphics mode, and no opcolor
        full_box(b"vmhd", 0, 1, &body)
    };
    let data_reference = {
        let url = full_box(b"url ", 0, 1, &[]); // the media is in this file
        let mut body = Vec::new();
        body.extend_from_slice(&1u32.to_be_bytes()); // one entry
        body.extend_from_slice(&url);
        full_box(b"dref", 0, 0, &body)
    };
    let data_information = boxed(b"dinf", &data_reference);
    let sample_description = {
        let mut entry = Vec::new();
        entry.extend_from_slice(&[0u8; 6]); // reserved
        entry.extend_from_slice(&1u16.to_be_bytes()); // data reference index
        entry.extend_from_slice(&[0u8; 16]); // pre-defined and reserved
        entry.extend_from_slice(&(movie.width as u16).to_be_bytes());
        entry.extend_from_slice(&(movie.height as u16).to_be_bytes());
        entry.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // 72 pixels an inch, across
        entry.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // and down
        entry.extend_from_slice(&0u32.to_be_bytes()); // reserved
        entry.extend_from_slice(&1u16.to_be_bytes()); // frames in a sample
        entry.extend_from_slice(&[0u8; 32]); // the compressor's name
        entry.extend_from_slice(&0x0020u16.to_be_bytes()); // depth: 32 bits a pixel
        entry.extend_from_slice(&0xFFFFu16.to_be_bytes()); // pre-defined
        entry.extend_from_slice(b"RGBA"); // the pixel order of this crate
        let entry = boxed(b"raw ", &entry);
        let mut body = Vec::new();
        body.extend_from_slice(&1u32.to_be_bytes()); // one entry
        body.extend_from_slice(&entry);
        full_box(b"stsd", 0, 0, &body)
    };
    let time_to_sample = {
        let mut body = Vec::new();
        body.extend_from_slice(&1u32.to_be_bytes()); // one entry
        body.extend_from_slice(&count.to_be_bytes()); // every sample
        body.extend_from_slice(&1u32.to_be_bytes()); // one tick apart
        full_box(b"stts", 0, 0, &body)
    };
    let sample_to_chunk = {
        let mut body = Vec::new();
        body.extend_from_slice(&1u32.to_be_bytes()); // one entry
        body.extend_from_slice(&1u32.to_be_bytes()); // the first chunk
        body.extend_from_slice(&count.to_be_bytes()); // holds every sample
        body.extend_from_slice(&1u32.to_be_bytes()); // of the first description
        full_box(b"stsc", 0, 0, &body)
    };
    let sample_sizes = {
        let frame = u32::try_from(frame).map_err(|_| error("a frame is larger than an index can name"))?;
        let mut body = Vec::new();
        body.extend_from_slice(&frame.to_be_bytes()); // every sample the same size
        body.extend_from_slice(&count.to_be_bytes());
        full_box(b"stsz", 0, 0, &body)
    };
    let chunk_offsets = {
        let mut body = Vec::new();
        body.extend_from_slice(&1u32.to_be_bytes()); // one chunk
        body.extend_from_slice(&chunk_offset.to_be_bytes());
        full_box(b"stco", 0, 0, &body)
    };
    let mut sample_table = Vec::new();
    sample_table.extend_from_slice(&sample_description);
    sample_table.extend_from_slice(&time_to_sample);
    sample_table.extend_from_slice(&sample_to_chunk);
    sample_table.extend_from_slice(&sample_sizes);
    sample_table.extend_from_slice(&chunk_offsets);
    let sample_table = boxed(b"stbl", &sample_table);
    let mut media_information = Vec::new();
    media_information.extend_from_slice(&video_header);
    media_information.extend_from_slice(&data_information);
    media_information.extend_from_slice(&sample_table);
    let media_information = boxed(b"minf", &media_information);
    let mut media = Vec::new();
    media.extend_from_slice(&media_header);
    media.extend_from_slice(&handler);
    media.extend_from_slice(&media_information);
    let media = boxed(b"mdia", &media);
    let mut track = Vec::new();
    track.extend_from_slice(&track_header);
    track.extend_from_slice(&media);
    let track = boxed(b"trak", &track);
    let mut movie_box = Vec::new();
    movie_box.extend_from_slice(&movie_header);
    movie_box.extend_from_slice(&track);
    let movie_box = boxed(b"moov", &movie_box);

    let mut out = Vec::with_capacity(ftyp.len() + mdat.len() + movie_box.len());
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&mdat);
    out.extend_from_slice(&movie_box);
    Ok(out)
}

/// The identity matrix every movie header carries.
const MATRIX: [u8; 36] = [
    0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // 1 0 0
    0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // 0 1 0
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, // 0 0 1
];

/// A box: its size, its kind and its payload.
fn boxed(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

/// The four bytes a full box begins with: its version and its flags.
fn full_header(version: u8, flags: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(4);
    out.push(version);
    out.extend_from_slice(&(flags & 0x00ff_ffff).to_be_bytes()[1..]);
    out
}

/// A **full** box: its version and flags, and its body.
fn full_box(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
    let mut payload = full_header(version, flags);
    payload.extend_from_slice(body);
    boxed(kind, &payload)
}

/// A **cursor** over the bytes of a file, bounded by all of them.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Cursor { bytes, at: 0 }
    }

    fn at_end(&self) -> bool {
        self.at >= self.bytes.len()
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let end =
            self.at.checked_add(count).ok_or_else(|| error("the file's length is not one a file has"))?;
        let slice =
            self.bytes.get(self.at..end).ok_or_else(|| error("the file ends in the middle of a box"))?;
        self.at = end;
        Ok(slice)
    }

    fn u16(&mut self) -> Result<u16, Error> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn skip(&mut self, count: usize) -> Result<(), Error> {
        self.take(count).map(|_| ())
    }

    /// One box header: its kind and its payload's length.
    fn header(&mut self) -> Result<([u8; 4], usize), Error> {
        let size = self.u32()?;
        let kind_bytes = self.take(4)?;
        let kind = [kind_bytes[0], kind_bytes[1], kind_bytes[2], kind_bytes[3]];
        let payload = match size {
            0 => self.bytes.len().saturating_sub(self.at),
            1 => {
                let large = self.take(8)?;
                let size = u64::from_be_bytes([
                    large[0], large[1], large[2], large[3], large[4], large[5], large[6], large[7],
                ]);
                let size = usize::try_from(size).map_err(|_| error("a box is larger than this machine"))?;
                size.checked_sub(16).ok_or_else(|| error("a box is smaller than its header"))?
            }
            size => {
                (size as usize).checked_sub(8).ok_or_else(|| error("a box is smaller than its header"))?
            }
        };
        if self.at.saturating_add(payload) > self.bytes.len() {
            return Err(error("a box reaches past the end of the file"));
        }
        Ok((kind, payload))
    }
}

/// A **movie** read back from an MP4 file.
///
/// The file must be an MP4 this crate's own writer could have written: an
/// `isom` brand, one video track, its samples under one `raw ` sample
/// entry, in one chunk.
pub fn read(bytes: &[u8]) -> Result<Movie, Error> {
    let mut cursor = Cursor::new(bytes);
    let mut brand_ok = false;
    let mut media_range: Option<(usize, usize)> = None;
    let mut movie_box: Option<&[u8]> = None;
    while !cursor.at_end() {
        let start = cursor.at;
        let (kind, payload) = cursor.header()?;
        let body_at = cursor.at;
        match &kind {
            b"ftyp" => {
                let major = cursor.take(4)?;
                if !matches!(major, b"isom" | b"iso2" | b"mp41" | b"mp42") {
                    return Err(error(format!(
                        "the file is not an MP4: its brand is `{}`",
                        String::from_utf8_lossy(major)
                    )));
                }
                brand_ok = true;
            }
            b"mdat" => {
                media_range = Some((body_at, payload));
            }
            b"moov" => {
                movie_box = bytes.get(body_at..body_at + payload);
            }
            _ => {}
        }
        cursor.at = body_at + payload;
        if cursor.at <= start {
            return Err(error("a box of no length: the file does not go forward"));
        }
    }
    if !brand_ok {
        return Err(error("the file is not an MP4: it has no brand"));
    }
    let Some(movie_box) = movie_box else {
        return Err(error("the file has no movie box"));
    };
    let (width, height, fps, sizes, offsets) = track_of(movie_box)?;
    if offsets.len() != 1 {
        return Err(error(format!(
            "the reader reads a movie in one chunk, and this one has {} chunks",
            offsets.len()
        )));
    }
    let Some((media_at, media_len)) = media_range else {
        return Err(error("the file has no media box"));
    };
    let end = media_at
        .checked_add(media_len)
        .ok_or_else(|| error("the media box reaches past the end of the file"))?;
    let media =
        bytes.get(media_at..end).ok_or_else(|| error("the media box reaches past the end of the file"))?;
    let at = offsets[0]
        .checked_sub(media_at as u64)
        .ok_or_else(|| error(format!("the chunk at {} is not inside the media box", offsets[0])))?
        as usize;
    let frame = frame_bytes(width, height)?;
    let mut frames = Vec::with_capacity(sizes.len());
    let mut position = at;
    for size in sizes {
        if size != frame {
            return Err(error(format!(
                "a sample is {size} bytes, and a frame of {width} by {height} is {frame} bytes"
            )));
        }
        let end = position.checked_add(size).ok_or_else(|| error("a sample reaches past the media box"))?;
        let pixels = media.get(position..end).ok_or_else(|| error("a sample reaches past the media box"))?;
        frames.push(pixels.to_vec());
        position = end;
    }
    Ok(Movie { width, height, fps, frames })
}

/// The video track of a movie box: its size, its rate and its samples.
///
/// The second value is one chunk offset for every chunk the track names,
/// and the third is the sizes of the samples.
type TrackFacts = (u32, u32, u32, Vec<usize>, Vec<u64>);

fn track_of(movie_box: &[u8]) -> Result<TrackFacts, Error> {
    let mut cursor = Cursor::new(movie_box);
    let mut tracks: Vec<&[u8]> = Vec::new();
    while !cursor.at_end() {
        let (kind, payload) = cursor.header()?;
        let at = cursor.at;
        if &kind == b"trak" {
            tracks.push(&movie_box[at..at + payload]);
        }
        cursor.at = at + payload;
    }
    for track in tracks {
        if let Some(facts) = video_track_of(track)? {
            return Ok(facts);
        }
    }
    Err(error("the movie has no video track"))
}

/// One track's facts, and `None` when the track is not a video one.
fn video_track_of(track: &[u8]) -> Result<Option<TrackFacts>, Error> {
    let mut cursor = Cursor::new(track);
    let mut media: Option<&[u8]> = None;
    while !cursor.at_end() {
        let (kind, payload) = cursor.header()?;
        let at = cursor.at;
        if &kind == b"mdia" {
            media = track.get(at..at + payload);
        }
        cursor.at = at + payload;
    }
    let Some(media) = media else {
        return Ok(None);
    };
    let mut cursor = Cursor::new(media);
    let mut timescale = 0u32;
    let mut handler = [0u8; 4];
    let mut table: Option<&[u8]> = None;
    while !cursor.at_end() {
        let (kind, payload) = cursor.header()?;
        let at = cursor.at;
        let body = media.get(at..at + payload).unwrap_or(&[]);
        match &kind {
            b"mdhd" => {
                let mut inner = Cursor::new(body);
                inner.skip(4)?;
                if payload >= 20 {
                    inner.skip(8)?;
                    timescale = inner.u32()?;
                }
            }
            b"hdlr" => {
                let mut inner = Cursor::new(body);
                inner.skip(8)?;
                let kind = inner.take(4)?;
                handler.copy_from_slice(kind);
            }
            b"minf" => {
                let mut inner = Cursor::new(body);
                while !inner.at_end() {
                    let (kind, payload) = inner.header()?;
                    let at = inner.at;
                    if &kind == b"stbl" {
                        table = body.get(at..at + payload);
                    }
                    inner.at = at + payload;
                }
            }
            _ => {}
        }
        cursor.at = at + payload;
    }
    if &handler != b"vide" {
        return Ok(None);
    }
    if timescale == 0 {
        return Err(error("the video track has no time base"));
    }
    let Some(table) = table else {
        return Err(error("the video track has no sample table"));
    };
    let mut cursor = Cursor::new(table);
    let mut sample_size = 0u32;
    let mut sample_count = 0usize;
    let mut sizes: Option<Vec<usize>> = None;
    let mut deltas: Vec<(u32, u32)> = Vec::new();
    let mut offsets: Option<Vec<u64>> = None;
    let mut entry_size = (0u16, 0u16);
    let mut entry_kind = [0u8; 4];
    while !cursor.at_end() {
        let (kind, payload) = cursor.header()?;
        let at = cursor.at;
        let body = table.get(at..at + payload).unwrap_or(&[]);
        let mut inner = Cursor::new(body);
        match &kind {
            b"stsd" => {
                inner.skip(4)?; // version and flags
                let count = inner.u32()?;
                if count != 1 {
                    return Err(error(format!(
                        "the reader reads a track of one sample description, and this one has {count}"
                    )));
                }
                let (kind, payload) = inner.header()?;
                entry_kind = kind;
                let entry = body.get(inner.at..inner.at + payload).unwrap_or(&[]);
                if &entry_kind == b"raw " {
                    // The visual sample entry: the width and the height
                    // are at 24 and 26, and the pixel order after it.
                    let mut fields = Cursor::new(entry);
                    fields.skip(24)?;
                    let width = fields.u16()?;
                    let height = fields.u16()?;
                    entry_size = (width, height);
                }
            }
            b"stts" => {
                inner.skip(4)?;
                let count = inner.u32()?;
                for _ in 0..count {
                    let samples = inner.u32()?;
                    let delta = inner.u32()?;
                    deltas.push((samples, delta));
                }
            }
            b"stsz" => {
                inner.skip(4)?;
                sample_size = inner.u32()?;
                sample_count = inner.u32()? as usize;
                if sample_size == 0 {
                    let mut list = Vec::with_capacity(sample_count.min(1_000_000));
                    for _ in 0..sample_count {
                        list.push(inner.u32()? as usize);
                    }
                    sizes = Some(list);
                }
            }
            b"stco" => {
                inner.skip(4)?;
                let count = inner.u32()?;
                let mut list = Vec::with_capacity(count.min(1_000_000) as usize);
                for _ in 0..count {
                    list.push(u64::from(inner.u32()?));
                }
                offsets = Some(list);
            }
            b"co64" => {
                inner.skip(4)?;
                let count = inner.u32()?;
                let mut list = Vec::with_capacity(count.min(1_000_000) as usize);
                for _ in 0..count {
                    let bytes = inner.take(8)?;
                    let value = u64::from_be_bytes([
                        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                    ]);
                    list.push(value);
                }
                offsets = Some(list);
            }
            _ => {}
        }
        cursor.at = at + payload;
    }
    if &entry_kind != b"raw " {
        return Err(error(format!(
            "the sample entry is `{}`, and the reader reads `raw `",
            String::from_utf8_lossy(&entry_kind)
        )));
    }
    if entry_size.0 == 0 || entry_size.1 == 0 {
        return Err(error("the video track says it has no size"));
    }
    if deltas.len() != 1 {
        return Err(error(format!(
            "the reader reads one time-to-sample entry, and this track has {}",
            deltas.len()
        )));
    }
    let (samples, delta) = deltas[0];
    if samples as usize != sample_count {
        return Err(error("the track's time table does not name its samples"));
    }
    if delta == 0 {
        return Err(error("the track's samples take no time"));
    }
    let fps = timescale / delta;
    if !timescale.is_multiple_of(delta) || fps == 0 {
        return Err(error(format!("the track's rate {timescale}/{delta} is not a whole number of frames")));
    }
    let sizes = match sizes {
        Some(list) => list,
        None => vec![sample_size as usize; sample_count],
    };
    let Some(offsets) = offsets else {
        return Err(error("the video track has no chunk offsets"));
    };
    Ok(Some((u32::from(entry_size.0), u32::from(entry_size.1), fps, sizes, offsets)))
}
