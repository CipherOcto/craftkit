//! `craftkit-au-abi` — the **AU ABI**, written down as shapes.
//!
//! # What this is
//!
//! AU — the Audio Unit — is a **published plugin format** of the
//! macOS audio stack: a binary contract that a host and a unit agree
//! on, described in public documentation. This crate writes that
//! contract down as **data** — the numbers a host asks a unit with,
//! the shape of a unit's own function table, and the shape of a block
//! of audio on the way through.
//!
//! It holds **no `unsafe` at all**, and that is the point of the
//! design: a binary contract is a set of shapes, and a set of shapes is
//! safe to write down. The unsafe is on the two sides of it — the host
//! that opens the bundle (`craftkit-au`) and the unit that exports the
//! symbols (`craftkit-au-fixture`).
//!
//! # Why the shapes are here and not in the host
//!
//! The host and the unit must agree on the **layout** of these
//! structs, byte for byte. If the host had its own copy and the unit
//! had another, the two would drift apart silently, and a mismatch
//! would be a crash in the middle of a render. So there is **one** copy
//! of the shapes, and both sides use it.
//!
//! # The four-character codes
//!
//! AU says what a thing is with **four characters** packed into a
//! number: `aufx` for an effect, `appl` for Apple. The codes here are
//! written out as the characters they are, because a number is not
//! readable and a code is a name.
//!
//! # The properties
//!
//! A unit is asked about itself with a **property**: a number that
//! says what is wanted, a **scope** that says where, and an
//! **element** that says which one. The scope is the interesting one:
//! the same property id means different things on the input, on the
//! output and on the unit as a whole.
//!
//! # The tree's own dialect
//!
//! The shapes are written from the published specification, and they are
//! **this tree's dialect** of it. The fixture exports the symbols and a
//! marker symbol of the tree's own beside them ([`DIALECT_SYMBOL`]), and
//! the host refuses a bundle that does not carry the marker **before** it
//! resolves or calls anything else in it: a third-party AU is refused by
//! name, and this tree does not promise to host one.
//!
//! # The audio
//!
//! A block of audio is a **buffer list**: a count and the buffers
//! themselves, each with the address of its samples. The format's list
//! is variable in length — the count says how many there are — and this
//! shape holds **two**, because the kit drives one bus in and one bus
//! out. A bound is not negotiable and a shape is (§9 of the kit's
//! decisions): the tree says what it can carry and refuses the rest.
//!
//! # What is **not** here
//!
//! - **The component manager.** Finding a unit and making an instance
//!   of it is the **platform's** job on macOS, and it is not in this
//!   shape. The tree has no component manager, so the tree's own
//!   fixture hands out an instance through [`INSTANCE_SYMBOL`] — a
//!   name of **this tree's own**, in this tree's own namespace, and
//!   not one of the format's.
//! - **The strings.** Several of the format's properties answer with a
//!   **CoreFoundation string**, and CoreFoundation is the platform's.
//!   The names of a unit and of its parameters are therefore not in
//!   this shape: a program that wants them reads them where the
//!   platform has them.
//!
//! # The tree's own portable class-info
//!
//! The format's class-info ([`PROPERTY_CLASS_INFO`]) is a CoreFoundation
//! property list, and this tree has no CoreFoundation. So the tree defines
//! a **portable serialization** of the same information — the unit's type,
//! subtype, manufacturer, version and name, its two stream formats, its
//! maximum frames and its parameter values keyed by UTF-8 name — and one
//! **property of its own** that carries it:
//! [`PROPERTY_PORTABLE_CLASS_INFO`], a four-character code of this tree's
//! namespace (`ckci`). A unit that speaks this property can remember
//! itself in a document without the platform's types: [`ClassInfo::encode`]
//! writes the bytes and [`ClassInfo::decode`] reads them, both with a
//! bound on every length and a refusal for anything outside the shapes.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use std::os::raw::c_void;

/// An **OSType**: four characters packed into a number.
///
/// The format says what a thing is with four characters, and the number
/// is how they travel.
pub type OSType = u32;

/// The type of a unit that **changes** the audio.
pub const TYPE_EFFECT: OSType = fourcc(b"aufx");

/// The type of a unit that **produces** the audio.
pub const TYPE_OUTPUT: OSType = fourcc(b"auou");

/// The type of a unit that is a **music device**.
pub const TYPE_MUSIC_DEVICE: OSType = fourcc(b"aumu");

/// The type of a unit that **converts** a format.
pub const TYPE_FORMAT_CONVERTER: OSType = fourcc(b"aufc");

/// The subtype of a unit that does **whatever it is told**.
pub const SUBTYPE_UNIVERSAL: OSType = fourcc(b"univ");

/// The subtype of a unit that is a **generic output**.
pub const SUBTYPE_GENERIC_OUTPUT: OSType = fourcc(b"genr");

/// The subtype of a unit that is a **dynamic gain**.
pub const SUBTYPE_DYNAMIC_GAIN: OSType = fourcc(b"dyng");

