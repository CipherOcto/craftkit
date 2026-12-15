//! The **ICC profile**: the file a device carries to say which space
//! it is in.
//!
//! A profile is a **header** of a hundred and twenty-eight bytes, a
//! **table of tags**, and the tags themselves. The header says the
//! class of the profile, the **colour space** it is about and the
//! **PCS** it connects through; the table says where each tag is.

use crate::Error;
use crate::curve::Curve;
use crate::space::{D50, Matrix3, Xyz};

/// The most **bytes** one profile may hold.
pub const MAX_CMS_PROFILE_BYTES: u64 = 64 * 1024 * 1024;

/// The most **tags** one profile may hold.
pub const MAX_CMS_TAGS: usize = 4096;

/// The **class** of a profile: what it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileClass {
    /// A device that **takes** colour: a scanner, a camera.
    Input,
    /// A device that **shows** colour: a display.
    Display,
    /// A device that **prints** colour.
    Output,
    /// A link between two devices.
    DeviceLink,
    /// A colour space on its own.
    ColorSpace,
    /// An abstract profile: a colour space with no device.
    Abstract,
    /// A list of named colours.
    NamedColor,
    /// A class this crate does not know, kept as it was read.
    Unknown(u32),
}

impl ProfileClass {
    /// The class a signature says.
    pub fn of(signature: u32) -> ProfileClass {
        match &signature.to_be_bytes() {
            b"scnr" => ProfileClass::Input,
            b"mntr" => ProfileClass::Display,
            b"prtr" => ProfileClass::Output,
            b"link" => ProfileClass::DeviceLink,
            b"spac" => ProfileClass::ColorSpace,
            b"abst" => ProfileClass::Abstract,
            b"nmcl" => ProfileClass::NamedColor,
            _ => ProfileClass::Unknown(signature),
        }
    }

    /// The **name** of the class.
    pub fn name(self) -> String {
        match self {
            ProfileClass::Input => "input".to_string(),
            ProfileClass::Display => "display".to_string(),
            ProfileClass::Output => "output".to_string(),
            ProfileClass::DeviceLink => "device link".to_string(),
            ProfileClass::ColorSpace => "colour space".to_string(),
            ProfileClass::Abstract => "abstract".to_string(),
            ProfileClass::NamedColor => "named colour".to_string(),
            ProfileClass::Unknown(signature) => {
                format!("unknown ({})", String::from_utf8_lossy(&signature.to_be_bytes()))
            }
        }
    }
}

/// The **colour space** a profile is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    /// The tristimulus space.
    Xyz,
    /// The perceptually uniform space.
    Lab,
    /// The CIE 1976 L*u*v* space.
    Luv,
    /// The luma-chroma space.
    YCbCr,
    /// The chromaticity space.
    Yxy,
    /// The red, green and blue space.
    Rgb,
    /// The grey space.
    Gray,
    /// The hue, saturation and value space.
    Hsv,
    /// The hue, lightness and saturation space.
    Hls,
    /// The cyan, magenta, yellow and black space.
    Cmyk,
    /// The cyan, magenta and yellow space.
    Cmy,
    /// A space of `n` colourants.
    Color(u8),
    /// A space this crate does not know, kept as it was read.
    Unknown(u32),
}

impl ColorSpace {
    /// The space a signature says.
    pub fn of(signature: u32) -> ColorSpace {
        match &signature.to_be_bytes() {
            b"XYZ " => ColorSpace::Xyz,
            b"Lab " => ColorSpace::Lab,
            b"Luv " => ColorSpace::Luv,
            b"YCbr" => ColorSpace::YCbCr,
            b"Yxy " => ColorSpace::Yxy,
            b"RGB " => ColorSpace::Rgb,
            b"GRAY" => ColorSpace::Gray,
            b"HSV " => ColorSpace::Hsv,
            b"HLS " => ColorSpace::Hls,
            b"CMYK" => ColorSpace::Cmyk,
            b"CMY " => ColorSpace::Cmy,
            [digit, b'C', b'L', b'R'] => match *digit {
                b'2'..=b'9' => ColorSpace::Color(digit - b'0'),
                b'A'..=b'F' => ColorSpace::Color(digit - b'A' + 10),
                _ => ColorSpace::Unknown(signature),
            },
            _ => ColorSpace::Unknown(signature),
        }
    }

