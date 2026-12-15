//! The **reading** of a layered image file.

use craftkit_deflate::Limits as DeflateLimits;

use crate::{Blend, Channel, ColourMode, Compression, Document, Error, Image, Layer, Rect, Version};

/// The most **bytes** one file may hold.
pub const MAX_PSD_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// The most **pixels** wide or tall a picture may be.
pub const MAX_PSD_DIMENSION: u32 = 300_000;

/// The most **channels** a picture may hold.
pub const MAX_PSD_CHANNELS: u16 = 56;

/// The most **layers** a file may hold.
pub const MAX_PSD_LAYERS: usize = 4096;

/// The most **image resources** a file may hold.
pub const MAX_PSD_RESOURCES: usize = 4096;

/// The most **bytes** a picture may hold when it is inflated.
const MAX_PSD_PIXEL_BYTES: usize = 512 * 1024 * 1024;

/// Read a layered image file.
pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    if bytes.len() as u64 > MAX_PSD_FILE_BYTES {
        return Err(Error::TooLarge { what: "bytes", limit: MAX_PSD_FILE_BYTES });
    }
    let mut reader = Reader { bytes, at: 0 };
    let signature = reader.take(4)?;
    if signature != b"8BPS" {
        return Err(Error::NotPsd);
    }
    let version = Version::of(reader.u16()?).ok_or_else(|| {
        Error::Unsupported(format!("the version of the file is {}", reader.u16().unwrap_or(0)))
    })?;
    reader.skip(6)?;
    let channels = reader.u16()?;
    if channels == 0 || channels > MAX_PSD_CHANNELS {
        return Err(Error::TooLarge { what: "channels", limit: MAX_PSD_CHANNELS as u64 });
    }
    let height = reader.u32()?;
    let width = reader.u32()?;
    if width > MAX_PSD_DIMENSION || height > MAX_PSD_DIMENSION {
        return Err(Error::TooLarge { what: "pixels a side", limit: MAX_PSD_DIMENSION as u64 });
    }
    let depth = reader.u16()?;
    if depth != 8 && depth != 16 {
        return Err(Error::Unsupported(format!("a depth of {depth} bits a sample")));
    }
    let colour_mode = ColourMode::of(reader.u16()?);

    // The **colour mode data**: the palette of an indexed picture and
    // the ink of a duotone.
    let mode_bytes = reader.u32()? as usize;
    reader.skip(mode_bytes)?;

    // The **image resources**: the blocks a program leaves behind.
    let resource_bytes = reader.u32()? as usize;
    let resources = count_resources(&mut reader, resource_bytes)?;

    // The **layers** and the masks.
    let mut layers: Vec<Layer> = Vec::new();
    let section = if version.is_psb() { reader.u64()? } else { reader.u32()? as u64 };
    if section > 0 {
        let end = reader.at + section as usize;
        let layer_info = if version.is_psb() { reader.u64()? } else { reader.u32()? as u64 };
        if layer_info > 0 {
            let layer_end = reader.at + layer_info as usize;
            layers = read_layers(&mut reader, layer_end, version, depth)?;
        }
        if reader.at < end {
            reader.at = end;
        }
    }

    // The **flattened** picture.
    let composite = read_image(&mut reader, width, height, channels, depth, version)?;

    Ok(Document { version, width, height, depth, colour_mode, layers, composite, resources })
}

/// The **records** of the image resources: how many there are.
fn count_resources(reader: &mut Reader<'_>, length: usize) -> Result<usize, Error> {
    let end = reader.at + length;
    let mut count = 0usize;
    while reader.at + 12 <= end {
        let signature = reader.take(4)?;
        if signature != b"8BIM" && signature != b"8B64" {
            return Err(Error::Malformed("an image resource has no signature".to_string()));
        }
        reader.skip(2)?;
        // The **name** of the resource: a length and the letters.
        let name_length = reader.take(1)?[0] as usize;
        reader.skip(name_length)?;
        if !(name_length + 1).is_multiple_of(2) {
            reader.skip(1)?;
        }
        let size = reader.u32()? as usize;
        reader.skip(size)?;
        if !size.is_multiple_of(2) {
            reader.skip(1)?;
        }
        count += 1;
        if count > MAX_PSD_RESOURCES {
            return Err(Error::TooLarge { what: "image resources", limit: MAX_PSD_RESOURCES as u64 });
        }
    }
    reader.at = end;
    Ok(count)
}