/// The manufacturer that is **Apple**.
pub const MANUFACTURER_APPLE: OSType = fourcc(b"appl");

/// The manufacturer that is **this tree**.
pub const MANUFACTURER_CRAFTKIT: OSType = fourcc(b"ckit");

/// The format of the samples: **linear PCM**.
pub const FORMAT_LINEAR_PCM: OSType = fourcc(b"lpcm");

/// The name of the property that says what a unit **is**.
///
/// In the format this property is a CoreFoundation property list, and this
/// tree has no CoreFoundation: the portable property below is the tree's
/// own answer.
pub const PROPERTY_CLASS_INFO: u32 = 0;

/// The name of **this tree's** portable class-info property.
///
/// It is not one of the format's property ids: the format's own
/// [`PROPERTY_CLASS_INFO`] is a CoreFoundation property list, and the tree
/// carries the same facts in its own portable bytes. The id is a
/// four-character code in this tree's namespace (`ckci`), and the value is
/// [`ClassInfo::encode`]'s bytes, read and written on the global scope at
/// the master element.
pub const PROPERTY_PORTABLE_CLASS_INFO: u32 = fourcc(b"ckci");

/// The most bytes a class-info **name** may take.
///
/// A name is UTF-8 and bounded: a unit whose name is longer than this is
/// refused rather than cut, because a cut name is a different name.
pub const MAX_AU_CLASS_NAME_BYTES: usize = 64;

/// The most bytes a **parameter name** in a class info may take.
///
/// The same rule as the unit's own name: a name is refused, not cut.
pub const MAX_AU_PARAMETER_NAME_BYTES: usize = 32;

/// The most **parameters** a portable class info may carry.
///
/// A class info is a document payload, and a payload with an unbounded
/// list is a payload that grows without limit.
pub const MAX_AU_CLASS_PARAMETERS: usize = 64;

/// The most bytes a **portable class info** may take.
///
/// The serialization is bounded by construction: a fixed header, one
/// bounded name, and at most [`MAX_AU_CLASS_PARAMETERS`] parameters of a
/// bounded size — the largest one is 4 072 bytes. This number is the room
/// a host reads a property with, and a unit that says more is refused.
pub const MAX_AU_CLASS_INFO_BYTES: usize = 4096;

/// The most **samples** one block of audio may hold.
///
/// The kit has no audio thread, and a block here is a measurement rather
/// than a stream: the limit is the tree's own.
pub const MAX_AU_BLOCK_SAMPLES: usize = 64 * 1024;

/// The name of the property that says the **rate** a unit works at.
pub const PROPERTY_SAMPLE_RATE: u32 = 2;

/// The name of the property that says the **shape** of the audio.
pub const PROPERTY_STREAM_FORMAT: u32 = 8;

/// The name of the property that says how many frames a unit takes in
/// **one** slice.
pub const PROPERTY_MAXIMUM_FRAMES_PER_SLICE: u32 = 16;

/// The name of the property that holds the **last error**.
pub const PROPERTY_LAST_RENDER_ERROR: u32 = 22;

/// The name of the property that says how many **parameters** a unit
/// holds.
pub const PROPERTY_PARAMETER_LIST: u32 = 4102;

/// The scope of a property that is about the unit **as a whole**.
pub const SCOPE_GLOBAL: u32 = 0;

/// The scope of a property that is about the **input**.
pub const SCOPE_INPUT: u32 = 1;

/// The scope of a property that is about the **output**.
pub const SCOPE_OUTPUT: u32 = 2;

/// The element that is the unit's **master**.
pub const ELEMENT_MASTER: u32 = 0;

/// The name of the exported symbol that reads a property.
pub const GET_PROPERTY_SYMBOL: &str = "AudioUnitGetProperty";

/// The name of the exported symbol that writes a property.
pub const SET_PROPERTY_SYMBOL: &str = "AudioUnitSetProperty";

/// The name of the exported symbol that sets a unit up.
pub const INITIALIZE_SYMBOL: &str = "AudioUnitInitialize";

/// The name of the exported symbol that takes a unit down.
pub const UNINITIALIZE_SYMBOL: &str = "AudioUnitUninitialize";

/// The name of the exported symbol that puts a unit back as it was.
pub const RESET_SYMBOL: &str = "AudioUnitReset";

/// The name of the exported symbol that renders a block.
pub const RENDER_SYMBOL: &str = "AudioUnitRender";

/// The name of **this tree's** symbol that hands out an instance.
///
/// It is not one of the format's: the format's own way of making an
/// instance is the platform's **component manager**, and this tree has
/// none. The name is in this tree's namespace so that it cannot be
/// mistaken for the format's own.
pub const INSTANCE_SYMBOL: &str = "craftkit_au_instance";

