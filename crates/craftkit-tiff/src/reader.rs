//! The **reader**: the bytes of a file, and the directories they hold.

use crate::directory::{Directory, Entry};
use crate::image::Image;
use crate::tags;
use crate::{ByteOrder, Error, MAX_TIFF_DEPTH, MAX_TIFF_DIRECTORIES, MAX_TIFF_ENTRIES, MAX_TIFF_VALUE_BYTES};
use crate::{FieldType, Value};

/// The **magic number** of the classic file.
const CLASSIC: u16 = 42;

/// The **magic number** of the BigTIFF file.
const BIG: u16 = 43;

/// A TIFF file: its order, whether it is a BigTIFF, and the chain of
/// directories it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Tiff {
    /// The order the numbers of the file are written in.
    pub order: ByteOrder,
    /// Whether the file is a **BigTIFF**: the one whose offsets and
    /// counts are eight bytes wide.
    pub big: bool,
    /// How long the file was.
    pub len: u64,
    /// The chain of directories: the first one, and the ones after it.
    pub directories: Vec<Directory>,
}

impl Tiff {
    /// Read a TIFF file.
    ///
    /// The bytes are the whole file: a file that is cut short is a
    /// file that is refused, and the refusal says where it ends.
    pub fn read(bytes: &[u8]) -> Result<Tiff, Error> {
        let Some(order) = ByteOrder::of(bytes) else { return Err(Error::NotTiff) };
        let Some(magic_bytes) = bytes.get(2..4) else { return Err(Error::NotTiff) };
        let magic = order.u16([magic_bytes[0], magic_bytes[1]]);
        let mut reader =
            Reader { data: bytes, order, big: false, directories: 0, values: 0, seen: Vec::new() };
        let first = match magic {
            CLASSIC => {
                reader.big = false;
                u64::from(reader.u32_at(4)?)
            }
            BIG => {
                reader.big = true;
                // The BigTIFF says how wide its offsets are, and the
                // number it says is eight.
                if reader.u16_at(4)? != 8 || reader.u16_at(6)? != 0 {
                    return Err(Error::NotTiff);
                }
                reader.u64_at(8)?
            }
            _ => return Err(Error::NotTiff),
        };
        if first == 0 {
            return Err(Error::Invalid("the file has no directory".to_string()));
        }
        let mut directories = Vec::new();
        let mut at = first;
        while at != 0 {
            if reader.seen.contains(&at) {
                // A chain that comes back to where it was is a chain
                // that has ended: the file says the next directory is
                // this one, and it is.
                break;
            }
            reader.seen.push(at);
            let (directory, next) = reader.directory(at, 0)?;
            directories.push(directory);
            at = next;
        }
        if directories.is_empty() {
            return Err(Error::Invalid("the file has no directory".to_string()));
        }
        Ok(Tiff { order, big: reader.big, len: bytes.len() as u64, directories })
    }

    /// Whether the bytes are a TIFF file at all.
    pub fn is_tiff(bytes: &[u8]) -> bool {
        let Some(order) = ByteOrder::of(bytes) else { return false };
        let Some(magic_bytes) = bytes.get(2..4) else { return false };
        let magic = order.u16([magic_bytes[0], magic_bytes[1]]);
        matches!(magic, CLASSIC | BIG)
    }

    /// The picture of the directory of that number.
    pub fn image(&self, index: usize) -> Result<Image, Error> {
        let directory = self
            .directories
            .get(index)
            .ok_or_else(|| Error::Invalid(format!("the file has no directory {index}")))?;
        Image::of(directory, self.len)
    }
}

/// The reader itself: the bytes, and what has been read of them.
struct Reader<'a> {
    data: &'a [u8],
    order: ByteOrder,
    big: bool,
    /// How many directories have been read.
    directories: usize,
    /// How many bytes of values have been read.
    values: usize,
    /// The offsets of the directories that have been read.
    seen: Vec<u64>,
}

