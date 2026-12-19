//! **Interchange analysis**: an AAF file read and reported, without importing it.
//!
//! The tree's sound editor has an AAF preview: it reads a composition out
//! of an Advanced Authoring Format file and says what the file holds —
//! the tracks, the edits on them and the files the edits play — before
//! anything is imported. Here the same reading is one command,
//! `sound.interchange.analyze`, which **writes nothing**: it answers with
//! what the file holds.
//!
//! # What an AAF file is
//!
//! An AAF file is a **compound file** — a small file system in one file,
//! the format [MS-CFB] describes — whose storages carry an object model:
//! each object is a storage with a class, a properties stream beside it
//! and its children in storages of their own. The reading here is the
//! strict subset the tree reads: one CompositionMob whose timeline slots
//! hold sequences of SourceClip and Filler, resolved through MasterMobs
//! to SourceMobs with a WAVE or PCM descriptor and one external locator.
//! Anything else is refused by name rather than reported as a montage
//! that is not there.
//!
//! # The file is hostile
//!
//! Every number in the file is a number that could be anything, and the
//! reading is bounded: a compound file of more than sixty-four thousand
//! sectors, a directory of more than sixty-five thousand entries, a
//! stream of more than thirty-two megabytes, more than a hundred
//! thousand mobs, slots or components, a source chain deeper than
//! thirty-two links and more than a hundred and twenty-eight megabytes
//! of property streams are all refused. A locator is data: only local
//! `file:` or scheme-less paths, never `..`, and a relative locator
//! stays under the file's folder.
//!
//! # What the port found
//!
//! - **The file is read, not imported.** The tree has a preview command
//!   and an import command; the plan's arc is the reading, so this
//!   command writes nothing to the document and answers with the
//!   analysis.
//! - **The analysis says what the file holds.** The composition's name,
//!   its tracks with their edits and the sources the edits play are
//!   reported, with the locators resolved and the WAVE headers measured
//!   when the files are found.
//! - **A file that cannot be read is refused by name.** A file that is
//!   not a compound file, a compound file that is not an AAF, a
//!   composition that is not there or is ambiguous, and every structure
//!   outside the subset are refused with the reason.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

/// The signature of a compound file.
const CFB_SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// The most sectors of allocation the reader follows.
const MAX_SECTORS: usize = 64_000;
/// The most directory entries the reader accepts.
const MAX_DIR_ENTRIES: usize = 65_536;
/// The most bytes of one stream the reader reads.
const MAX_STREAM: u64 = 32 * 1024 * 1024;
/// The most bytes of the whole file the reader takes in memory.
const MAX_INTERCHANGE_BYTES: u64 = 512 * 1024 * 1024;
/// The most AAF objects the reading keeps.
const MAX_OBJECTS: usize = 4 * MAX_ITEMS;
/// The most mobs, slots, components and collection entries.
const MAX_ITEMS: usize = 100_000;
/// The most property bytes kept across the objects.
const MAX_PROPERTY_BYTES: usize = 128 * 1024 * 1024;
/// The most links of a source chain.
const MAX_SOURCE_DEPTH: usize = 32;

/// The class ids of the AAF objects this reader knows, in on-disk AUID order.
const fn class(xx: u8) -> [u8; 16] {
    [0x01, 0x01, 0x01, 0x0D, 0x01, 0x01, 0x00, xx, 0x06, 0x0E, 0x2B, 0x34, 0x02, 0x06, 0x01, 0x01]
}
const CLASS_COMPOSITION_MOB: [u8; 16] = class(0x35);
const CLASS_MASTER_MOB: [u8; 16] = class(0x36);
const CLASS_SOURCE_MOB: [u8; 16] = class(0x37);
const CLASS_TIMELINE_SLOT: [u8; 16] = class(0x3B);
const CLASS_SEQUENCE: [u8; 16] = class(0x0F);
const CLASS_SOURCE_CLIP: [u8; 16] = class(0x11);
const CLASS_FILLER: [u8; 16] = class(0x09);
const CLASS_TIMECODE: [u8; 16] = class(0x14);
const CLASS_TRANSITION: [u8; 16] = class(0x17);
const CLASS_WAVE_DESCRIPTOR: [u8; 16] = class(0x2C);
const CLASS_PCM_DESCRIPTOR: [u8; 16] = class(0x48);

/// The property ids the reader uses.
const PID_HEADER: u16 = 0x0002;
const PID_COMPONENT_LENGTH: u16 = 0x0202;
const PID_SEQUENCE_COMPONENTS: u16 = 0x1001;
const PID_SOURCE_ID: u16 = 0x1101;
const PID_SOURCE_SLOT_ID: u16 = 0x1102;
const PID_START_TIME: u16 = 0x1201;
const PID_TIMECODE_START: u16 = 0x1501;
const PID_TIMECODE_FPS: u16 = 0x1502;
const PID_TIMECODE_DROP: u16 = 0x1503;
const PID_CONTENT_MOBS: u16 = 0x1901;
const PID_MOB_ID: u16 = 0x4401;
const PID_MOB_NAME: u16 = 0x4402;
const PID_MOB_SLOTS: u16 = 0x4403;
const PID_SOURCE_MOB_DESCRIPTOR: u16 = 0x4701;
const PID_SLOT_ID: u16 = 0x4801;
const PID_SLOT_NAME: u16 = 0x4802;
const PID_SLOT_SEGMENT: u16 = 0x4803;
const PID_SLOT_PHYSICAL: u16 = 0x4804;
const PID_SLOT_EDIT_RATE: u16 = 0x4B01;
const PID_SLOT_ORIGIN: u16 = 0x4B02;
const PID_DESCRIPTOR_LOCATORS: u16 = 0x2F01;
const PID_SAMPLE_RATE: u16 = 0x3001;
const PID_FILE_LENGTH: u16 = 0x3002;
const PID_CHANNELS: u16 = 0x3D07;
const PID_URL_STRING: u16 = 0x4001;
const PID_HEADER_CONTENT: u16 = 0x3B03;

const SF_DATA: u16 = 0x82;
const SF_STRONG_REF: u16 = 0x22;
const SF_STRONG_VECTOR: u16 = 0x32;
const SF_STRONG_SET: u16 = 0x3A;

/// A failure of the reading, as a sentence a person reads.
type Failure = String;
type ReadResult<T> = Result<T, Failure>;

fn fail(message: impl Into<String>) -> Failure {
    message.into()
}

// ------------------------------------------------------------------- compound files --

const CFB_FREE: u32 = 0xFFFF_FFFF;
const CFB_END: u32 = 0xFFFF_FFFE;