/// The **layers** of the stack, and their pixels.
fn read_layers(
    reader: &mut Reader<'_>,
    end: usize,
    version: Version,
    depth: u16,
) -> Result<Vec<Layer>, Error> {
    let mut layers: Vec<Layer> = Vec::new();
    // The **lengths** of the channels of every layer, in order: the
    // pixels of the layers come after the records of them, and the
    // records are read until the pixels are all that is left.
    let mut channel_lengths: Vec<Vec<u64>> = Vec::new();
    let mut total: u64 = 0;
    while reader.at < end {
        let top = reader.i32()?;
        let left = reader.i32()?;
        let bottom = reader.i32()?;
        let right = reader.i32()?;
        let count = reader.u16()?;
        if count == 0 || count > MAX_PSD_CHANNELS {
            return Err(Error::TooLarge { what: "channels of a layer", limit: MAX_PSD_CHANNELS as u64 });
        }
        let mut ids: Vec<i16> = Vec::with_capacity(count as usize);
        let mut lengths: Vec<u64> = Vec::with_capacity(count as usize);
        for _ in 0..count {
            ids.push(reader.i16()?);
            let length = if version.is_psb() { reader.u64()? } else { reader.u32()? as u64 };
            lengths.push(length);
            total += length;
        }
        // The **blend mode**: a signature and four letters.
        let signature = reader.take(4)?;
        if signature != b"8BIM" {
            return Err(Error::Malformed("a layer has no blend mode".to_string()));
        }
        let blend = Blend::of(&String::from_utf8_lossy(reader.take(4)?));
        let opacity = reader.u8()?;
        let clipping = reader.u8()?;
        let flags = reader.u8()?;
        reader.skip(1)?;
        // The **extra** of the layer: its mask, its blending ranges, its
        // name and the blocks a program left in it.
        let extra = if version.is_psb() { reader.u64()? } else { reader.u32()? as u64 };
        let extra_end = reader.at + extra as usize;
        let mask = reader.u32()? as usize;
        reader.skip(mask)?;
        let ranges = reader.u32()? as usize;
        reader.skip(ranges)?;
        let name_length = reader.take(1)?[0] as usize;
        let name = String::from_utf8_lossy(reader.take(name_length)?).to_string();
        let padded = (name_length + 1).div_ceil(4) * 4;
        reader.skip(padded - 1 - name_length)?;
        // The **blocks** of the layer.
        while reader.at + 12 <= extra_end {
            let _signature = reader.take(4)?;
            let _key = reader.take(4)?;
            let size = if version.is_psb() { reader.u64()? } else { reader.u32()? as u64 };
            reader.skip(size as usize)?;
        }
        reader.at = extra_end;
        layers.push(Layer {
            name,
            bounds: Rect { top, left, bottom, right },
            opacity,
            blend,
            visible: flags & 0x02 == 0,
            clipping: clipping != 0,
            channels: ids.iter().map(|id| Channel { id: *id, samples: Vec::new() }).collect(),
        });
        channel_lengths.push(lengths);
        if layers.len() > MAX_PSD_LAYERS {
            return Err(Error::TooLarge { what: "layers", limit: MAX_PSD_LAYERS as u64 });
        }
        // The pixels of the layers are all that is left.
        if end - reader.at == total as usize {
            break;
        }
    }
    // The **pixels** of the layers.
    let mut at = 0usize;
    for (layer, lengths) in layers.iter_mut().zip(channel_lengths.iter()) {
        for (channel, length) in layer.channels.iter_mut().zip(lengths.iter()) {
            let block = reader.take(*length as usize)?;
            channel.samples = read_channel(block, layer.bounds, depth, version)?;
            at += 1;
        }
    }
    let _ = at;
    Ok(layers)
}