    /// The **name** of the space.
    pub fn name(self) -> String {
        match self {
            ColorSpace::Xyz => "XYZ".to_string(),
            ColorSpace::Lab => "Lab".to_string(),
            ColorSpace::Luv => "Luv".to_string(),
            ColorSpace::YCbCr => "YCbCr".to_string(),
            ColorSpace::Yxy => "Yxy".to_string(),
            ColorSpace::Rgb => "RGB".to_string(),
            ColorSpace::Gray => "grey".to_string(),
            ColorSpace::Hsv => "HSV".to_string(),
            ColorSpace::Hls => "HLS".to_string(),
            ColorSpace::Cmyk => "CMYK".to_string(),
            ColorSpace::Cmy => "CMY".to_string(),
            ColorSpace::Color(count) => format!("{count} colourants"),
            ColorSpace::Unknown(signature) => {
                format!("unknown ({})", String::from_utf8_lossy(&signature.to_be_bytes()))
            }
        }
    }

    /// How many **channels** the space has.
    pub fn channels(self) -> usize {
        match self {
            ColorSpace::Xyz
            | ColorSpace::Lab
            | ColorSpace::Luv
            | ColorSpace::YCbCr
            | ColorSpace::Yxy
            | ColorSpace::Rgb => 3,
            ColorSpace::Gray | ColorSpace::Hsv | ColorSpace::Hls => 3,
            ColorSpace::Cmyk => 4,
            ColorSpace::Cmy => 3,
            ColorSpace::Color(count) => usize::from(count),
            ColorSpace::Unknown(_) => 0,
        }
    }
}

/// The **connection space** a profile connects through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pcs {
    /// The tristimulus connection space.
    Xyz,
    /// The perceptually uniform connection space.
    Lab,
}

/// What the profile is to be **used for**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// The colours look the same.
    Perceptual,
    /// The colours are the same, measured.
    RelativeColorimetric,
    /// The colours are as bright as they can be.
    Saturation,
    /// The colours are the same, and the white is the paper's white.
    AbsoluteColorimetric,
}

impl Intent {
    /// The intent a number says.
    pub fn of(code: u32) -> Intent {
        match code {
            0 => Intent::Perceptual,
            2 => Intent::Saturation,
            3 => Intent::AbsoluteColorimetric,
            _ => Intent::RelativeColorimetric,
        }
    }

    /// The **name** of the intent.
    pub fn name(self) -> &'static str {
        match self {
            Intent::Perceptual => "perceptual",
            Intent::RelativeColorimetric => "relative colorimetric",
            Intent::Saturation => "saturation",
            Intent::AbsoluteColorimetric => "absolute colorimetric",
        }
    }
}

/// One **ICC profile**: what it says and where it says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// The version of the format, as major and minor.
    pub version: (u8, u8),
    /// What the profile is about.
    pub class: ProfileClass,
    /// The colour space the profile is in.
    pub color_space: ColorSpace,
    /// The connection space the profile connects through.
    pub pcs: Pcs,
    /// What the profile is to be used for.
    pub intent: Intent,
    /// The description of the profile, when it has one.
    pub description: String,
    /// The copyright of the profile, when it has one.
    pub copyright: String,
    /// The white point of the profile.
    pub white_point: Xyz,
    /// The black point of the profile, when it has one.
    pub black_point: Option<Xyz>,
    /// The matrix that adapts the profile's white point to the **D50**,
    /// when the profile carries one.
    pub adaptation: Option<Matrix3>,
    /// The matrix of the primaries, when the profile carries one.
    pub matrix: Option<Matrix3>,
    /// The curves of the primaries, when the profile carries them.
    pub curves: Option<[Curve; 3]>,
    /// The curve of the grey channel, when the profile carries one.
    pub grey_curve: Option<Curve>,
}