/// One entry of a compound file's directory.
#[derive(Debug, Clone)]
struct DirEntry {
    name: String,
    kind: u8,
    clsid: [u8; 16],
    start: u32,
    size: u64,
    left: u32,
    right: u32,
    child: u32,
}

/// The kinds of a directory entry.
const ENTRY_STORAGE: u8 = 1;
const ENTRY_STREAM: u8 = 2;
const ENTRY_ROOT: u8 = 5;

/// A compound file, read.
struct Compound {
    bytes: Vec<u8>,
    sector: usize,
    cutoff: u64,
    fat: Vec<u32>,
    minifat: Vec<u32>,
    mini_stream: Vec<u8>,
    entries: Vec<DirEntry>,
    paths: HashMap<String, usize>,
}

impl Compound {
    fn open(bytes: Vec<u8>) -> ReadResult<Compound> {
        if bytes.len() < 512 || bytes[..8] != CFB_SIGNATURE {
            return Err(fail("the file is not a compound file"));
        }
        let shift = u16_at(&bytes, 30);
        let sector = match shift {
            9 => 512,
            12 => 4096,
            _ => return Err(fail("the sector size of the compound file is not one this reader knows")),
        };
        if u16_at(&bytes, 32) != 6 {
            return Err(fail("the mini sector size of the compound file is not one this reader knows"));
        }
        let n_fat = u32_at(&bytes, 44) as usize;
        let first_dir = u32_at(&bytes, 48);
        let cutoff = u64::from(u32_at(&bytes, 56));
        let first_minifat = u32_at(&bytes, 60);
        let first_difat = u32_at(&bytes, 68);
        if n_fat > MAX_SECTORS || n_fat > bytes.len() / sector + 1 {
            return Err(fail("the compound file says it holds more tables than this reader reads"));
        }
        let mut compound = Compound {
            bytes,
            sector,
            cutoff,
            fat: Vec::new(),
            minifat: Vec::new(),
            mini_stream: Vec::new(),
            entries: Vec::new(),
            paths: HashMap::new(),
        };
        let mut fat_sectors: Vec<u32> = Vec::new();
        for index in 0..109 {
            let value = u32_at(&compound.bytes, 76 + index * 4);
            if value <= CFB_END.saturating_sub(2) && value != CFB_FREE {
                fat_sectors.push(value);
            }
        }
        let mut next = first_difat;
        let mut seen = 0usize;
        while next <= CFB_END.saturating_sub(2) && next != CFB_FREE && fat_sectors.len() < n_fat {
            seen += 1;
            if seen > MAX_SECTORS {
                return Err(fail("the chain of the compound file's table loops"));
            }
            let Some(part) = compound.sector(next) else {
                return Err(fail("the compound file's table points outside the file"));
            };
            let per = sector / 4 - 1;
            for index in 0..per {
                let value = u32_at(part, index * 4);
                if value <= CFB_END.saturating_sub(2) && value != CFB_FREE {
                    fat_sectors.push(value);
                }
            }
            next = u32_at(part, per * 4);
        }
        fat_sectors.truncate(n_fat);
        let mut fat: Vec<u32> = Vec::new();
        for number in fat_sectors {
            let Some(part) = compound.sector(number) else {
                return Err(fail("a table sector of the compound file is outside the file"));
            };
            for chunk in part.as_chunks::<4>().0 {
                fat.push(u32::from_le_bytes(*chunk));
            }
        }
        compound.fat = fat;
        let directory = compound.chain(first_dir, None, false)?;
        if directory.len() / 128 > MAX_DIR_ENTRIES {
            return Err(fail("the compound file has more directory entries than this reader reads"));
        }
        for chunk in directory.as_chunks::<128>().0 {
            let kind = chunk[66];
            if kind == 0 {
                continue;
            }
            let name_length = usize::from(u16_at(chunk, 64)).min(64);
            let units: Vec<u16> = chunk[..name_length]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .take_while(|unit| *unit != 0)
                .collect();
            let name = String::from_utf16_lossy(&units);
            let mut clsid = [0u8; 16];
            if let Some(slice) = chunk.get(80..96) {
                clsid.copy_from_slice(slice);
            }
            compound.entries.push(DirEntry {
                name,
                kind,
                clsid,
                start: u32_at(chunk, 116),
                size: u64_at(chunk, 120),
                left: u32_at(chunk, 68),
                right: u32_at(chunk, 72),
                child: u32_at(chunk, 76),
            });
        }
        let Some(root) = compound.entries.first().cloned() else {
            return Err(fail("the compound file has no directory"));
        };
        if root.kind != ENTRY_ROOT {
            return Err(fail("the first directory entry of the compound file is not its root"));
        }
        if first_minifat <= CFB_END.saturating_sub(2) && first_minifat != CFB_FREE {
            let bytes = compound.chain(first_minifat, None, false)?;
            compound.minifat = bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        }
        if root.start <= CFB_END.saturating_sub(2) && root.start != CFB_FREE && root.size > 0 {
            let size = root.size.min(compound.bytes.len() as u64) as usize;
            compound.mini_stream = compound.chain(root.start, Some(size), false)?;
        }
        compound.build_paths()?;
        Ok(compound)
    }

    fn sector(&self, number: u32) -> Option<&[u8]> {
        if number > CFB_END.saturating_sub(2) || number == CFB_FREE {
            return None;
        }
        let start = (usize::try_from(number).ok()?.checked_add(1)?).checked_mul(self.sector)?;
        let end = start.checked_add(self.sector)?;
        let bytes = self.bytes.get(start..end.min(self.bytes.len()))?;
        (!bytes.is_empty()).then_some(bytes)
    }

    fn chain(&self, start: u32, want: Option<usize>, mini: bool) -> ReadResult<Vec<u8>> {
        let mut out: Vec<u8> = Vec::new();
        let mut sector = start;
        let mut seen = 0usize;
        let unit = if mini { 64 } else { self.sector };
        loop {
            if mini {
                if sector > CFB_END.saturating_sub(2) || sector == CFB_FREE {
                    break;
                }
                let at = usize::try_from(sector).unwrap_or(usize::MAX).saturating_mul(unit);
                let Some(part) = self.mini_stream.get(at..at + unit) else { break };
                out.extend_from_slice(part);
            } else {
                let Some(part) = self.sector(sector) else { break };
                out.extend_from_slice(part);
            }
            seen += 1;
            if seen > MAX_SECTORS {
                return Err(fail("a chain of the compound file loops"));
            }
            if let Some(want) = want
                && out.len() >= want
            {
                out.truncate(want);
                return Ok(out);
            }
            let table = if mini { &self.minifat } else { &self.fat };
            let Some(next) = table.get(sector as usize).copied() else { break };
            if next > CFB_END.saturating_sub(2) || next == CFB_FREE || next == sector {
                break;
            }
            sector = next;
        }
        if let Some(want) = want {
            out.truncate(want);
        }
        Ok(out)
    }