/// The **pixels** of one channel of a layer.
fn read_channel(block: &[u8], bounds: Rect, depth: u16, version: Version) -> Result<Vec<u8>, Error> {
    let width = bounds.width() as usize;
    let height = bounds.height() as usize;
    let bytes = depth as usize / 8;
    let wanted = width * height * bytes;
    if block.is_empty() || wanted == 0 {
        return Ok(Vec::new());
    }
    if block.len() < 2 {
        return Err(Error::Truncated);
    }
    let compression = Compression::of(u16::from_le_bytes([block[0], block[1]]));
    let rest = &block[2..];
    match compression {
        Compression::Raw => {
            if rest.len() < wanted {
                return Err(Error::Truncated);
            }
            Ok(rest[..wanted].to_vec())
        }
        Compression::Rle => {
            let rows = unpack_rows(rest, height, version)?;
            let mut out = Vec::with_capacity(wanted);
            for row in rows {
                out.extend_from_slice(&row);
            }
            if out.len() < wanted {
                return Err(Error::Truncated);
            }
            out.truncate(wanted);
            Ok(out)
        }
        Compression::Zip => inflate(rest, wanted),
        Compression::ZipPrediction => {
            let plain = inflate(rest, wanted)?;
            Ok(unpredict(&plain, width, height, bytes))
        }
        Compression::Unknown(code) => Err(Error::Unsupported(format!("the compression {code} of a channel"))),
    }
}

/// The **flattened** picture of the file.
fn read_image(
    reader: &mut Reader<'_>,
    width: u32,
    height: u32,
    channels: u16,
    depth: u16,
    version: Version,
) -> Result<Option<Image>, Error> {
    if reader.at >= reader.bytes.len() {
        return Ok(None);
    }
    let compression = Compression::of(reader.u16()?);
    let bytes = depth as usize / 8;
    let wanted = width as usize * height as usize * bytes;
    let rest = reader.bytes.get(reader.at..).unwrap_or_default();
    reader.at = reader.bytes.len();
    let channels = channels as usize;
    match compression {
        Compression::Raw => {
            if rest.len() < wanted * channels {
                return Err(Error::Truncated);
            }
            let mut out = Vec::with_capacity(channels);
            for channel in 0..channels {
                let start = channel * wanted;
                out.push(rest[start..start + wanted].to_vec());
            }
            Ok(Some(Image { width, height, channels: out }))
        }
        Compression::Rle => {
            let rows = unpack_rows(rest, height as usize * channels, version)?;
            let mut out = Vec::with_capacity(channels);
            let row_bytes = width as usize * bytes;
            for channel in 0..channels {
                let mut samples = Vec::with_capacity(wanted);
                for row in 0..height as usize {
                    let at = channel * height as usize + row;
                    if let Some(row) = rows.get(at) {
                        samples.extend_from_slice(row);
                    }
                }
                samples.truncate(row_bytes * height as usize);
                out.push(samples);
            }
            Ok(Some(Image { width, height, channels: out }))
        }
        Compression::Zip => {
            let plain = inflate(rest, wanted * channels)?;
            let mut out = Vec::with_capacity(channels);
            for channel in 0..channels {
                let start = channel * wanted;
                out.push(plain[start..start + wanted].to_vec());
            }
            Ok(Some(Image { width, height, channels: out }))
        }
        Compression::ZipPrediction => {
            let plain = inflate(rest, wanted * channels)?;
            let mut out = Vec::with_capacity(channels);
            for channel in 0..channels {
                let start = channel * wanted;
                let mut samples = plain[start..start + wanted].to_vec();
                samples = unpredict(&samples, width as usize, height as usize, bytes);
                out.push(samples);
            }
            Ok(Some(Image { width, height, channels: out }))
        }
        Compression::Unknown(code) => {
            Err(Error::Unsupported(format!("the compression {code} of the picture")))
        }
    }
}