/// The symbol a **craftkit-dialect** AU unit exports beside the other
/// symbols.
///
/// The published format has no such symbol. The host looks for it
/// **before** it resolves or calls anything else in the bundle: a bundle
/// that does not carry it is a binary of another dialect, and is refused
/// rather than read.
pub const DIALECT_SYMBOL: &str = "craftkit_au_dialect";

/// What the dialect symbol holds: sixteen bytes naming this tree's dialect.
pub const DIALECT_MARKER: [u8; 16] = *b"craftkit-au-1.0\0";

/// Whether bytes are this dialect's marker.
pub fn is_dialect_marker(bytes: &[u8]) -> bool {
    bytes == &DIALECT_MARKER[..]
}

/// Four characters packed into a number.
pub const fn fourcc(code: &[u8; 4]) -> OSType {
    ((code[0] as u32) << 24) | ((code[1] as u32) << 16) | ((code[2] as u32) << 8) | (code[3] as u32)
}

/// Four characters out of a number.
pub fn characters(code: OSType) -> String {
    let bytes =
        [(code >> 24) as u8, ((code >> 16) & 0xff) as u8, ((code >> 8) & 0xff) as u8, (code & 0xff) as u8];
    String::from_utf8_lossy(&bytes).into_owned()
}

/// What a unit says the audio **is**: its rate, its shape and its
/// channels.
///
/// The numbers are in the format's order, and the sizes are the
/// format's: this struct is a promise about bytes and not about
/// memory.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct StreamFormat {
    /// The rate, in cycles a second.
    pub sample_rate: f64,
    /// What the samples are: [`FORMAT_LINEAR_PCM`] and the rest.
    pub format_id: u32,
    /// What the samples are made of, in flags.
    pub format_flags: u32,
    /// How many bytes a packet takes.
    pub bytes_per_packet: u32,
    /// How many frames a packet holds.
    pub frames_per_packet: u32,
    /// How many bytes a frame takes.
    pub bytes_per_frame: u32,
    /// How many channels a frame has.
    pub channels_per_frame: u32,
    /// How many bits a channel takes.
    pub bits_per_channel: u32,
    /// The format's own reserved field.
    pub reserved: u32,
}

impl StreamFormat {
    /// A **linear PCM** format at a rate, with so many channels.
    pub fn pcm(sample_rate: f64, channels: u32) -> StreamFormat {
        StreamFormat {
            sample_rate,
            format_id: FORMAT_LINEAR_PCM,
            format_flags: 0,
            bytes_per_packet: 4 * channels,
            frames_per_packet: 1,
            bytes_per_frame: 4 * channels,
            channels_per_frame: channels,
            bits_per_channel: 32,
            reserved: 0,
        }
    }
}

/// **One parameter** of a unit, in the tree's portable class info.
///
/// A parameter is named by a **UTF-8 name**, because the format's own
/// names are CoreFoundation strings and this tree carries its own. Its
/// value and range are finite numbers, and a value outside the range is
/// refused rather than clamped.
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterInfo {
    /// The format's parameter id.
    pub id: u32,
    /// The parameter's name: the name a person and a command use.
    pub name: String,
    /// What it is set to.
    pub value: f64,
    /// The smallest value it takes.
    pub min: f64,
    /// The largest value it takes.
    pub max: f64,
}

impl ParameterInfo {
    /// The parameter is **coherent**, or the reason it is not.
    fn check(&self) -> Result<(), String> {
        if self.name.is_empty() {
            return Err("a parameter has a name".to_string());
        }
        if self.name.len() > MAX_AU_PARAMETER_NAME_BYTES {
            return Err(format!(
                "the parameter name is {} bytes, and a name may be at most {MAX_AU_PARAMETER_NAME_BYTES}",
                self.name.len()
            ));
        }
        if !self.min.is_finite() || !self.max.is_finite() || !self.value.is_finite() {
            return Err(format!("the parameter `{}` has a number that is not finite", self.name));
        }
        if self.min > self.max {
            return Err(format!(
                "the parameter `{}` has its minimum {} above its maximum {}",
                self.name, self.min, self.max
            ));
        }
        if self.value < self.min || self.value > self.max {
            return Err(format!(
                "the parameter `{}` is {} and its range is {} to {}",
                self.name, self.value, self.min, self.max
            ));
        }
        Ok(())
    }
}

/// The **portable class info** of a unit: who it is, its audio shape, and
/// its parameters.
///
/// This is the tree's own serialization of the facts the format carries
/// in `kAudioUnitProperty_ClassInfo`. It is written out in
/// [`ClassInfo::encode`] as little-endian bytes with a fixed header and
/// bounded variable parts, and read back by [`ClassInfo::decode`] with
/// every length checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassInfo {
    /// The unit's type: [`TYPE_EFFECT`] and the rest.
    pub unit_type: OSType,
    /// The unit's subtype.
    pub unit_subtype: OSType,
    /// Who made it.
    pub manufacturer: OSType,
    /// Its version.
    pub version: u32,
    /// Its name: UTF-8, at most [`MAX_AU_CLASS_NAME_BYTES`] bytes.
    pub name: String,
    /// The shape of the audio it takes.
    pub input: StreamFormat,
    /// The shape of the audio it gives.
    pub output: StreamFormat,
    /// Its parameters, at most [`MAX_AU_CLASS_PARAMETERS`].
    pub parameters: Vec<ParameterInfo>,
}