    fn build_paths(&mut self) -> ReadResult<()> {
        if self.entries.is_empty() {
            return Err(fail("the compound file has no directory"));
        }
        self.paths.insert("/".to_string(), 0);
        let mut visited = vec![false; self.entries.len()];
        visited[0] = true;
        let mut stack: Vec<(u32, String)> = Vec::new();
        let root = &self.entries[0];
        let mut sibling = root.child;
        let mut walk: Vec<u32> = Vec::new();
        let mut hops = 0usize;
        while sibling != CFB_FREE && sibling != 0 {
            hops += 1;
            if hops > MAX_DIR_ENTRIES {
                return Err(fail("the directory tree of the compound file loops"));
            }
            let Some(entry) = self.entries.get(sibling as usize) else { break };
            if entry.left != CFB_FREE && entry.left != 0 {
                walk.push(entry.left);
            }
            if entry.right != CFB_FREE && entry.right != 0 {
                walk.push(entry.right);
            }
            if visited[sibling as usize] {
                break;
            }
            visited[sibling as usize] = true;
            let path = format!("/{}", entry.name);
            self.paths.insert(path.clone(), sibling as usize);
            if entry.kind == ENTRY_STORAGE {
                stack.push((sibling, path));
            }
            sibling = walk.pop().unwrap_or(CFB_FREE);
        }
        while let Some((parent_id, parent_path)) = stack.pop() {
            let Some(parent) = self.entries.get(parent_id as usize) else { continue };
            let mut next = parent.child;
            let mut stack_siblings: Vec<u32> = Vec::new();
            let mut seen_siblings = 0usize;
            while next != CFB_FREE && next != 0 {
                seen_siblings += 1;
                if seen_siblings > MAX_DIR_ENTRIES {
                    return Err(fail("the directory tree of the compound file loops"));
                }
                let Some(entry) = self.entries.get(next as usize) else { break };
                if entry.left != CFB_FREE && entry.left != 0 {
                    stack_siblings.push(entry.left);
                }
                if entry.right != CFB_FREE && entry.right != 0 {
                    stack_siblings.push(entry.right);
                }
                if visited[next as usize] {
                    next = stack_siblings.pop().unwrap_or(CFB_FREE);
                    continue;
                }
                visited[next as usize] = true;
                let path = format!("{parent_path}/{}", entry.name);
                self.paths.insert(path.clone(), next as usize);
                if entry.kind == ENTRY_STORAGE {
                    stack.push((next, path));
                }
                next = stack_siblings.pop().unwrap_or(CFB_FREE);
            }
        }
        Ok(())
    }

    fn entry(&self, path: &str) -> Option<&DirEntry> {
        self.paths.get(path).and_then(|index| self.entries.get(*index))
    }

    fn stream(&self, path: &str) -> ReadResult<Option<Vec<u8>>> {
        let Some(entry) = self.entry(path) else { return Ok(None) };
        if entry.kind != ENTRY_STREAM {
            return Ok(None);
        }
        if entry.size > MAX_STREAM {
            return Err(fail(format!("{path}: AAF stream exceeds 32 MiB")));
        }
        let size = usize::try_from(entry.size).map_err(|_| fail("stream size overflow"))?;
        let bytes = if entry.size < self.cutoff {
            self.chain(entry.start, Some(size), true)?
        } else {
            self.chain(entry.start, Some(size), false)?
        };
        Ok(Some(bytes))
    }
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    bytes.get(at..at + 2).and_then(|b| b.first_chunk::<2>()).map_or(0, |b| u16::from_le_bytes(*b))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).and_then(|b| b.first_chunk::<4>()).map_or(0, |b| u32::from_le_bytes(*b))
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    bytes.get(at..at + 8).and_then(|b| b.first_chunk::<8>()).map_or(0, |b| u64::from_le_bytes(*b))
}

fn read_u16(bytes: &[u8], at: usize) -> ReadResult<u16> {
    bytes
        .get(at..at + 2)
        .and_then(|b| b.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| fail("truncated AAF structure"))
}

fn read_u32(bytes: &[u8], at: usize) -> ReadResult<u32> {
    bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| fail("truncated AAF structure"))
}

// ------------------------------------------------------------------- AAF object model --

/// An AAF property: the form it was stored in and its bytes.
#[derive(Debug, Clone)]
struct Prop {
    form: u16,
    data: Vec<u8>,
}

/// One AAF object: a storage with a class and its properties.
#[derive(Debug, Clone)]
struct Obj {
    path: String,
    class: [u8; 16],
    props: HashMap<u16, Prop>,
}

/// The exact rational arithmetic of the AAF edit rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Q {
    n: i128,
    d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Q {
    fn new(n: i128, d: i128) -> ReadResult<Q> {
        if d == 0 {
            return Err(fail("zero denominator"));
        }
        let (n, d) = if d < 0 { (n.checked_neg(), d.checked_neg()) } else { (Some(n), Some(d)) };
        let (n, d) = n.zip(d).ok_or_else(|| fail("rational overflow"))?;
        let g = gcd(n, d).max(1);
        Ok(Q { n: n / g, d: d / g })
    }
    fn int(n: i64) -> Q {
        Q { n: i128::from(n), d: 1 }
    }
    fn add(self, o: Q) -> ReadResult<Q> {
        let n = self.n.checked_mul(o.d).zip(o.n.checked_mul(self.d)).and_then(|(a, b)| a.checked_add(b));
        let d = self.d.checked_mul(o.d);
        Q::new(n.ok_or_else(|| fail("rational overflow"))?, d.ok_or_else(|| fail("rational overflow"))?)
    }
    fn div(self, o: Q) -> ReadResult<Q> {
        let n = self.n.checked_mul(o.d);
        let d = self.d.checked_mul(o.n);
        Q::new(n.ok_or_else(|| fail("rational overflow"))?, d.ok_or_else(|| fail("rational overflow"))?)
    }
    fn lt(self, o: Q) -> bool {
        match (self.n.checked_mul(o.d), o.n.checked_mul(self.d)) {
            (Some(a), Some(b)) => a < b,
            _ => false,
        }
    }
    fn seconds(self) -> f64 {
        self.n as f64 / self.d as f64
    }
}