impl Profile {
    /// Read an ICC profile.
    ///
    /// The bytes came from outside, so they are read **within limits**,
    /// and a profile that is not one is refused by name.
    pub fn read(bytes: &[u8]) -> Result<Profile, Error> {
        if bytes.len() as u64 > MAX_CMS_PROFILE_BYTES {
            return Err(Error::Malformed(format!(
                "the profile is larger than {MAX_CMS_PROFILE_BYTES} bytes"
            )));
        }
        if bytes.len() < 132 {
            return Err(Error::Truncated);
        }
        if bytes.get(36..40) != Some(b"acsp") {
            return Err(Error::NotIcc);
        }
        let declared = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        // Some writers pad the file and some cut it short; the smaller
        // of the two is what is read.
        let end = if declared >= 132 && declared <= bytes.len() { declared } else { bytes.len() };
        let body = &bytes[..end];

        let version = (body[8], body[9]);
        let class = ProfileClass::of(u32::from_be_bytes([body[12], body[13], body[14], body[15]]));
        let color_space = ColorSpace::of(u32::from_be_bytes([body[16], body[17], body[18], body[19]]));
        let pcs_signature = u32::from_be_bytes([body[20], body[21], body[22], body[23]]);
        let pcs = if &pcs_signature.to_be_bytes() == b"Lab " { Pcs::Lab } else { Pcs::Xyz };
        let intent = Intent::of(u32::from_be_bytes([body[64], body[65], body[66], body[67]]) & 0xFFFF);

        let count = u32::from_be_bytes([body[128], body[129], body[130], body[131]]) as usize;
        if count > MAX_CMS_TAGS {
            return Err(Error::Malformed(format!("the profile holds {count} tags")));
        }
        let mut tags: Vec<([u8; 4], usize, usize)> = Vec::with_capacity(count);
        for index in 0..count {
            let at = 132 + index * 12;
            let Some(entry) = body.get(at..at + 12) else { break };
            let mut signature = [0u8; 4];
            signature.copy_from_slice(&entry[0..4]);
            let offset = u32::from_be_bytes([entry[4], entry[5], entry[6], entry[7]]) as usize;
            let size = u32::from_be_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            tags.push((signature, offset, size));
        }
        let data_of = |signature: &[u8; 4]| -> Option<&[u8]> {
            let (_, offset, size) = tags.iter().find(|(tag, _, _)| tag == signature)?;
            body.get(*offset..offset.checked_add(*size)?)
        };

        let white_point = match data_of(b"wtpt").map(xyz_of) {
            Some(Ok(point)) => point,
            Some(Err(error)) => return Err(error),
            None => Xyz(D50),
        };
        let black_point = match data_of(b"bkpt") {
            Some(data) => Some(xyz_of(data)?),
            None => None,
        };
        let adaptation = match data_of(b"chad") {
            Some(data) if data.len() >= 44 && &data[0..4] == b"sf32" => {
                let mut matrix = [[0.0f64; 3]; 3];
                for (row, values) in matrix.iter_mut().enumerate() {
                    for (column, value) in values.iter_mut().enumerate() {
                        *value = s15f16(data, 8 + (row * 3 + column) * 4)?;
                    }
                }
                Some(matrix)
            }
            _ => None,
        };
        let matrix = match (
            data_of(b"rXYZ").map(xyz_of),
            data_of(b"gXYZ").map(xyz_of),
            data_of(b"bXYZ").map(xyz_of),
        ) {
            (Some(red), Some(green), Some(blue)) => {
                let (red, green, blue) = (red?, green?, blue?);
                Some([
                    [red.0[0], green.0[0], blue.0[0]],
                    [red.0[1], green.0[1], blue.0[1]],
                    [red.0[2], green.0[2], blue.0[2]],
                ])
            }
            _ => None,
        };
        let curves = match (
            data_of(b"rTRC").map(curve_of),
            data_of(b"gTRC").map(curve_of),
            data_of(b"bTRC").map(curve_of),
        ) {
            (Some(red), Some(green), Some(blue)) => Some([red?, green?, blue?]),
            _ => None,
        };
        let grey_curve = match data_of(b"kTRC") {
            Some(data) => Some(curve_of(data)?),
            None => None,
        };
        let description = match data_of(b"desc") {
            Some(data) => text_of(data)?,
            None => String::new(),
        };
        let copyright = match data_of(b"cprt") {
            Some(data) => text_of(data)?,
            None => String::new(),
        };

        Ok(Profile {
            version,
            class,
            color_space,
            pcs,
            intent,
            description,
            copyright,
            white_point,
            black_point,
            adaptation,
            matrix,
            curves,
            grey_curve,
        })
    }

    /// The **space** the profile is in, when it says enough to make one.
    ///
    /// A profile that carries its primaries and its curves makes a
    /// space; one that does not makes none, and the caller is told so.
    pub fn space(&self) -> Option<crate::Space> {
        let matrix = self.matrix?;
        let curves = self.curves.clone()?;
        Some(crate::Space {
            name: self.description.clone(),
            red: Xyz([matrix[0][0], matrix[1][0], matrix[2][0]]),
            green: Xyz([matrix[0][1], matrix[1][1], matrix[2][1]]),
            blue: Xyz([matrix[0][2], matrix[1][2], matrix[2][2]]),
            white: self.white_point,
            curve: curves[0].clone(),
        })
    }
}