/// The header of the portable class info: the fixed bytes before the name.
///
/// One version byte, one name-length byte, two reserved bytes, five 32-bit
/// numbers, and the two forty-byte stream formats: one hundred and four
/// bytes.
pub const CLASS_INFO_HEADER: usize = 104;

impl ClassInfo {
    /// The class info as **portable bytes**.
    ///
    /// The layout is little-endian and fixed: one version byte (1), the
    /// name's length in bytes, two reserved bytes (zero), the type, the
    /// subtype, the manufacturer and the version as four 32-bit numbers,
    /// the parameter count as a 32-bit number, the input and the output
    /// format as two forty-byte records, the name's UTF-8 bytes, and then
    /// each parameter as its id, its minimum, its maximum, its value, its
    /// name's length and its name.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        if self.name.is_empty() {
            return Err("a class info has a name".to_string());
        }
        if self.name.len() > MAX_AU_CLASS_NAME_BYTES {
            return Err(format!(
                "the unit name is {} bytes, and a name may be at most {MAX_AU_CLASS_NAME_BYTES}",
                self.name.len()
            ));
        }
        if self.parameters.len() > MAX_AU_CLASS_PARAMETERS {
            return Err(format!(
                "the unit has {} parameters, and a portable class info holds at most \
                 {MAX_AU_CLASS_PARAMETERS}",
                self.parameters.len()
            ));
        }
        check_format(&self.input, "the input format")?;
        check_format(&self.output, "the output format")?;
        for (index, parameter) in self.parameters.iter().enumerate() {
            parameter.check()?;
            if self.parameters[..index].iter().any(|earlier| earlier.name == parameter.name) {
                return Err(format!("the parameter name `{}` is said twice", parameter.name));
            }
            if self.parameters[..index].iter().any(|earlier| earlier.id == parameter.id) {
                return Err(format!("the parameter id {} is said twice", parameter.id));
            }
        }
        let mut out = Vec::new();
        out.push(1);
        out.push(self.name.len() as u8);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&self.unit_type.to_le_bytes());
        out.extend_from_slice(&self.unit_subtype.to_le_bytes());
        out.extend_from_slice(&self.manufacturer.to_le_bytes());
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&(self.parameters.len() as u32).to_le_bytes());
        put_format(&mut out, &self.input);
        put_format(&mut out, &self.output);
        out.extend_from_slice(self.name.as_bytes());
        for parameter in &self.parameters {
            out.extend_from_slice(&parameter.id.to_le_bytes());
            out.extend_from_slice(&parameter.min.to_le_bytes());
            out.extend_from_slice(&parameter.max.to_le_bytes());
            out.extend_from_slice(&parameter.value.to_le_bytes());
            out.push(parameter.name.len() as u8);
            out.extend_from_slice(parameter.name.as_bytes());
        }
        if out.len() > MAX_AU_CLASS_INFO_BYTES {
            return Err(format!(
                "the class info is {} bytes, and a portable class info is at most \
                 {MAX_AU_CLASS_INFO_BYTES}",
                out.len()
            ));
        }
        Ok(out)
    }

    /// The class info from **portable bytes**.
    pub fn decode(bytes: &[u8]) -> Result<ClassInfo, String> {
        if bytes.len() < CLASS_INFO_HEADER {
            return Err(format!("a class info is at least {CLASS_INFO_HEADER} bytes"));
        }
        if bytes.len() > MAX_AU_CLASS_INFO_BYTES {
            return Err(format!(
                "the class info is {} bytes, and a portable class info is at most \
                 {MAX_AU_CLASS_INFO_BYTES}",
                bytes.len()
            ));
        }
        let mut reader = Reader { bytes, at: 0 };
        let version = reader.take(1)?.first().copied().unwrap_or(0);
        if version != 1 {
            return Err(format!("the class info format is version {version}, and this tree reads 1"));
        }
        let name_len = reader.take(1)?.first().copied().unwrap_or(0) as usize;
        if name_len == 0 {
            return Err("a class info has a name".to_string());
        }
        if name_len > MAX_AU_CLASS_NAME_BYTES {
            return Err(format!(
                "the unit name is {name_len} bytes, and a name may be at most {MAX_AU_CLASS_NAME_BYTES}"
            ));
        }
        let reserved = u16::from_le_bytes(reader.take(2)?.try_into().unwrap_or([0; 2]));
        if reserved != 0 {
            return Err(format!("the class info's reserved field is {reserved}, and it is zero"));
        }
        let unit_type = reader.u32()?;
        let unit_subtype = reader.u32()?;
        let manufacturer = reader.u32()?;
        let version = reader.u32()?;
        let parameter_count = reader.u32()? as usize;
        if parameter_count > MAX_AU_CLASS_PARAMETERS {
            return Err(format!(
                "the unit has {parameter_count} parameters, and a portable class info holds at most \
                 {MAX_AU_CLASS_PARAMETERS}"
            ));
        }
        let input = reader.format("the input format")?;
        let output = reader.format("the output format")?;
        let name = std::str::from_utf8(reader.take(name_len)?)
            .map_err(|_| "the unit name is not UTF-8".to_string())?
            .to_string();
        let mut parameters: Vec<ParameterInfo> = Vec::with_capacity(parameter_count);
        for _ in 0..parameter_count {
            let id = reader.u32()?;
            let min = reader.f64()?;
            let max = reader.f64()?;
            let value = reader.f64()?;
            let param_name_len = reader.take(1)?.first().copied().unwrap_or(0) as usize;
            if param_name_len == 0 {
                return Err("a parameter has a name".to_string());
            }
            if param_name_len > MAX_AU_PARAMETER_NAME_BYTES {
                return Err(format!(
                    "a parameter name is {param_name_len} bytes, and a name may be at most \
                     {MAX_AU_PARAMETER_NAME_BYTES}"
                ));
            }
            let param_name = std::str::from_utf8(reader.take(param_name_len)?)
                .map_err(|_| "a parameter name is not UTF-8".to_string())?
                .to_string();
            let parameter = ParameterInfo { id, name: param_name, value, min, max };
            parameter.check()?;
            if parameters.iter().any(|earlier| earlier.name == parameter.name) {
                return Err(format!("the parameter name `{}` is said twice", parameter.name));
            }
            if parameters.iter().any(|earlier| earlier.id == parameter.id) {
                return Err(format!("the parameter id {} is said twice", parameter.id));
            }
            parameters.push(parameter);
        }
        if reader.at != bytes.len() {
            return Err(format!(
                "the class info has {} bytes after the last parameter",
                bytes.len() - reader.at
            ));
        }
        Ok(ClassInfo { unit_type, unit_subtype, manufacturer, version, name, input, output, parameters })
    }
}

