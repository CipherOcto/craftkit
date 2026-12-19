//! The **interchange analysis**: an AAF file is read and the analysis says
//! what it holds, and a file the battery cannot read is refused by name.

use std::collections::HashMap;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_sound::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the sound battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path =
        craftkit_scratch::dir(&format!("craftkit-v2-interchange-{name}")).expect("the directory is made");
    path.to_string_lossy().to_string()
}

// ------------------------------------------------------------------- AAF fixture --

const SF_DATA: u16 = 0x82;
const SF_STRONG_REF: u16 = 0x22;
const SF_STRONG_VECTOR: u16 = 0x32;
const SF_STRONG_SET: u16 = 0x3A;

const PID_HEADER: u16 = 0x0002;
const PID_COMPONENT_LENGTH: u16 = 0x0202;
const PID_SEQUENCE_COMPONENTS: u16 = 0x1001;
const PID_SOURCE_ID: u16 = 0x1101;
const PID_SOURCE_SLOT_ID: u16 = 0x1102;
const PID_START_TIME: u16 = 0x1201;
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
const PID_URL_STRING: u16 = 0x4001;
const PID_HEADER_CONTENT: u16 = 0x3B03;

/// The class ids of the fixture's objects, in on-disk AUID order.
const fn class(xx: u8) -> [u8; 16] {
    [0x01, 0x01, 0x01, 0x0D, 0x01, 0x01, 0x00, xx, 0x06, 0x0E, 0x2B, 0x34, 0x02, 0x06, 0x01, 0x01]
}
const CLASS_HEADER: [u8; 16] = class(0x2F);
const CLASS_CONTENT_STORAGE: [u8; 16] = class(0x18);
const CLASS_COMPOSITION_MOB: [u8; 16] = class(0x35);
const CLASS_MASTER_MOB: [u8; 16] = class(0x36);
const CLASS_SOURCE_MOB: [u8; 16] = class(0x37);
const CLASS_TIMELINE_SLOT: [u8; 16] = class(0x3B);
const CLASS_SEQUENCE: [u8; 16] = class(0x0F);
const CLASS_SOURCE_CLIP: [u8; 16] = class(0x11);
const CLASS_FILLER: [u8; 16] = class(0x09);
const CLASS_WAVE_DESCRIPTOR: [u8; 16] = class(0x2C);
const CLASS_NETWORK_LOCATOR: [u8; 16] = class(0x32);

/// A node of the compound file the fixture writes: a storage with
/// children or a stream with bytes.
struct Node {
    name: String,
    kind: u8,
    clsid: [u8; 16],
    data: Vec<u8>,
    children: Vec<Node>,
}

fn storage(name: &str, clsid: [u8; 16], children: Vec<Node>) -> Node {
    Node { name: name.to_string(), kind: 1, clsid, data: Vec::new(), children }
}

fn stream(name: &str, data: Vec<u8>) -> Node {
    Node { name: name.to_string(), kind: 2, clsid: [0; 16], data, children: Vec::new() }
}

