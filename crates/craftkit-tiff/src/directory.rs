//! The **directory** of a TIFF file: the entries of one table, and the
//! directories under it.
//!
//! A directory is the IFD of the format: a table of entries, each of
//! which is a tag and a value. Three of the tags name **other
//! directories** — the sub-directories, the Exif pointer and the GPS
//! pointer — and those are read with the directory they name.

use crate::Value;

/// One **entry** of a directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The tag: what the value means.
    pub tag: u16,
    /// The value.
    pub value: Value,
}

/// A **directory**: a table of entries, and the directories under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Directory {
    /// Where the directory is in the file.
    pub offset: u64,
    /// Its entries, in the order they were read: ascending by tag.
    pub entries: Vec<Entry>,
    /// The directories the **sub-directories** tag names.
    pub sub_directories: Vec<Directory>,
    /// The **Exif** directory, if the Exif pointer names one.
    pub exif: Option<Box<Directory>>,
    /// The **GPS** directory, if the GPS pointer names one.
    pub gps: Option<Box<Directory>>,
    /// The **interop** directory, if the interop pointer names one.
    pub interop: Option<Box<Directory>>,
}

impl Directory {
    /// The value of that tag, if the directory has it.
    pub fn value(&self, tag: u16) -> Option<&Value> {
        self.entries.iter().find(|entry| entry.tag == tag).map(|entry| &entry.value)
    }

    /// The value of that tag, as a **number**.
    ///
    /// A tag that is not there is nothing, and a value that is not a
    /// number is nothing too: the caller is told so rather than being
    /// handed a zero.
    pub fn number(&self, tag: u16) -> Option<f64> {
        self.value(tag).and_then(|value| value.number())
    }

    /// The value of that tag, as **text**.
    pub fn text(&self, tag: u16) -> Option<&str> {
        self.value(tag).and_then(|value| value.text())
    }

    /// The value of that tag, as **numbers**.
    pub fn numbers(&self, tag: u16) -> Vec<f64> {
        self.value(tag).map(|value| value.numbers()).unwrap_or_default()
    }

    /// The value of that tag, as **offsets**.
    pub fn offsets(&self, tag: u16) -> Vec<u64> {
        self.value(tag).map(|value| value.offsets()).unwrap_or_default()
    }

    /// The **size** of the picture the directory describes.
    ///
    /// The size is the two tags that say it, and a directory without
    /// them is not a picture: the caller is told so.
    pub fn size(&self) -> Result<(u32, u32), crate::Error> {
        let width = size_of(self, crate::tags::IMAGE_WIDTH)?;
        let height = size_of(self, crate::tags::IMAGE_LENGTH)?;
        Ok((width, height))
    }
}

/// The size a tag says, in pixels.
///
/// A tag that is not there is a tag the picture needs and does not
/// have, and a number that is not a whole number is not a size.
fn size_of(directory: &Directory, tag: u16) -> Result<u32, crate::Error> {
    let Some(number) = directory.number(tag) else { return Err(crate::Error::MissingTag(tag)) };
    if !number.is_finite() || number < 0.0 || number > f64::from(u32::MAX) {
        return Err(crate::Error::Invalid(format!("the tag {tag} is not a size")));
    }
    Ok(number as u32)
}