/// A stream format is **portable**: linear PCM, thirty-two-bit float, with
/// a positive finite rate and a positive number of channels.
fn check_format(format: &StreamFormat, what: &str) -> Result<(), String> {
    if format.format_id != FORMAT_LINEAR_PCM {
        return Err(format!("{what} is not linear PCM: the format is {}", characters(format.format_id)));
    }
    if !format.sample_rate.is_finite() || format.sample_rate <= 0.0 {
        return Err(format!("{what} has a rate of {}, and a rate is a positive number", format.sample_rate));
    }
    if format.channels_per_frame == 0 {
        return Err(format!("{what} has no channels"));
    }
    if format.bits_per_channel != 32 {
        return Err(format!(
            "{what} is {} bits a channel, and the tree carries thirty-two",
            format.bits_per_channel
        ));
    }
    if format.bytes_per_frame != format.channels_per_frame.saturating_mul(4) {
        return Err(format!(
            "{what} says {} bytes a frame for {} channels",
            format.bytes_per_frame, format.channels_per_frame
        ));
    }
    Ok(())
}

/// A stream format appended to the portable bytes.
fn put_format(out: &mut Vec<u8>, format: &StreamFormat) {
    out.extend_from_slice(&format.sample_rate.to_le_bytes());
    out.extend_from_slice(&format.format_id.to_le_bytes());
    out.extend_from_slice(&format.format_flags.to_le_bytes());
    out.extend_from_slice(&format.bytes_per_packet.to_le_bytes());
    out.extend_from_slice(&format.frames_per_packet.to_le_bytes());
    out.extend_from_slice(&format.bytes_per_frame.to_le_bytes());
    out.extend_from_slice(&format.channels_per_frame.to_le_bytes());
    out.extend_from_slice(&format.bits_per_channel.to_le_bytes());
    out.extend_from_slice(&format.reserved.to_le_bytes());
}

/// A bounded reader over the portable bytes: every read is checked, and a
/// read past the end is a refusal rather than a panic.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    /// The next `count` bytes, or a refusal.
    fn take(&mut self, count: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(count).ok_or_else(|| "the class info is too long".to_string())?;
        let slice =
            self.bytes.get(self.at..end).ok_or_else(|| "the class info ends in the middle".to_string())?;
        self.at = end;
        Ok(slice)
    }

    /// The next 32-bit little-endian number.
    fn u32(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;
        let array: [u8; 4] = bytes.try_into().map_err(|_| "the class info has a short number".to_string())?;
        Ok(u32::from_le_bytes(array))
    }

    /// The next 64-bit little-endian number.
    fn f64(&mut self) -> Result<f64, String> {
        let bytes = self.take(8)?;
        let array: [u8; 8] = bytes.try_into().map_err(|_| "the class info has a short number".to_string())?;
        Ok(f64::from_le_bytes(array))
    }

    /// The next stream format.
    fn format(&mut self, what: &str) -> Result<StreamFormat, String> {
        let sample_rate = self.f64()?;
        let format_id = self.u32()?;
        let format_flags = self.u32()?;
        let bytes_per_packet = self.u32()?;
        let frames_per_packet = self.u32()?;
        let bytes_per_frame = self.u32()?;
        let channels_per_frame = self.u32()?;
        let bits_per_channel = self.u32()?;
        let reserved = self.u32()?;
        let format = StreamFormat {
            sample_rate,
            format_id,
            format_flags,
            bytes_per_packet,
            frames_per_packet,
            bytes_per_frame,
            channels_per_frame,
            bits_per_channel,
            reserved,
        };
        check_format(&format, what)?;
        Ok(format)
    }
}