impl Obj {
    fn data(&self, pid: u16) -> Option<&[u8]> {
        self.props.get(&pid).filter(|prop| prop.form == SF_DATA).map(|prop| prop.data.as_slice())
    }
    fn has(&self, pid: u16) -> bool {
        self.props.contains_key(&pid)
    }
    fn bytes<const N: usize>(&self, pid: u16, what: &str) -> ReadResult<[u8; N]> {
        self.data(pid)
            .and_then(|data| data.first_chunk::<N>().copied())
            .ok_or_else(|| fail(format!("missing or short {what}")))
    }
    fn u32(&self, pid: u16, what: &str) -> ReadResult<u32> {
        self.bytes::<4>(pid, what).map(u32::from_le_bytes)
    }
    fn i64(&self, pid: u16, what: &str) -> ReadResult<i64> {
        self.bytes::<8>(pid, what).map(i64::from_le_bytes)
    }
    fn opt_u32(&self, pid: u16, what: &str) -> ReadResult<Option<u32>> {
        if self.has(pid) { self.u32(pid, what).map(Some) } else { Ok(None) }
    }
    fn rational(&self, pid: u16, what: &str) -> ReadResult<Q> {
        let bytes = self.bytes::<8>(pid, what)?;
        let n = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let d = i32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        Q::new(i128::from(n), i128::from(d))
    }
    fn string(&self, pid: u16) -> Option<String> {
        self.data(pid).map(utf16).filter(|value| !value.is_empty())
    }
    fn length(&self) -> ReadResult<i64> {
        self.i64(PID_COMPONENT_LENGTH, "component Length")
    }
    fn is(&self, class_id: [u8; 16]) -> bool {
        self.class == class_id
    }
    fn kind(&self) -> &'static str {
        if self.is(CLASS_COMPOSITION_MOB) {
            "CompositionMob"
        } else if self.is(CLASS_MASTER_MOB) {
            "MasterMob"
        } else if self.is(CLASS_SOURCE_MOB) {
            "SourceMob"
        } else if self.is(CLASS_TIMELINE_SLOT) {
            "TimelineMobSlot"
        } else if self.is(CLASS_SEQUENCE) {
            "Sequence"
        } else if self.is(CLASS_SOURCE_CLIP) {
            "SourceClip"
        } else if self.is(CLASS_FILLER) {
            "Filler"
        } else if self.is(CLASS_TIMECODE) {
            "Timecode"
        } else if self.is(CLASS_TRANSITION) {
            "Transition"
        } else if self.is(CLASS_WAVE_DESCRIPTOR) {
            "WAVEDescriptor"
        } else if self.is(CLASS_PCM_DESCRIPTOR) {
            "PCMDescriptor"
        } else {
            "an unknown class"
        }
    }
}

fn utf16(data: &[u8]) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// `urn:smpte:umid:` text for a 32-byte MobID.
fn mob_urn(bytes: &[u8; 32]) -> String {
    let label: Vec<String> =
        bytes[..12].chunks(4).map(|c| c.iter().map(|x| format!("{x:02x}")).collect::<String>()).collect();
    let label = label.join(".");
    let head = format!(
        "urn:smpte:umid:{label}.{:02x}{:02x}{:02x}{:02x}",
        bytes[12], bytes[13], bytes[14], bytes[15]
    );
    let data1 = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let data2 = u16::from_le_bytes([bytes[20], bytes[21]]);
    let data3 = u16::from_le_bytes([bytes[22], bytes[23]]);
    let d4 = &bytes[24..32];
    let d4a = format!("{:02x}{:02x}{:02x}{:02x}", d4[0], d4[1], d4[2], d4[3]);
    let d4b = format!("{:02x}{:02x}{:02x}{:02x}", d4[4], d4[5], d4[6], d4[7]);
    if bytes[11] == 0 && d4[..6] == [0x06, 0x0E, 0x2B, 0x34, 0x7F, 0x7F] {
        format!("{head}.{d4a}.{d4b}.{data1:08x}.{data2:04x}{data3:04x}")
    } else {
        format!("{head}.{data1:08x}.{data2:04x}{data3:04x}.{d4a}.{d4b}")
    }
}

/// The reading of one AAF file.
struct Store {
    compound: Compound,
    objects: HashMap<String, Obj>,
    property_bytes: usize,
}

impl Store {
    fn open(compound: Compound) -> ReadResult<Store> {
        Ok(Store { compound, objects: HashMap::new(), property_bytes: 0 })
    }

    fn object(&mut self, path: &str) -> ReadResult<Obj> {
        if let Some(object) = self.objects.get(path) {
            return Ok(object.clone());
        }
        if self.objects.len() >= MAX_OBJECTS {
            return Err(fail("too many AAF objects"));
        }
        let Some(entry) = self.compound.entry(path) else {
            return Err(fail(format!("{path}: there is no such AAF object")));
        };
        if entry.kind != ENTRY_STORAGE && entry.kind != ENTRY_ROOT {
            return Err(fail(format!("{path}: not an AAF object")));
        }
        let class = entry.clsid;
        let props_path = if path == "/" { "/properties".to_string() } else { format!("{path}/properties") };
        let stream =
            self.compound.stream(&props_path)?.ok_or_else(|| fail(format!("{path}: missing properties")))?;
        if stream.first() != Some(&0x4c) {
            return Err(fail("unsupported AAF byte order"));
        }
        let count = usize::from(read_u16(&stream, 2)?);
        let index_len = count.checked_mul(6).ok_or_else(|| fail("AAF property index overflow"))?;
        let index = stream.get(4..4 + index_len).ok_or_else(|| fail("truncated AAF property index"))?;
        let mut payload_at = 4 + index_len;
        let mut props: HashMap<u16, Prop> = HashMap::new();
        for chunk in index.as_chunks::<6>().0 {
            let pid = u16::from_le_bytes([chunk[0], chunk[1]]);
            let form = u16::from_le_bytes([chunk[2], chunk[3]]);
            let len = usize::from(u16::from_le_bytes([chunk[4], chunk[5]]));
            let end = payload_at.checked_add(len).ok_or_else(|| fail("AAF property payload overflow"))?;
            let payload = stream.get(payload_at..end).ok_or_else(|| fail("truncated AAF property value"))?;
            payload_at = end;
            props.insert(pid, Prop { form, data: payload.to_vec() });
        }
        self.property_bytes = self
            .property_bytes
            .checked_add(stream.len())
            .filter(|total| *total <= MAX_PROPERTY_BYTES)
            .ok_or_else(|| fail("AAF retained property data exceeds 128 MiB"))?;
        let object = Obj { path: path.to_string(), class, props };
        self.objects.insert(path.to_string(), object.clone());
        Ok(object)
    }