/// The **XYZ** a tag of that type holds.
fn xyz_of(data: &[u8]) -> Result<Xyz, Error> {
    if data.len() < 20 || &data[0..4] != b"XYZ " {
        return Err(Error::Malformed("a tag is not an XYZType".to_string()));
    }
    Ok(Xyz([s15f16(data, 8)?, s15f16(data, 12)?, s15f16(data, 16)?]))
}

/// The **curve** a tag of that type holds.
fn curve_of(data: &[u8]) -> Result<Curve, Error> {
    if data.len() < 12 {
        return Err(Error::Malformed("a curve tag is cut short".to_string()));
    }
    let kind = &data[0..4];
    if kind == b"curv" {
        let count = u32::from_be_bytes([data[8], data[9], data[10], data[11]]) as usize;
        if count == 0 {
            return Ok(Curve::Identity);
        }
        if count == 1 {
            let Some(pair) = data.get(12..14) else {
                return Err(Error::Malformed("a curve tag is cut short".to_string()));
            };
            return Ok(Curve::Gamma(f64::from(u16::from_be_bytes([pair[0], pair[1]])) / 256.0));
        }
        if count > crate::MAX_CMS_CURVE_SAMPLES {
            return Err(Error::Malformed(format!("a curve of {count} samples")));
        }
        let mut samples: Vec<f32> = Vec::with_capacity(count);
        for index in 0..count {
            let at = 12 + index * 2;
            let Some(pair) = data.get(at..at + 2) else {
                return Err(Error::Malformed("a curve tag is cut short".to_string()));
            };
            samples.push(f32::from(u16::from_be_bytes([pair[0], pair[1]])) / 65535.0);
        }
        return Ok(Curve::Table(samples));
    }
    if kind == b"para" {
        // The **parametric** curves: the function types of the ICC
        // specification. This crate does not evaluate them, and it
        // says so by name.
        let function = u16::from_be_bytes([data[8], data[9]]);
        return Err(Error::Unsupported(format!("a parametric curve of type {function}")));
    }
    Err(Error::Malformed("a tag is not a curve".to_string()))
}

/// The **text** a tag holds: the old `desc` and the new `mluc`.
fn text_of(data: &[u8]) -> Result<String, Error> {
    if data.len() < 12 {
        return Err(Error::Malformed("a text tag is cut short".to_string()));
    }
    match &data[0..4] {
        b"text" => {
            let text = String::from_utf8_lossy(&data[8..]);
            Ok(text.split('\0').next().unwrap_or("").trim().to_string())
        }
        b"desc" => {
            let length = u32::from_be_bytes([data[8], data[9], data[10], data[11]]) as usize;
            let text = data.get(12..12 + length).unwrap_or(&[]);
            let text = String::from_utf8_lossy(text);
            Ok(text.split('\0').next().unwrap_or("").trim().to_string())
        }
        b"mluc" => {
            let count = u32::from_be_bytes([data[8], data[9], data[10], data[11]]) as usize;
            let record = u32::from_be_bytes([data[12], data[13], data[14], data[15]]) as usize;
            if count == 0 || count > 256 || record < 12 {
                return Ok(String::new());
            }
            // The English record, or the first one when there is no
            // English record.
            let mut chosen: Option<(usize, usize)> = None;
            for index in 0..count {
                let at = 16 + index * record;
                let Some(entry) = data.get(at..at + 12) else { break };
                let language = u16::from_be_bytes([entry[0], entry[1]]);
                let length = u32::from_be_bytes([entry[4], entry[5], entry[6], entry[7]]) as usize;
                let offset = u32::from_be_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
                if chosen.is_none() {
                    chosen = Some((offset, length));
                }
                if language == 0x656e {
                    chosen = Some((offset, length));
                    break;
                }
            }
            let Some((offset, length)) = chosen else { return Ok(String::new()) };
            let Some(text) = data.get(offset..offset + length) else { return Ok(String::new()) };
            Ok(decode_utf16(text))
        }
        _ => Ok(String::new()),
    }
}

/// The **text** of a UTF-16 big-endian run.
fn decode_utf16(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut index = 0usize;
    while index + 1 < bytes.len() {
        let unit = u16::from_be_bytes([bytes[index], bytes[index + 1]]);
        if unit == 0 {
            break;
        }
        match char::from_u32(u32::from(unit)) {
            Some(character) => out.push(character),
            None => break,
        }
        index += 2;
    }
    out.trim().to_string()
}

/// A number of **s15Fixed16**: sixteen bits of fraction over sixteen of
/// whole.
fn s15f16(data: &[u8], at: usize) -> Result<f64, Error> {
    let Some(bytes) = data.get(at..at + 4) else { return Err(Error::Truncated) };
    Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64 / 65536.0)
}