/// **One buffer** of audio: the address of a channel's samples.
///
/// The count of bytes is the unit's own: it says how much is there, so
/// that a unit that writes less than it was given is visible.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct AudioBuffer {
    /// How many channels the buffer holds.
    pub number_channels: u32,
    /// How many bytes the samples take.
    pub data_byte_size: u32,
    /// The samples themselves.
    pub data: *mut c_void,
}

/// The **buffers** of one render call.
///
/// The format's list is variable in length — the count says how many
/// there are — and this shape holds **two**, because the kit drives
/// one bus in and one bus out. The count is still the format's, and a
/// unit that is asked for more is refused by the host before the call.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct AudioBufferList {
    /// How many buffers there are.
    pub number_buffers: u32,
    /// The buffers themselves.
    pub buffers: [AudioBuffer; 2],
}

impl AudioBufferList {
    /// A list with room for two buffers.
    pub fn empty() -> AudioBufferList {
        AudioBufferList {
            number_buffers: 0,
            buffers: [
                AudioBuffer { number_channels: 0, data_byte_size: 0, data: std::ptr::null_mut() },
                AudioBuffer { number_channels: 0, data_byte_size: 0, data: std::ptr::null_mut() },
            ],
        }
    }
}

/// The signature of the symbol that reads a property.
pub type GetProperty = extern "C" fn(*mut c_void, u32, u32, u32, *mut c_void, *mut u32) -> Status;

/// The signature of the symbol that writes a property.
pub type SetProperty = extern "C" fn(*mut c_void, u32, u32, u32, *const c_void, u32) -> Status;

/// The signature of the symbol that sets a unit up.
pub type Initialize = extern "C" fn(*mut c_void) -> Status;

/// The signature of the symbol that takes a unit down.
pub type Uninitialize = extern "C" fn(*mut c_void) -> Status;

/// The signature of the symbol that puts a unit back as it was.
pub type Reset = extern "C" fn(*mut c_void, u32, u32) -> Status;

/// The signature of the symbol that renders a block.
pub type Render = extern "C" fn(*mut c_void, *mut u32, *mut AudioBufferList) -> Status;

/// The signature of **this tree's** symbol that hands out an instance.
pub type MakeInstance = extern "C" fn() -> *mut c_void;

/// What went wrong, in the format's own number.
pub type Status = i32;

/// The status of a call that **worked**.
pub const STATUS_OK: Status = 0;

/// The status of a call that was **refused**: the unit did not do it.
pub const STATUS_ERROR: Status = -10868;

/// The scope of a **reset**: the unit as a whole.
pub const RESET_SCOPE_GLOBAL: u32 = 0;