/// A properties stream of those `(pid, form, payload)` records.
fn properties(pairs: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(0x4c);
    out.push(0x20);
    out.extend_from_slice(&(pairs.len() as u16).to_le_bytes());
    for (pid, form, payload) in pairs {
        out.extend_from_slice(&pid.to_le_bytes());
        out.extend_from_slice(&form.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    }
    for (_, _, payload) in pairs {
        out.extend_from_slice(payload);
    }
    out
}

fn utf16(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

fn u32_bytes(value: u32) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

fn i64_bytes(value: i64) -> Vec<u8> {
    value.to_le_bytes().to_vec()
}

fn rational(n: i32, d: i32) -> Vec<u8> {
    let mut out = n.to_le_bytes().to_vec();
    out.extend_from_slice(&d.to_le_bytes());
    out
}

fn mob_id(seed: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = seed.wrapping_mul(31).wrapping_add(index as u8);
    }
    bytes
}

/// A strong-reference vector's index stream.
fn vector_index(keys: &[u32]) -> Vec<u8> {
    let mut out = vec![0u8; 12 + 4 * keys.len()];
    out[..4].copy_from_slice(&(keys.len() as u32).to_le_bytes());
    for (index, key) in keys.iter().enumerate() {
        let at = 12 + 4 * index;
        out[at..at + 4].copy_from_slice(&key.to_le_bytes());
    }
    out
}

/// A strong-reference set's index stream.
fn set_index(locals: &[u32], key_size: usize) -> Vec<u8> {
    let entry = 8 + key_size;
    let mut out = vec![0u8; 15 + entry * locals.len()];
    out[..4].copy_from_slice(&(locals.len() as u32).to_le_bytes());
    out[14] = key_size as u8;
    for (index, local) in locals.iter().enumerate() {
        let at = 15 + entry * index;
        out[at..at + 4].copy_from_slice(&local.to_le_bytes());
    }
    out
}

/// The AAF fixture: one composition "Song" with one audio track
/// "Dialogue", one edit "Tone" playing a one-second `tone.wav`.
fn aaf_fixture(composition_id: Vec<u8>, master_id: Vec<u8>, source_id: Vec<u8>) -> Vec<u8> {
    let root_props = properties(&[(PID_HEADER, SF_STRONG_REF, utf16("Header"))]);
    let header_props = properties(&[(PID_HEADER_CONTENT, SF_STRONG_REF, utf16("ContentStorage"))]);
    let content_props = properties(&[(PID_CONTENT_MOBS, SF_STRONG_SET, utf16("mobs"))]);

    let comp_slot_props = properties(&[
        (PID_SLOT_ID, SF_DATA, u32_bytes(1)),
        (PID_SLOT_NAME, SF_DATA, utf16("Dialogue")),
        (PID_SLOT_PHYSICAL, SF_DATA, u32_bytes(1)),
        (PID_SLOT_EDIT_RATE, SF_DATA, rational(48_000, 1)),
        (PID_SLOT_ORIGIN, SF_DATA, i64_bytes(0)),
        (PID_SLOT_SEGMENT, SF_STRONG_REF, utf16("seg")),
    ]);
    let comp_seg_props = properties(&[
        (PID_COMPONENT_LENGTH, SF_DATA, i64_bytes(48_000)),
        (PID_SEQUENCE_COMPONENTS, SF_STRONG_VECTOR, utf16("comps")),
    ]);
    let comp_clip_props = properties(&[
        (PID_COMPONENT_LENGTH, SF_DATA, i64_bytes(48_000)),
        (PID_SOURCE_ID, SF_DATA, master_id.clone()),
        (PID_SOURCE_SLOT_ID, SF_DATA, u32_bytes(1)),
        (PID_START_TIME, SF_DATA, i64_bytes(0)),
    ]);
    let comp_props = properties(&[
        (PID_MOB_ID, SF_DATA, composition_id),
        (PID_MOB_NAME, SF_DATA, utf16("Song")),
        (PID_MOB_SLOTS, SF_STRONG_VECTOR, utf16("slots")),
    ]);
    let composition = storage(
        "mobs{0}",
        CLASS_COMPOSITION_MOB,
        vec![
            stream("properties", comp_props),
            stream("slots index", vector_index(&[1])),
            storage(
                "slots{1}",
                CLASS_TIMELINE_SLOT,
                vec![
                    stream("properties", comp_slot_props),
                    storage(
                        "seg",
                        CLASS_SEQUENCE,
                        vec![
                            stream("properties", comp_seg_props),
                            stream("comps index", vector_index(&[1])),
                            storage(
                                "comps{1}",
                                CLASS_SOURCE_CLIP,
                                vec![stream("properties", comp_clip_props)],
                            ),
                        ],
                    ),
                ],
            ),
        ],
    );

    let master_slot_props = properties(&[
        (PID_SLOT_ID, SF_DATA, u32_bytes(1)),
        (PID_SLOT_EDIT_RATE, SF_DATA, rational(48_000, 1)),
        (PID_SLOT_ORIGIN, SF_DATA, i64_bytes(0)),
        (PID_SLOT_SEGMENT, SF_STRONG_REF, utf16("seg")),
    ]);
    let master_clip_props = properties(&[
        (PID_COMPONENT_LENGTH, SF_DATA, i64_bytes(48_000)),
        (PID_SOURCE_ID, SF_DATA, source_id.clone()),
        (PID_SOURCE_SLOT_ID, SF_DATA, u32_bytes(1)),
        (PID_START_TIME, SF_DATA, i64_bytes(0)),
    ]);
    let master_props = properties(&[
        (PID_MOB_ID, SF_DATA, master_id),
        (PID_MOB_NAME, SF_DATA, utf16("Tone")),
        (PID_MOB_SLOTS, SF_STRONG_VECTOR, utf16("slots")),
    ]);
    let master = storage(
        "mobs{1}",
        CLASS_MASTER_MOB,
        vec![
            stream("properties", master_props),
            stream("slots index", vector_index(&[1])),
            storage(
                "slots{1}",
                CLASS_TIMELINE_SLOT,
                vec![
                    stream("properties", master_slot_props),
                    storage("seg", CLASS_SOURCE_CLIP, vec![stream("properties", master_clip_props)]),
                ],
            ),
        ],
    );

    let source_slot_props = properties(&[
        (PID_SLOT_ID, SF_DATA, u32_bytes(1)),
        (PID_SLOT_EDIT_RATE, SF_DATA, rational(48_000, 1)),
        (PID_SLOT_ORIGIN, SF_DATA, i64_bytes(0)),
        (PID_SLOT_SEGMENT, SF_STRONG_REF, utf16("seg")),
    ]);
    let filler_props = properties(&[(PID_COMPONENT_LENGTH, SF_DATA, i64_bytes(48_000))]);
    let descriptor_props = properties(&[
        (PID_SAMPLE_RATE, SF_DATA, rational(48_000, 1)),
        (PID_FILE_LENGTH, SF_DATA, i64_bytes(48_000)),
        (PID_DESCRIPTOR_LOCATORS, SF_STRONG_VECTOR, utf16("locs")),
    ]);
    let locator_props = properties(&[(PID_URL_STRING, SF_DATA, utf16("tone.wav"))]);
    let source_props = properties(&[
        (PID_MOB_ID, SF_DATA, source_id),
        (PID_MOB_NAME, SF_DATA, utf16("tone")),
        (PID_MOB_SLOTS, SF_STRONG_VECTOR, utf16("slots")),
        (PID_SOURCE_MOB_DESCRIPTOR, SF_STRONG_REF, utf16("desc")),
    ]);
    let source = storage(
        "mobs{2}",
        CLASS_SOURCE_MOB,
        vec![
            stream("properties", source_props),
            stream("slots index", vector_index(&[1])),
            storage(
                "slots{1}",
                CLASS_TIMELINE_SLOT,
                vec![
                    stream("properties", source_slot_props),
                    storage("seg", CLASS_FILLER, vec![stream("properties", filler_props)]),
                ],
            ),
            storage(
                "desc",
                CLASS_WAVE_DESCRIPTOR,
                vec![
                    stream("properties", descriptor_props),
                    stream("locs index", vector_index(&[1])),
                    storage("locs{1}", CLASS_NETWORK_LOCATOR, vec![stream("properties", locator_props)]),
                ],
            ),
        ],
    );

    let content = storage(
        "ContentStorage",
        CLASS_CONTENT_STORAGE,
        vec![
            stream("properties", content_props),
            stream("mobs index", set_index(&[0, 1, 2], 16)),
            composition,
            master,
            source,
        ],
    );
    let header = storage("Header", CLASS_HEADER, vec![stream("properties", header_props), content]);
    let mut root = storage("Root Entry", [0; 16], vec![stream("properties", root_props), header]);
    root.kind = 5;
    write_compound(root)
}

// ------------------------------------------------------------------- compound writer --

const CFB_END: u32 = 0xFFFF_FFFE;
const CFB_FREE: u32 = 0xFFFF_FFFF;
const CFB_FATSECT: u32 = 0xFFFF_FFFD;
const SECTOR: usize = 512;
const MINI: usize = 64;

/// Write a compound file of those nodes, with every stream in the mini
/// stream: the fixture's streams are all smaller than one sector.
fn write_compound(root: Node) -> Vec<u8> {
    type Entry = (String, u8, [u8; 16], Vec<u8>, Vec<usize>);
    let mut entries: Vec<Entry> = Vec::new();
    fn collect(node: &Node, entries: &mut Vec<Entry>) -> usize {
        let id = entries.len();
        entries.push((node.name.clone(), node.kind, node.clsid, node.data.clone(), Vec::new()));
        let mut child_ids = Vec::new();
        for child in &node.children {
            child_ids.push(collect(child, entries));
        }
        entries[id].4 = child_ids;
        id
    }
    collect(&root, &mut entries);
    // The mini stream, and the start of each stream in it.
    let mut mini_stream: Vec<u8> = Vec::new();
    let mut starts: HashMap<usize, u32> = HashMap::new();
    let mut sizes: HashMap<usize, u64> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if entry.1 != 2 {
            continue;
        }
        let start = (mini_stream.len() / MINI) as u32;
        starts.insert(index, start);
        sizes.insert(index, entry.3.len() as u64);
        mini_stream.extend_from_slice(&entry.3);
        while !mini_stream.len().is_multiple_of(MINI) {
            mini_stream.push(0);
        }
    }
    let mini_count = mini_stream.len() / MINI;
    let mini_size = mini_count * MINI;
    let mut mini_fat: Vec<u32> = (0..mini_count)
        .map(|index| if index + 1 == mini_count { CFB_END } else { index as u32 + 1 })
        .collect();
    while !mini_fat.len().is_multiple_of(SECTOR / 4) {
        mini_fat.push(CFB_FREE);
    }
    let mut mini_fat_bytes = Vec::new();
    for value in &mini_fat {
        mini_fat_bytes.extend_from_slice(&value.to_le_bytes());
    }
    // The directory.
    let mut directory = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let mut chunk = vec![0u8; 128];
        let mut units: Vec<u16> = entry.0.encode_utf16().take(31).collect();
        units.push(0);
        for (unit_index, unit) in units.iter().enumerate() {
            let at = unit_index * 2;
            if at + 2 <= 64 {
                chunk[at] = (unit & 0xFF) as u8;
                chunk[at + 1] = (unit >> 8) as u8;
            }
        }
        chunk[64..66].copy_from_slice(&((units.len() * 2) as u16).to_le_bytes());
        chunk[66] = entry.1;
        chunk[67] = 1;
        chunk[68..72].copy_from_slice(&CFB_FREE.to_le_bytes());
        let children = &entry.4;
        if let Some(first) = children.first() {
            chunk[76..80].copy_from_slice(&(*first as u32).to_le_bytes());
        } else {
            chunk[76..80].copy_from_slice(&CFB_FREE.to_le_bytes());
        }
        chunk[72..76].copy_from_slice(&CFB_FREE.to_le_bytes());
        chunk[80..96].copy_from_slice(&entry.2);
        if index == 0 {
            chunk[116..120].copy_from_slice(&0u32.to_le_bytes());
            chunk[120..128].copy_from_slice(&0u64.to_le_bytes());
        } else if entry.1 == 2 {
            chunk[116..120].copy_from_slice(&starts[&index].to_le_bytes());
            chunk[120..128].copy_from_slice(&sizes[&index].to_le_bytes());
        } else {
            chunk[116..120].copy_from_slice(&CFB_END.to_le_bytes());
            chunk[120..128].copy_from_slice(&0u64.to_le_bytes());
        }
        directory.extend_from_slice(&chunk);
    }
    // The sibling links of each storage: a right-leaning chain of children.
    for entry in &entries {
        if entry.4.is_empty() {
            continue;
        }
        // Find the entry id of this storage's first child (already known).
        let first = entry.4[0];
        // The first child is found by its position in the directory, which
        // is `first`; set its right to the second child and so on.
        for pair in entry.4.windows(2) {
            let at = pair[0] * 128 + 72;
            directory[at..at + 4].copy_from_slice(&(pair[1] as u32).to_le_bytes());
        }
        let _ = first;
    }
    while !directory.len().is_multiple_of(SECTOR) {
        directory.push(0);
    }
    // The root's mini stream is stored in the regular sectors.
    while mini_stream.is_empty() || !mini_stream.len().is_multiple_of(SECTOR) {
        mini_stream.push(0);
    }
    let dir_sectors = directory.len() / SECTOR;
    let minifat_sectors = mini_fat_bytes.len() / SECTOR;
    let mini_sectors = mini_stream.len() / SECTOR;
    // Sectors: the FAT, the directory, the mini FAT, the mini stream.
    let fat_sector = 0u32;
    let dir_first = 1u32;
    let minifat_first = dir_first + dir_sectors as u32;
    let mini_first = minifat_first + minifat_sectors as u32;
    let total = 1 + dir_sectors + minifat_sectors + mini_sectors;
    let mut fat: Vec<u32> = vec![CFB_FREE; 128];
    fat[fat_sector as usize] = CFB_FATSECT;
    for index in 0..dir_sectors {
        fat[dir_first as usize + index] =
            if index + 1 == dir_sectors { CFB_END } else { dir_first + index as u32 + 1 };
    }
    for index in 0..minifat_sectors {
        fat[minifat_first as usize + index] =
            if index + 1 == minifat_sectors { CFB_END } else { minifat_first + index as u32 + 1 };
    }
    for index in 0..mini_sectors {
        fat[mini_first as usize + index] =
            if index + 1 == mini_sectors { CFB_END } else { mini_first + index as u32 + 1 };
    }
    // The root entry points at the mini stream and says how long it is.
    directory[116..120].copy_from_slice(&mini_first.to_le_bytes());
    directory[120..128].copy_from_slice(&(mini_size as u64).to_le_bytes());
    let mut fat_bytes = Vec::new();
    for value in &fat {
        fat_bytes.extend_from_slice(&value.to_le_bytes());
    }
    fat_bytes.truncate(SECTOR);
    // The header.
    let mut header = vec![0u8; 512];
    header[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    header[24..26].copy_from_slice(&0x003eu16.to_le_bytes());
    header[26..28].copy_from_slice(&0x0003u16.to_le_bytes());
    header[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
    header[30..32].copy_from_slice(&9u16.to_le_bytes());
    header[32..34].copy_from_slice(&6u16.to_le_bytes());
    header[44..48].copy_from_slice(&1u32.to_le_bytes());
    header[48..52].copy_from_slice(&dir_first.to_le_bytes());
    header[56..60].copy_from_slice(&4096u32.to_le_bytes());
    header[60..64].copy_from_slice(&minifat_first.to_le_bytes());
    header[64..68].copy_from_slice(&(minifat_sectors as u32).to_le_bytes());
    header[68..72].copy_from_slice(&CFB_END.to_le_bytes());
    header[72..76].copy_from_slice(&0u32.to_le_bytes());
    header[76..80].copy_from_slice(&fat_sector.to_le_bytes());
    for index in 1..109 {
        header[76 + index * 4..80 + index * 4].copy_from_slice(&CFB_FREE.to_le_bytes());
    }
    let mut out = header;
    out.extend_from_slice(&fat_bytes);
    out.extend_from_slice(&directory);
    out.extend_from_slice(&mini_fat_bytes);
    out.extend_from_slice(&mini_stream);
    assert_eq!(out.len(), 512 + total * SECTOR);
    out
}

/// **The analysis says what the file holds**: the composition's name, its
/// track and its edit, and the source the edit plays, with the WAVE
/// header measured.
#[test]
fn the_analysis_says_what_the_file_holds() {
    let mut session = session();
    let directory = directory("holds");
    let aaf = format!("{directory}/song.aaf");
    let tone = format!("{directory}/tone.wav");
    let bytes = aaf_fixture(mob_id(1), mob_id(2), mob_id(3));
    std::fs::write(&aaf, bytes).expect("the AAF is written");
    let sound: Vec<f32> = vec![0.0; 48_000];
    std::fs::write(&tone, craftkit_wav::write(1, 48_000, &sound)).expect("the WAV is written");
    let outcome =
        session.execute("sound.interchange.analyze", &json!({ "path": aaf })).expect("the file is analyzed");
    let analysis = &outcome.data;
    assert_eq!(analysis["format"], json!("aaf"));
    assert_eq!(analysis["name"], json!("Song"));
    assert_eq!(analysis["sample_rate"], json!(48_000));
    let tracks = analysis["tracks"].as_array().expect("the tracks are there");
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0]["name"], json!("Dialogue"));
    let edits = tracks[0]["edits"].as_array().expect("the edits are there");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["name"], json!("Tone"));
    assert_eq!(edits[0]["start"], json!(0.0));
    assert_eq!(edits[0]["end"], json!(1.0));
    assert_eq!(edits[0]["offset"], json!(0.0));
    let sources = analysis["sources"].as_array().expect("the sources are there");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0]["name"], json!("tone"));
    assert_eq!(sources[0]["found"], json!(true));
    assert_eq!(sources[0]["channels"], json!(1));
    assert_eq!(sources[0]["frames"], json!(48_000));
    assert_eq!(sources[0]["sample_rate"], json!(48_000));
    assert_eq!(analysis["warnings"], json!([]));
    assert!(
        session.document().walk().all(|node| node.kind != "sound.clip"),
        "the analysis writes nothing to the document"
    );
}

/// **A file the battery cannot read is refused by name**: a file that is
/// not there, and a file that is not a compound file.
#[test]
fn a_file_that_cannot_be_read_is_refused() {
    let mut session = session();
    let directory = directory("refused");
    let missing = format!("{directory}/missing.aaf");
    let refused = session
        .execute("sound.interchange.analyze", &json!({ "path": missing }))
        .expect_err("a file that is not there is refused");
    assert!(refused.to_string().contains("cannot be read"), "the error says why: {refused}");
    let garbage = format!("{directory}/garbage.aaf");
    std::fs::write(&garbage, b"this is not an AAF file at all").expect("the file is written");
    let refused = session
        .execute("sound.interchange.analyze", &json!({ "path": garbage }))
        .expect_err("a file that is not a compound file is refused");
    assert!(refused.to_string().contains("not a compound file"), "the error says why: {refused}");
    let empty = format!("{directory}/empty.aaf");
    std::fs::write(&empty, b"a compound file that is not an AAF").expect("the file is written");
    let refused = session
        .execute("sound.interchange.analyze", &json!({ "path": empty }))
        .expect_err("a file that is not an AAF is refused");
    assert!(refused.to_string().contains("not a compound file"), "the error says why: {refused}");
}