/// The **rows** of a packed block: the lengths are in the front of it.
fn unpack_rows(block: &[u8], rows: usize, version: Version) -> Result<Vec<Vec<u8>>, Error> {
    let mut at = 0usize;
    let mut lengths: Vec<usize> = Vec::with_capacity(rows);
    for _ in 0..rows {
        let length = if version.is_psb() {
            let bytes = block.get(at..at + 4).ok_or(Error::Truncated)?;
            at += 4;
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
        } else {
            let bytes = block.get(at..at + 2).ok_or(Error::Truncated)?;
            at += 2;
            u16::from_le_bytes([bytes[0], bytes[1]]) as usize
        };
        lengths.push(length);
    }
    let mut out: Vec<Vec<u8>> = Vec::with_capacity(rows);
    for length in lengths {
        let row = block.get(at..at + length).ok_or(Error::Truncated)?;
        at += length;
        out.push(unpack(row)?);
    }
    Ok(out)
}

/// One **packed** row: the packing of the rows of a picture.
fn unpack(row: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < row.len() {
        let control = row[at] as i8;
        at += 1;
        if control >= 0 {
            let count = control as usize + 1;
            let bytes = row.get(at..at + count).ok_or(Error::Truncated)?;
            out.extend_from_slice(bytes);
            at += count;
        } else if control != -128 {
            let count = (1 - control as isize) as usize;
            let Some(byte) = row.get(at) else { return Err(Error::Truncated) };
            at += 1;
            out.extend(std::iter::repeat_n(*byte, count));
        }
    }
    Ok(out)
}

/// A **zip** stream, inflated.
fn inflate(bytes: &[u8], wanted: usize) -> Result<Vec<u8>, Error> {
    let limits = DeflateLimits::default();
    let plain = craftkit_deflate::zlib(bytes, &limits)
        .map_err(|error| Error::Malformed(format!("the zip stream is not one: {error:?}")))?;
    if plain.len() > MAX_PSD_PIXEL_BYTES {
        return Err(Error::TooLarge { what: "bytes of pixels", limit: MAX_PSD_PIXEL_BYTES as u64 });
    }
    let mut out = plain;
    out.truncate(wanted.min(out.len()));
    Ok(out)
}

/// The **differences** of a row, put back.
fn unpredict(samples: &[u8], width: usize, height: usize, bytes: usize) -> Vec<u8> {
    let mut out = samples.to_vec();
    let row_bytes = width * bytes;
    for row in 0..height {
        let start = row * row_bytes;
        for column in bytes..row_bytes {
            let at = start + column;
            if at < out.len() {
                out[at] = out[at].wrapping_add(out[at - bytes]);
            }
        }
    }
    out
}

/// The **reader** over the bytes of a file.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// Some **bytes**.
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let end = self.at + count;
        let slice = self.bytes.get(self.at..end).ok_or(Error::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    /// **Skip** some bytes.
    fn skip(&mut self, count: usize) -> Result<(), Error> {
        self.take(count).map(|_| ())
    }

    /// A **number** of one byte.
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    /// A **number** of two bytes.
    fn u16(&mut self) -> Result<u16, Error> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// A **number** of four bytes.
    fn u32(&mut self) -> Result<u32, Error> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// A **number** of two bytes, signed.
    fn i16(&mut self) -> Result<i16, Error> {
        Ok(self.u16()? as i16)
    }

    /// A **number** of four bytes, signed.
    fn i32(&mut self) -> Result<i32, Error> {
        Ok(self.u32()? as i32)
    }

    /// A **number** of eight bytes.
    fn u64(&mut self) -> Result<u64, Error> {
        let bytes = self.take(8)?;
        let mut value = [0u8; 8];
        value.copy_from_slice(bytes);
        Ok(u64::from_le_bytes(value))
    }
}