    fn child_path(parent: &Obj, name: &str) -> String {
        if parent.path == "/" { format!("/{name}") } else { format!("{}/{name}", parent.path) }
    }

    fn reference(parent: &Obj, pid: u16, form: u16) -> Option<String> {
        parent.props.get(&pid).filter(|prop| prop.form == form).map(|prop| utf16(&prop.data))
    }

    fn strong(&mut self, parent: &Obj, pid: u16, what: &str) -> ReadResult<Obj> {
        let name =
            Self::reference(parent, pid, SF_STRONG_REF).ok_or_else(|| fail(format!("missing {what}")))?;
        self.object(&Self::child_path(parent, &name))
    }

    fn opt_strong(&mut self, parent: &Obj, pid: u16, what: &str) -> ReadResult<Option<Obj>> {
        if parent.has(pid) { self.strong(parent, pid, what).map(Some) } else { Ok(None) }
    }

    fn vector(&mut self, parent: &Obj, pid: u16, what: &str, required: bool) -> ReadResult<Vec<Obj>> {
        let Some(name) = Self::reference(parent, pid, SF_STRONG_VECTOR) else {
            return if required { Err(fail(format!("missing {what}"))) } else { Ok(Vec::new()) };
        };
        let index = self
            .compound
            .stream(&Self::child_path(parent, &format!("{name} index")))?
            .ok_or_else(|| fail(format!("missing {what} index")))?;
        let count = read_u32(&index, 0)? as usize;
        if count > MAX_ITEMS {
            return Err(fail(format!("too many {what}")));
        }
        let mut seen = HashSet::new();
        let mut objects = Vec::with_capacity(count);
        for i in 0..count {
            let key = read_u32(&index, 12 + 4 * i)?;
            if !seen.insert(key) {
                return Err(fail(format!("duplicate local reference in {what}")));
            }
            objects.push(self.object(&Self::child_path(parent, &format!("{name}{{{key:x}}}")))?);
        }
        Ok(objects)
    }

    fn set(&mut self, parent: &Obj, pid: u16, what: &str) -> ReadResult<Vec<Obj>> {
        let Some(name) = Self::reference(parent, pid, SF_STRONG_SET) else { return Ok(Vec::new()) };
        let index = self
            .compound
            .stream(&Self::child_path(parent, &format!("{name} index")))?
            .ok_or_else(|| fail(format!("missing {what} index")))?;
        let count = read_u32(&index, 0)? as usize;
        let key_size = usize::from(*index.get(14).ok_or_else(|| fail(format!("truncated {what} index")))?);
        if count > MAX_ITEMS || !matches!(key_size, 16 | 32) {
            return Err(fail(format!("unsupported {what} index")));
        }
        let entry = 8 + key_size;
        let mut seen = HashSet::new();
        let mut objects = Vec::with_capacity(count);
        for i in 0..count {
            let at = 15 + entry * i;
            let local = read_u32(&index, at)?;
            if !seen.insert(local) {
                return Err(fail(format!("duplicate local reference in {what}")));
            }
            objects.push(self.object(&Self::child_path(parent, &format!("{name}{{{local:x}}}")))?);
        }
        Ok(objects)
    }
}

// ------------------------------------------------------------------- the reading --

/// One source a composition plays.
#[derive(Debug, Clone)]
struct SourceInfo {
    key: String,
    name: String,
    path: String,
    url: String,
    channels: Option<u16>,
    frames: Option<u64>,
    sample_rate: Option<u32>,
}

/// One edit of a track.
#[derive(Debug, Clone)]
struct Edit {
    name: String,
    source: String,
    start: Q,
    end: Q,
    offset: Q,
}

/// One track of the composition.
#[derive(Debug, Clone)]
struct TrackInfo {
    name: String,
    edits: Vec<Edit>,
}

/// The analysis of one AAF file.
struct Analysis {
    name: String,
    timecode_start: Q,
    frame_rate: Option<(Q, bool)>,
    tracks: Vec<TrackInfo>,
    sources: Vec<SourceInfo>,
    warnings: Vec<String>,
}

struct Reader {
    store: Store,
    mobs: HashMap<String, Obj>,
    base: PathBuf,
    sources: Vec<SourceInfo>,
    warnings: Vec<String>,
}

impl Reader {
    fn rate(slot: &Obj) -> ReadResult<Q> {
        if !slot.is(CLASS_TIMELINE_SLOT) || slot.i64(PID_SLOT_ORIGIN, "slot Origin")? != 0 {
            let id = slot.u32(PID_SLOT_ID, "SlotID").map(|id| id.to_string()).unwrap_or_default();
            return Err(fail(format!("Unsupported slot/origin: {} {id}", slot.kind())));
        }
        let rate = slot.rational(PID_SLOT_EDIT_RATE, "slot EditRate")?;
        if rate.n <= 0 {
            return Err(fail("Edit rate must be positive"));
        }
        Ok(rate)
    }

    fn slot_of(&mut self, mob: &Obj, slot_id: u32) -> ReadResult<Option<Obj>> {
        for slot in self.store.vector(mob, PID_MOB_SLOTS, "mob slots", true)? {
            if slot.u32(PID_SLOT_ID, "SlotID")? == slot_id {
                return Ok(Some(slot));
            }
        }
        Ok(None)
    }

    fn slot_length(&mut self, slot: &Obj) -> ReadResult<i64> {
        let segment = self.store.strong(slot, PID_SLOT_SEGMENT, "slot Segment")?;
        if !segment.is(CLASS_SEQUENCE) {
            return segment.length();
        }
        let mut total = 0i64;
        for component in self.store.vector(&segment, PID_SEQUENCE_COMPONENTS, "sequence components", true)? {
            let length = component.length()?;
            total = if component.is(CLASS_TRANSITION) {
                total.checked_sub(length)
            } else {
                total.checked_add(length)
            }
            .ok_or_else(|| fail("length overflow"))?;
        }
        Ok(total)
    }