impl Reader<'_> {
    /// The bytes at a place in the file.
    fn slice(&self, at: u64, len: u64) -> Result<&[u8], Error> {
        let start = usize::try_from(at)
            .map_err(|_| Error::Invalid("an offset that is not a place in the file".to_string()))?;
        let width =
            usize::try_from(len).map_err(|_| Error::Invalid("a length that is not a length".to_string()))?;
        let end = start
            .checked_add(width)
            .ok_or_else(|| Error::Invalid("an offset past the end of the file".to_string()))?;
        self.data.get(start..end).ok_or(Error::Truncated(at))
    }

    /// A short at a place in the file.
    fn u16_at(&self, at: u64) -> Result<u16, Error> {
        let bytes = self.slice(at, 2)?;
        Ok(self.order.u16([bytes[0], bytes[1]]))
    }

    /// A long at a place in the file.
    fn u32_at(&self, at: u64) -> Result<u32, Error> {
        let bytes = self.slice(at, 4)?;
        Ok(self.order.u32([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// A long of eight bytes at a place in the file.
    fn u64_at(&self, at: u64) -> Result<u64, Error> {
        let bytes = self.slice(at, 8)?;
        let mut eight = [0u8; 8];
        eight.copy_from_slice(bytes);
        Ok(self.order.u64(eight))
    }

    /// One entry of a directory.
    ///
    /// An entry whose type the format does not have is **skipped**: the
    /// tree does not know the type, and it does not guess what it is.
    fn entry(&mut self, at: u64) -> Result<Option<Entry>, Error> {
        let tag = self.u16_at(at)?;
        let code = self.u16_at(at + 2)?;
        let Some(kind) = FieldType::of(code) else { return Ok(None) };
        let count = if self.big { self.u64_at(at + 4)? } else { u64::from(self.u32_at(at + 4)?) };
        let width = kind.width() as u64;
        let len = count.checked_mul(width).ok_or(Error::Limit("the length of a value"))?;
        if len > MAX_TIFF_VALUE_BYTES as u64 {
            return Err(Error::Limit("value bytes"));
        }
        self.values += len as usize;
        if self.values > MAX_TIFF_VALUE_BYTES {
            return Err(Error::Limit("value bytes"));
        }
        let field_at = if self.big { at + 12 } else { at + 8 };
        let inline = if self.big { 8u64 } else { 4u64 };
        // The value is beside its entry, or somewhere else in the
        // file. A value that is **not in the file** is skipped: the
        // entry is there and its value is not, and the rest of the
        // directory is read.
        let bytes = if len <= inline {
            match self.slice(field_at, len) {
                Ok(bytes) => bytes,
                Err(_) => return Ok(None),
            }
        } else {
            let offset = if self.big { self.u64_at(field_at)? } else { u64::from(self.u32_at(field_at)?) };
            match self.slice(offset, len) {
                Ok(bytes) => bytes,
                Err(_) => return Ok(None),
            }
        };
        let count = usize::try_from(count).map_err(|_| Error::Limit("the count of a value"))?;
        Ok(Some(Entry { tag, value: Value::read(self.order, kind, count, bytes)? }))
    }

    /// One directory of the file, and the directory after it.
    fn directory(&mut self, at: u64, depth: usize) -> Result<(Directory, u64), Error> {
        if depth > MAX_TIFF_DEPTH {
            return Err(Error::Limit("directory depth"));
        }
        self.directories += 1;
        if self.directories > MAX_TIFF_DIRECTORIES {
            return Err(Error::Limit("directory count"));
        }
        let declared = if self.big { self.u64_at(at)? } else { u64::from(self.u16_at(at)?) };
        if declared == 0 {
            return Err(Error::Invalid(format!("the directory at {at} is empty")));
        }
        let count = declared.min(MAX_TIFF_ENTRIES as u64);
        let (table, entry_size) = if self.big { (at + 8, 20u64) } else { (at + 2, 12u64) };
        let mut entries = Vec::with_capacity(count as usize);
        for index in 0..count {
            let entry_at = table + index * entry_size;
            if let Some(entry) = self.entry(entry_at)? {
                entries.push(entry);
            }
        }
        // The **next** directory of the chain is only read when every
        // entry was: a directory that was cut short does not say where
        // the next one is.
        let next = if count == declared {
            let next_at = table + count * entry_size;
            if self.big { self.u64_at(next_at)? } else { u64::from(self.u32_at(next_at)?) }
        } else {
            0
        };

        let mut directory = Directory {
            offset: at,
            entries,
            sub_directories: Vec::new(),
            exif: None,
            gps: None,
            interop: None,
        };
        // The directories under this one.
        for offset in directory.offsets(tags::SUB_IFDS) {
            if offset == 0 || self.seen.contains(&offset) {
                continue;
            }
            self.seen.push(offset);
            let (sub, _) = self.directory(offset, depth + 1)?;
            directory.sub_directories.push(sub);
        }
        if let Some(offset) = pointer_of(&directory, tags::EXIF_IFD)
            && !self.seen.contains(&offset)
        {
            self.seen.push(offset);
            let (exif, _) = self.directory(offset, depth + 1)?;
            directory.exif = Some(Box::new(exif));
        }
        if let Some(offset) = pointer_of(&directory, tags::GPS_IFD)
            && !self.seen.contains(&offset)
        {
            self.seen.push(offset);
            let (gps, _) = self.directory(offset, depth + 1)?;
            directory.gps = Some(Box::new(gps));
        }
        if let Some(offset) = pointer_of(&directory, tags::INTEROP_IFD)
            && !self.seen.contains(&offset)
        {
            self.seen.push(offset);
            let (interop, _) = self.directory(offset, depth + 1)?;
            directory.interop = Some(Box::new(interop));
        }
        Ok((directory, next))
    }
}

/// The offset of a pointer tag, if the directory has one.
fn pointer_of(directory: &Directory, tag: u16) -> Option<u64> {
    directory.value(tag).and_then(|value| value.offset()).filter(|offset| *offset != 0)
}