/// The element of a **reset**: the unit's master.
pub const RESET_ELEMENT_MASTER: u32 = 0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialect marker is the tree's own symbol and bytes, and only its
    /// own bytes match.
    #[test]
    fn the_dialect_marker_is_the_trees_own() {
        assert_eq!(DIALECT_SYMBOL, "craftkit_au_dialect", "the marker is found by name");
        assert_eq!(DIALECT_MARKER.len(), 16, "the marker is sixteen bytes");
        assert!(is_dialect_marker(&DIALECT_MARKER), "its own bytes match");
        assert!(!is_dialect_marker(&DIALECT_MARKER[..15]), "a short marker does not");
        assert!(!is_dialect_marker(b"another-dialect"), "and neither does another dialect");
    }

    /// The four characters are **packed in order**, and come back the
    /// same way.
    #[test]
    fn the_four_characters_are_packed_in_order() {
        assert_eq!(TYPE_EFFECT, fourcc(b"aufx"), "the effect type");
        assert_eq!(characters(TYPE_EFFECT), "aufx", "and it comes back");
        assert_eq!(characters(MANUFACTURER_CRAFTKIT), "ckit", "and so does the tree's own");
    }

    /// A four-character code is **four bytes**.
    #[test]
    fn a_four_character_code_is_four_bytes() {
        assert_eq!(std::mem::size_of::<OSType>(), 4, "the code is a number");
    }

    /// The stream format is the format's **layout**: four numbers, a
    /// double, and the reserved field.
    #[test]
    fn the_stream_format_is_the_formats_layout() {
        let format = StreamFormat::pcm(48_000.0, 2);
        assert_eq!(std::mem::size_of::<StreamFormat>(), 40, "the fields, in order");
        assert_eq!(format.sample_rate, 48_000.0, "the rate is a double");
        assert_eq!(format.format_id, FORMAT_LINEAR_PCM, "the samples are linear PCM");
        assert_eq!(format.channels_per_frame, 2, "and there are two channels");
        assert_eq!(format.bytes_per_frame, 8, "so a frame is eight bytes");
    }

    /// The buffer list holds **two** buffers, and the count is the
    /// format's.
    #[test]
    fn the_buffer_list_holds_two_buffers() {
        let list = AudioBufferList::empty();
        assert_eq!(std::mem::size_of::<AudioBufferList>(), 4 + 4 + 2 * 16, "a count, a pad and two buffers");
        assert_eq!(list.number_buffers, 0, "and none there yet");
    }

    /// The property ids are the format's, and the scopes are the
    /// format's.
    #[test]
    fn the_properties_are_the_formats() {
        assert_eq!(PROPERTY_SAMPLE_RATE, 2, "the rate");
        assert_eq!(PROPERTY_STREAM_FORMAT, 8, "the shape");
        assert_eq!(PROPERTY_MAXIMUM_FRAMES_PER_SLICE, 16, "the slice");
        assert_eq!(SCOPE_GLOBAL, 0, "the whole unit");
        assert_eq!(SCOPE_INPUT, 1, "the input");
        assert_eq!(SCOPE_OUTPUT, 2, "the output");
        assert_ne!(SCOPE_INPUT, SCOPE_OUTPUT, "and the two are not the same");
        assert_eq!(PROPERTY_PORTABLE_CLASS_INFO, fourcc(b"ckci"), "the tree's own portable class info");
    }

    /// A class info to round-trip.
    fn sample() -> ClassInfo {
        ClassInfo {
            unit_type: TYPE_EFFECT,
            unit_subtype: SUBTYPE_DYNAMIC_GAIN,
            manufacturer: MANUFACTURER_CRAFTKIT,
            version: 1,
            name: "Craftkit Reference AU".to_string(),
            input: StreamFormat::pcm(48_000.0, 1),
            output: StreamFormat::pcm(48_000.0, 1),
            parameters: vec![ParameterInfo {
                id: 0,
                name: "gain".to_string(),
                value: 1.0,
                min: 0.0,
                max: 2.0,
            }],
        }
    }

    /// The class info goes out as bytes and comes back **the same**.
    #[test]
    fn a_class_info_round_trips() {
        let info = sample();
        let bytes = info.encode().expect("the class info encodes");
        assert_eq!(
            bytes.len(),
            CLASS_INFO_HEADER + info.name.len() + 29 + 4,
            "the header, the name and the parameter"
        );
        let back = ClassInfo::decode(&bytes).expect("the class info decodes");
        assert_eq!(back, info, "the class info is what went in");
    }

    /// A class info that is not there, or is cut, is **refused**.
    #[test]
    fn a_cut_class_info_is_refused() {
        let bytes = sample().encode().expect("it encodes");
        for cut in [0, 1, CLASS_INFO_HEADER, bytes.len() - 1] {
            assert!(ClassInfo::decode(&bytes[..cut]).is_err(), "a class info cut to {cut} bytes decodes");
        }
    }

    /// The version and the reserved field are checked.
    #[test]
    fn a_class_info_of_another_version_is_refused() {
        let mut changed = sample().encode().expect("it encodes");
        changed[0] = 2;
        let error = ClassInfo::decode(&changed).expect_err("version 2 is not read");
        assert!(error.contains("version 2"), "{error}");
        let mut changed = sample().encode().expect("it encodes");
        changed[2] = 1;
        assert!(ClassInfo::decode(&changed).is_err(), "a reserved field that is not zero decodes");
    }

    /// Bytes after the last parameter are **trailing garbage**, and refused.
    #[test]
    fn trailing_bytes_are_refused() {
        let mut bytes = sample().encode().expect("it encodes");
        bytes.push(0);
        let error = ClassInfo::decode(&bytes).expect_err("a trailing byte is refused");
        assert!(error.contains("after the last parameter"), "{error}");
    }

    /// A name that is not UTF-8 is refused.
    #[test]
    fn a_name_that_is_not_utf8_is_refused() {
        let mut bytes = sample().encode().expect("it encodes");
        let at = CLASS_INFO_HEADER;
        bytes[at] = 0xff;
        let error = ClassInfo::decode(&bytes).expect_err("a byte of 0xff is not UTF-8");
        assert!(error.contains("UTF-8"), "{error}");
    }

    /// The unit's own name is bounded by **MAX_AU_CLASS_NAME_BYTES**.
    #[test]
    fn a_unit_name_past_the_bound_is_refused() {
        let mut info = sample();
        info.name = "n".repeat(MAX_AU_CLASS_NAME_BYTES);
        assert!(info.encode().is_ok(), "a name at the bound encodes");
        info.name = "n".repeat(MAX_AU_CLASS_NAME_BYTES + 1);
        let error = info.encode().expect_err("a name past the bound is refused");
        assert!(error.contains(&MAX_AU_CLASS_NAME_BYTES.to_string()), "{error}");
    }

    /// A parameter name is bounded by **MAX_AU_PARAMETER_NAME_BYTES**.
    #[test]
    fn a_parameter_name_past_the_bound_is_refused() {
        let mut info = sample();
        info.parameters[0].name = "p".repeat(MAX_AU_PARAMETER_NAME_BYTES);
        assert!(info.encode().is_ok(), "a parameter name at the bound encodes");
        info.parameters[0].name = "p".repeat(MAX_AU_PARAMETER_NAME_BYTES + 1);
        let error = info.encode().expect_err("a parameter name past the bound is refused");
        assert!(error.contains(&MAX_AU_PARAMETER_NAME_BYTES.to_string()), "{error}");
    }

    /// There are at most **MAX_AU_CLASS_PARAMETERS** parameters, and the
    /// largest allowed class info fits in **MAX_AU_CLASS_INFO_BYTES**.
    #[test]
    fn the_parameter_count_and_the_whole_class_info_are_bounded() {
        let mut info = sample();
        info.name = "n".repeat(MAX_AU_CLASS_NAME_BYTES);
        let most = MAX_AU_CLASS_PARAMETERS;
        info.parameters = (0..most)
            .map(|index| ParameterInfo {
                id: index as u32,
                name: format!("p{index}"),
                value: 0.5,
                min: 0.0,
                max: 1.0,
            })
            .collect();
        let bytes = info.encode().expect("the largest class info encodes");
        assert!(bytes.len() <= MAX_AU_CLASS_INFO_BYTES, "{} bytes fits", bytes.len());
        assert_eq!(ClassInfo::decode(&bytes).expect("it decodes"), info, "and round-trips");

        info.parameters.push(ParameterInfo {
            id: 999,
            name: "extra".to_string(),
            value: 0.5,
            min: 0.0,
            max: 1.0,
        });
        let error = info.encode().expect_err("one parameter too many is refused");
        assert!(error.contains(&MAX_AU_CLASS_PARAMETERS.to_string()), "{error}");

        let too_long = vec![0u8; MAX_AU_CLASS_INFO_BYTES + 1];
        let error = ClassInfo::decode(&too_long).expect_err("a class info past the bound is refused");
        assert!(error.contains(&MAX_AU_CLASS_INFO_BYTES.to_string()), "{error}");
    }

    /// A parameter outside its range is **refused, not clamped**.
    #[test]
    fn a_parameter_outside_its_range_is_refused() {
        let mut info = sample();
        info.parameters[0].value = 3.0;
        let error = info.encode().expect_err("3.0 is past the maximum 2.0");
        assert!(error.contains("range"), "{error}");
        info.parameters[0].value = -1.0;
        assert!(info.encode().is_err(), "-1.0 is below the minimum 0.0");
        info.parameters[0].min = 3.0;
        info.parameters[0].max = 2.0;
        info.parameters[0].value = 2.5;
        assert!(info.encode().is_err(), "a minimum above a maximum is refused");
    }

    /// A parameter name or id said twice is refused: a name addresses one
    /// parameter.
    #[test]
    fn a_parameter_said_twice_is_refused() {
        let mut info = sample();
        info.parameters.push(info.parameters[0].clone());
        assert!(info.encode().is_err(), "the same parameter twice is refused");
        let mut info = sample();
        let mut second = info.parameters[0].clone();
        second.name = "other".to_string();
        info.parameters.push(second);
        assert!(info.encode().is_err(), "the same id twice is refused");
    }

    /// A format that is not linear PCM, or has a rate that is not a rate,
    /// is refused.
    #[test]
    fn a_format_that_is_not_portable_is_refused() {
        let mut info = sample();
        info.input = StreamFormat { format_id: fourcc(b"mp3 "), ..StreamFormat::pcm(48_000.0, 1) };
        assert!(info.encode().is_err(), "a format that is not linear PCM is refused");
        let mut info = sample();
        info.input.sample_rate = 0.0;
        assert!(info.encode().is_err(), "a rate of zero is refused");
        let mut info = sample();
        info.input.channels_per_frame = 0;
        assert!(info.encode().is_err(), "no channels is refused");
        let mut info = sample();
        info.input.bits_per_channel = 16;
        assert!(info.encode().is_err(), "sixteen bits a channel is refused");
    }

    /// The block bound is the tree's own number.
    #[test]
    fn the_block_bound_is_the_trees() {
        assert_eq!(MAX_AU_BLOCK_SAMPLES, 64 * 1024, "a block holds at most sixty-four thousand samples");
    }
}