    fn resolve(
        &mut self,
        clip: &Obj,
        incoming: Q,
        offset: Q,
        seen: &mut Vec<(String, u32)>,
    ) -> ReadResult<(String, Q)> {
        if !clip.is(CLASS_SOURCE_CLIP) {
            return Err(fail(format!("Unsupported source chain component: {}", clip.kind())));
        }
        let id = clip.bytes::<32>(PID_SOURCE_ID, "SourceID").ok();
        let slot_id = clip.u32(PID_SOURCE_SLOT_ID, "SourceMobSlotID")?;
        let urn = id.filter(|b| b.iter().any(|x| *x != 0)).map(|b| mob_urn(&b));
        let mob = urn.as_ref().and_then(|u| self.mobs.get(u)).cloned();
        let Some(mob) = mob else {
            return Err(fail(format!(
                "Unresolved SourceClip MobID/slot: {}/{slot_id}",
                urn.unwrap_or_default()
            )));
        };
        let key = urn.unwrap_or_default();
        let slot = self
            .slot_of(&mob, slot_id)?
            .ok_or_else(|| fail(format!("Unresolved SourceClip MobID/slot: {key}/{slot_id}")))?;
        if seen.contains(&(key.clone(), slot_id)) || seen.len() >= MAX_SOURCE_DEPTH {
            return Err(fail("Cyclic or too deep source chain"));
        }
        let rate = Self::rate(&slot)?;
        let start = clip.i64(PID_START_TIME, "SourceClip StartTime")?;
        let offset = offset.add(Q::int(start).div(rate)?)?;
        let name = mob.string(PID_MOB_NAME);
        if mob.is(CLASS_SOURCE_MOB) {
            let descriptor = self.store.opt_strong(&mob, PID_SOURCE_MOB_DESCRIPTOR, "EssenceDescription")?;
            if let Some(descriptor) =
                descriptor.filter(|d| d.is(CLASS_WAVE_DESCRIPTOR) || d.is(CLASS_PCM_DESCRIPTOR))
            {
                return self.file_source(&mob, &slot, &descriptor, key, offset);
            }
        }
        if !mob.is(CLASS_MASTER_MOB) {
            return Err(fail(format!("Unsupported referenced mob/descriptor: {}", name.unwrap_or_default())));
        }
        let window_end = offset.add(Q::int(clip.length()?).div(incoming)?)?;
        let slot_end = Q::int(self.slot_length(&slot)?).div(rate)?;
        if offset.lt(Q::int(0)) || slot_end.lt(window_end) {
            return Err(fail(format!("SourceClip exceeds master slot: {}", name.unwrap_or_default())));
        }
        let segment = self.store.strong(&slot, PID_SLOT_SEGMENT, "slot Segment")?;
        if !segment.is(CLASS_SOURCE_CLIP) {
            return Err(fail(format!("Unsupported master segment: {}", segment.kind())));
        }
        seen.push((key, slot_id));
        self.resolve(&segment, rate, offset, seen)
    }

    fn file_source(
        &mut self,
        mob: &Obj,
        slot: &Obj,
        descriptor: &Obj,
        key: String,
        offset: Q,
    ) -> ReadResult<(String, Q)> {
        let physical = slot.opt_u32(PID_SLOT_PHYSICAL, "PhysicalTrackNumber")?;
        if !matches!(physical, None | Some(0 | 1)) {
            return Err(fail("Physical channel selection / split stereo unsupported"));
        }
        if self.sources.iter().any(|source| source.key == key) {
            return Ok((key, offset));
        }
        let name = mob.string(PID_MOB_NAME);
        let locators = self.store.vector(descriptor, PID_DESCRIPTOR_LOCATORS, "locators", false)?;
        let urls: Vec<String> = locators
            .iter()
            .map(|locator| locator.data(PID_URL_STRING).map(utf16).unwrap_or_default())
            .collect();
        let [url] = urls.as_slice() else {
            return Err(fail(format!("Expected one unambiguous WAV locator: {}", name.unwrap_or_default())));
        };
        let resolved = locator_path(url, &self.base)?;
        let path = resolved.to_string_lossy().to_string();
        let mut channels = None;
        let mut frames = None;
        let mut sample_rate = None;
        if let Ok(info) = wav_info(&resolved) {
            channels = Some(info.channels);
            frames = Some(info.frames);
            sample_rate = Some(info.sample_rate);
        } else {
            self.warnings.push(format!("Missing media: {path}; locator={url}"));
        }
        let stem = resolved.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // The descriptor's own facts: a descriptor that says a rate or a
        // length is reported beside the file's own header.
        if let Ok(rate) = descriptor.rational(PID_SAMPLE_RATE, "SampleRate") {
            let declared = rate.seconds().round() as i64;
            if let Some(found) = sample_rate
                && declared != i64::from(found)
            {
                self.warnings.push(format!(
                    "Descriptor/file sample rates differ: {} ({declared} and {found})",
                    name.clone().unwrap_or_default()
                ));
            }
        }
        if let Ok(length) = descriptor.i64(PID_FILE_LENGTH, "Length")
            && let Some(found) = frames
            && length >= 0
            && length as u64 != found
        {
            self.warnings.push(format!(
                "Descriptor/file lengths differ: {} ({length} and {found})",
                name.clone().unwrap_or_default()
            ));
        }
        if descriptor.is(CLASS_PCM_DESCRIPTOR)
            && let Ok(Some(declared)) = descriptor.opt_u32(PID_CHANNELS, "Channels")
            && let Some(found) = channels
            && declared != u32::from(found)
        {
            self.warnings.push(format!(
                "Descriptor/file channel counts differ: {} ({declared} and {found})",
                name.clone().unwrap_or_default()
            ));
        }
        self.sources.push(SourceInfo {
            key: key.clone(),
            name: name.unwrap_or(stem),
            path,
            url: url.clone(),
            channels,
            frames,
            sample_rate,
        });
        Ok((key, offset))
    }
}

/// A PCM WAV header's facts, read from the header and not the samples.
struct WavInfo {
    channels: u16,
    sample_rate: u32,
    frames: u64,
}

fn wav_info(path: &Path) -> Result<WavInfo, String> {
    let mut file = std::fs::File::open(path).map_err(|error| format!("{error}"))?;
    let mut head = [0u8; 12];
    file.read_exact(&mut head).map_err(|_| "not a RIFF/WAVE file".to_string())?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }
    let mut format: Option<(u32, u16, u16)> = None;
    for _ in 0..4096 {
        let mut chunk = [0u8; 8];
        if file.read_exact(&mut chunk).is_err() {
            break;
        }
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let padded = u64::from(size) + u64::from(size & 1);
        match &chunk[..4] {
            b"fmt " => {
                let mut data = vec![0u8; usize::try_from(size.min(64)).unwrap_or(64)];
                file.read_exact(&mut data).map_err(|_| "truncated WAV fmt chunk".to_string())?;
                let channel_bytes = data.get(2..4).ok_or("truncated WAV fmt chunk")?;
                let channels = u16::from_le_bytes([channel_bytes[0], channel_bytes[1]]);
                let rate_bytes = data.get(4..8).ok_or("truncated WAV fmt chunk")?;
                let sample_rate =
                    u32::from_le_bytes([rate_bytes[0], rate_bytes[1], rate_bytes[2], rate_bytes[3]]);
                let bit_bytes = data.get(14..16).ok_or("truncated WAV fmt chunk")?;
                let bits = u16::from_le_bytes([bit_bytes[0], bit_bytes[1]]);
                format = Some((sample_rate, channels, bits));
                let rest = padded.saturating_sub(data.len() as u64).min(i64::MAX as u64) as i64;
                file.seek(SeekFrom::Current(rest)).map_err(|error| error.to_string())?;
            }
            b"data" => {
                let (sample_rate, channels, bits) = format.ok_or("WAV data before fmt chunk")?;
                let frame = u64::from(channels) * u64::from(bits.div_ceil(8));
                if frame == 0 || sample_rate == 0 {
                    return Err("invalid WAV format".to_string());
                }
                return Ok(WavInfo { channels, sample_rate, frames: u64::from(size) / frame });
            }
            _ => {
                file.seek(SeekFrom::Current(padded.min(i64::MAX as u64) as i64))
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    Err("WAV data chunk not found".to_string())
}

/// Local path from a NetworkLocator URL (`file:` or scheme-less), percent-decoded.
fn locator_path(url: &str, base: &Path) -> ReadResult<PathBuf> {
    let mut rest = url;
    let mut scheme = String::new();
    if let Some(index) = url.find(':') {
        let prefix = &url[..index];
        if prefix.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && prefix.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        {
            scheme = prefix.to_ascii_lowercase();
            rest = &url[index + 1..];
        }
    }
    let mut netloc = "";
    if let Some(after) = rest.strip_prefix("//") {
        let end = after.find(['/', '?', '#']).unwrap_or(after.len());
        netloc = &after[..end];
        rest = &after[end..];
    }
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    if !matches!(scheme.as_str(), "" | "file") || !matches!(netloc, "" | "localhost") {
        return Err(fail(format!("Unsupported non-local locator: {url}")));
    }
    if !query.is_empty() || !fragment.is_empty() {
        return Err(fail(format!("Locator must escape special characters: {url}")));
    }
    let decoded = percent_decode(path);
    if decoded.ends_with(['/', '\\']) {
        return Err(fail(format!("Locator does not name a file: {url}")));
    }
    if decoded.contains('\0') {
        return Err(fail(format!("Locator contains a NUL byte: {url}")));
    }
    let candidate = PathBuf::from(decoded);
    if candidate.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(fail(format!("Locator must not contain `..`: {url}")));
    }
    if !matches!(candidate.components().next_back(), Some(Component::Normal(_))) {
        return Err(fail(format!("Locator does not name a file: {url}")));
    }
    if candidate.has_root() {
        return Ok(candidate);
    }
    if !candidate.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(fail(format!("Relative locator escapes the AAF folder: {url}")));
    }
    Ok(base.join(candidate))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(value)) => {
                out.push(value);
                index += 3;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Read one composition of an AAF file and say what it holds.
fn analyze(
    bytes: Vec<u8>,
    base: PathBuf,
    default_name: &str,
    composition: Option<&str>,
) -> ReadResult<Analysis> {
    let compound = Compound::open(bytes)?;
    let mut store = Store::open(compound)?;
    let root = store.object("/")?;
    let header = store.strong(&root, PID_HEADER, "Header")?;
    let content = store.strong(&header, PID_HEADER_CONTENT, "ContentStorage")?;
    let all = store.set(&content, PID_CONTENT_MOBS, "mobs")?;
    if all.len() > MAX_ITEMS {
        return Err(fail("Too many mobs"));
    }
    let mut mobs = HashMap::new();
    let mut compositions = Vec::new();
    for mob in all {
        let urn = mob_urn(&mob.bytes::<32>(PID_MOB_ID, "MobID")?);
        if mob.is(CLASS_COMPOSITION_MOB) {
            compositions.push((urn.clone(), mob.clone()));
        }
        mobs.insert(urn, mob);
    }
    if let Some(id) = composition {
        compositions.retain(|(urn, _)| urn == id);
    }
    let [(_, selected)] = compositions.as_slice() else {
        let listed: Vec<String> = compositions
            .iter()
            .map(|(urn, mob)| format!("({:?}, {urn:?})", mob.string(PID_MOB_NAME).unwrap_or_default()))
            .collect();
        return Err(fail(format!("Choose exactly one composition by MobID: [{}]", listed.join(", "))));
    };
    let comp = selected.clone();
    let mut reader = Reader { store, mobs, base, sources: Vec::new(), warnings: Vec::new() };
    let mut tracks = Vec::new();
    let mut frame_rate = None;
    let mut timecode_start = Q::int(0);
    let mut count = 0usize;
    let slots = reader.store.vector(&comp, PID_MOB_SLOTS, "composition slots", true)?;
    for slot in slots {
        if tracks.len() >= MAX_ITEMS {
            return Err(fail("Too many tracks"));
        }
        let rate = Reader::rate(&slot)?;
        let segment = reader.store.strong(&slot, PID_SLOT_SEGMENT, "slot Segment")?;
        let slot_id = slot.u32(PID_SLOT_ID, "SlotID")?;
        if segment.is(CLASS_TIMECODE) {
            if frame_rate.is_some() {
                return Err(fail("Multiple timecode slots unsupported"));
            }
            let fps = u16::from_le_bytes(segment.bytes::<2>(PID_TIMECODE_FPS, "Timecode FPS")?);
            let drop = segment.bytes::<1>(PID_TIMECODE_DROP, "Timecode Drop")?[0] != 0;
            if rate.seconds().round() as i64 != i64::from(fps) {
                return Err(fail("Timecode FPS disagrees with edit rate"));
            }
            frame_rate = Some((rate, drop));
            let start = segment.i64(PID_TIMECODE_START, "Timecode Start")?;
            timecode_start = Q::int(start).div(rate)?;
            continue;
        }
        let physical = slot.opt_u32(PID_SLOT_PHYSICAL, "PhysicalTrackNumber")?;
        let fallback = format!("Audio {}", physical.unwrap_or(slot_id));
        let name = match slot.string(PID_SLOT_NAME) {
            Some(name) => name,
            None => {
                reader.warnings.push(format!("Unnamed AAF slot {slot_id}: assigned {fallback}"));
                fallback
            }
        };
        let items = if segment.is(CLASS_SEQUENCE) {
            reader.store.vector(&segment, PID_SEQUENCE_COMPONENTS, "sequence components", true)?
        } else {
            vec![segment.clone()]
        };
        let mut cursor = 0i64;
        let mut edits = Vec::new();
        for item in items {
            count += 1;
            if count > MAX_ITEMS {
                return Err(fail("Too many components"));
            }
            let length = item.length()?;
            if length < 0 {
                return Err(fail("Negative component length"));
            }
            if item.is(CLASS_FILLER) {
                cursor = cursor.checked_add(length).ok_or_else(|| fail("length overflow"))?;
                continue;
            }
            if !item.is(CLASS_SOURCE_CLIP) {
                return Err(fail(format!("Unsupported component in {name}: {}", item.kind())));
            }
            let (source_key, offset) = reader.resolve(&item, rate, Q::int(0), &mut Vec::new())?;
            let source_name = reader
                .sources
                .iter()
                .find(|source| source.key == source_key)
                .map(|source| source.name.clone())
                .unwrap_or_default();
            let clip_name = item
                .bytes::<32>(PID_SOURCE_ID, "SourceID")
                .ok()
                .and_then(|id| reader.mobs.get(&mob_urn(&id)))
                .and_then(|mob| mob.string(PID_MOB_NAME))
                .unwrap_or(source_name);
            let end = cursor.checked_add(length).ok_or_else(|| fail("length overflow"))?;
            edits.push(Edit {
                name: clip_name,
                source: source_key,
                start: Q::int(cursor).div(rate)?,
                end: Q::int(end).div(rate)?,
                offset,
            });
            cursor = end;
        }
        if segment.is(CLASS_SEQUENCE) && segment.length()? != cursor {
            return Err(fail("Sequence declared length differs from components"));
        }
        tracks.push(TrackInfo { name, edits });
    }
    if reader.sources.is_empty() && !tracks.is_empty() {
        return Err(fail("Require at least one source and a single source sample rate; no resampling yet"));
    }
    let mut rates: Vec<u32> = reader.sources.iter().filter_map(|source| source.sample_rate).collect();
    rates.sort_unstable();
    rates.dedup();
    if rates.len() > 1 {
        return Err(fail("Require at least one source and a single source sample rate; no resampling yet"));
    }
    let name = comp.string(PID_MOB_NAME).unwrap_or_else(|| default_name.to_string());
    Ok(Analysis {
        name,
        timecode_start,
        frame_rate,
        tracks,
        sources: reader.sources,
        warnings: reader.warnings,
    })
}

/// The sentence an engine error carries for a failure of the reading.
fn engine_error(id: &str, failure: Failure) -> EngineError {
    EngineError::Failed { id: id.to_string(), message: failure }
}

/// The analysis, as the answer a command gives.
fn analysis_json(analysis: &Analysis) -> craftkit_sdk::serde_json::Value {
    let tracks: Vec<craftkit_sdk::serde_json::Value> = analysis
        .tracks
        .iter()
        .map(|track| {
            let edits: Vec<craftkit_sdk::serde_json::Value> = track
                .edits
                .iter()
                .map(|edit| {
                    json!({
                        "name": edit.name,
                        "source": edit.source,
                        "start": edit.start.seconds(),
                        "end": edit.end.seconds(),
                        "offset": edit.offset.seconds(),
                    })
                })
                .collect();
            json!({ "name": track.name, "edits": edits })
        })
        .collect();
    let sources: Vec<craftkit_sdk::serde_json::Value> = analysis
        .sources
        .iter()
        .map(|source| {
            json!({
                "key": source.key,
                "name": source.name,
                "path": source.path,
                "locator": source.url,
                "found": source.channels.is_some(),
                "channels": source.channels,
                "frames": source.frames,
                "sample_rate": source.sample_rate,
            })
        })
        .collect();
    json!({
        "format": "aaf",
        "name": analysis.name,
        "sample_rate": analysis.sources.iter().find_map(|source| source.sample_rate),
        "timecode_start": analysis.timecode_start.seconds(),
        "frame_rate": analysis.frame_rate.map(|(rate, drop)| json!({
            "rate": rate.seconds(),
            "drop": drop,
        })),
        "tracks": tracks,
        "sources": sources,
        "warnings": analysis.warnings,
    })
}

commands! {
    /// **Analyze an AAF interchange file**.
    ///
    /// The file is read and its composition is reported: the tracks, the
    /// edits on them and the files the edits play, with each locator
    /// resolved and the WAVE header measured when the file is found.
    /// Nothing is written to the document.
    ///
    /// A file that is not there, a file that is not a compound file, a
    /// compound file that is not an AAF, a composition that is not there
    /// or is ambiguous, and every structure outside the subset this
    /// reader knows are **refused** by name.
    sound.interchange.analyze {
        area: "sound",
        layer: "sound",
        icon: "list",
        menu: ("File", "Analyze Interchange"),
        params: {
            /// Where the interchange file is.
            path: Text,
            /// The folder a relative locator is resolved under. The
            /// file's own folder without it.
            media_dir: Option<Text>,
            /// Which composition to analyze, by MobID, when the file
            /// holds more than one.
            composition: Option<Text>,
        },
        run: {
            let id = "sound.interchange.analyze".to_string();
            let path = self.path.0.clone();
            let metadata = std::fs::metadata(&path).map_err(|error| {
                engine_error(&id, fail(format!("the interchange file `{path}` cannot be read: {error}")))
            })?;
            if metadata.len() > MAX_INTERCHANGE_BYTES {
                return Err(engine_error(&id, fail(format!("the interchange file `{path}` is larger than 512 MiB"))));
            }
            let bytes = std::fs::read(&path).map_err(|error| {
                engine_error(&id, fail(format!("the interchange file `{path}` cannot be read: {error}")))
            })?;
            let file = Path::new(&path);
            let base = match &self.media_dir {
                Some(directory) if !directory.0.trim().is_empty() => PathBuf::from(&directory.0),
                _ => file.parent().map(Path::to_path_buf).unwrap_or_default(),
            };
            let default_name = file.file_stem().map(|stem| stem.to_string_lossy().to_string()).unwrap_or_default();
            let analysis = analyze(bytes, base, &default_name, self.composition.as_ref().map(|value| value.0.as_str()))
                .map_err(|failure| engine_error(&id, failure))?;
            let tracks = analysis.tracks.len();
            let edits: usize = analysis.tracks.iter().map(|track| track.edits.len()).sum();
            let sources = analysis.sources.len();
            Ok(Outcome::new(format!("the interchange file `{path}` holds {tracks} track(s), {edits} edit(s) and {sources} source(s)"))
                .with_data(analysis_json(&analysis)))

        }
    }
}
