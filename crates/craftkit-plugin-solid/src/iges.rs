//! The **IGES 5.3** exchange of a body: a body is written as an IGES 5.3
//! fixed-format file and read back as the body it was.
//!
//! The file is an IGES 5.3 text file with its five sections — Start, Global,
//! Directory Entry, Parameter Data and Terminate — in eighty-column lines.
//! Each solid of the feature list is a **constructive solid geometry
//! primitive**: a Block (type 150) for a box and a Right Circular Cylinder
//! (type 154) for a cylinder, with the solid's name carried by a Name
//! property (type 406, form 15). The reader builds the same features back
//! from the same entities.
//!
//! # The rules
//!
//! - the file must be **IGES 5.3**: the Global section's version flag must
//!   be `11`, and the units millimetres at a model scale of one; any other
//!   version or unit is refused **by name**;
//! - the file must be the **fixed text format** in eighty-column lines; a
//!   binary or compressed file, a line shorter or longer than the format,
//!   an unknown section letter and a section out of order are refused;
//! - an **entity** the reader does not build — anything other than the
//!   Block, the Right Circular Cylinder and the Name property — is refused
//!   **by name**;
//! - a **block** or a **cylinder** whose axes are not the `x`, `y` and `z`
//!   axes is refused as rotated: a feature has a place and no rotation;
//! - a solid whose name is empty or repeated, whose lengths are not above
//!   zero, and a file with no solid are refused **by name**;
//! - a file of at most sixteen million bytes and twenty thousand entities
//!   is read; a longer one is refused by name;
//! - a **body** is written only when it can be represented: a document with
//!   no body or a feature list that cannot be built is refused and nothing
//!   is written to the file.

use std::collections::BTreeMap;

use craftkit_derive::commands;
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The most **bytes** of an IGES file one import reads.
///
/// The bound is this battery's: a caller that hands over an enormous file is
/// refused before it is read into memory.
const MAX_IGES_BYTES: u64 = 16 * 1024 * 1024;

/// The most **entities** one IGES file may hold.
const MAX_IGES_ENTITIES: usize = 20_000;

/// The version flag of IGES 5.3 in the Global section.
const VERSION_5_3: &str = "11";

/// A real in IGES free format, always with a decimal point.
fn real(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('.') { text } else { format!("{text}.") }
}

/// A **Hollerith string**: the count of its characters, `H`, and the
/// characters, with any non-ASCII or control character flattened to `_`.
fn holl(text: &str) -> String {
    let clean: String =
        text.chars().map(|ch| if ch.is_ascii() && !ch.is_ascii_control() { ch } else { '_' }).collect();
    let count = clean.chars().count();
    format!("{count}H{clean}")
}

/// One **entity** of an IGES file, as the writer sees it.
struct OutEntity {
    typ: u32,
    form: u32,
    params: Vec<String>,
    /// The status number: `00000000` independent, `00010000` subordinate.
    status: &'static str,
    label: String,
}

/// The **label** of a directory entry: the first eight letters and digits
/// of a name.
fn label_of(name: &str) -> String {
    name.chars().filter(|ch| ch.is_ascii_alphanumeric()).take(8).collect()
}

/// The **IGES 5.3 text** the features of a body are written as.
fn iges_text(document: &craftkit_sdk::Node) -> Result<String, String> {
    let mut entities: Vec<OutEntity> = Vec::new();
    let mut max_coord = 0.0f64;
    for feature in document.children.iter().filter(|child| child.kind == crate::body::FEATURE_KIND) {
        let Some(kind) = feature.data.get("kind").and_then(|kind| kind.as_str()) else {
            return Err(format!("the feature `{}` has no kind", feature.name));
        };
        let Some(values) = feature.data.get("values") else {
            return Err(format!("the feature `{}` has no values", feature.name));
        };
        let number = |key: &str| values.get(key).and_then(|value| value.as_f64());
        let place = [number("x").unwrap_or(0.0), number("y").unwrap_or(0.0), number("z").unwrap_or(0.0)];
        for value in place {
            max_coord = max_coord.max(value.abs());
        }
        let name = feature.name.trim().to_string();
        if name.is_empty() {
            return Err(format!("the feature `{}` has no name", feature.name));
        }
        // The Name property comes first; its directory entry number is what
        // the solid's parameter data points at.
        let property = 2 * entities.len() as u32 + 1;
        entities.push(OutEntity {
            typ: 406,
            form: 15,
            params: vec!["1".to_string(), holl(&name)],
            status: "00010000",
            label: String::new(),
        });
        let mut params: Vec<String> = Vec::new();
        let (typ, form) = match kind {
            "box" => {
                let (Some(length), Some(width), Some(height)) =
                    (number("length"), number("width"), number("height"))
                else {
                    return Err(format!("the box `{}` has no length, width and height", feature.name));
                };
                for value in [length, width, height] {
                    max_coord = max_coord.max(value.abs());
                }
                params.push(real(length));
                params.push(real(width));
                params.push(real(height));
                params.extend(place.iter().map(|value| real(*value)));
                // The local x axis and the local z axis.
                params.extend(["1.", "0.", "0.", "0.", "0.", "1."].map(str::to_string));
                (150u32, 0u32)
            }
            "cylinder" => {
                let (Some(radius), Some(height)) = (number("radius"), number("height")) else {
                    return Err(format!("the cylinder `{}` has no radius and height", feature.name));
                };
                for value in [radius, height] {
                    max_coord = max_coord.max(value.abs());
                }
                params.push(real(height));
                params.push(real(radius));
                params.extend(place.iter().map(|value| real(*value)));
                // The axis.
                params.extend(["0.", "0.", "1."].map(str::to_string));
                (154u32, 0u32)
            }
            other => {
                return Err(format!(
                    "`{other}` is not a kind of feature this writer can represent: it writes a block and a right circular cylinder"
                ));
            }
        };
        // The additional pointers: no associativity or text pointers, and one
        // property pointer — the Name property above.
        params.extend(["0".to_string(), "1".to_string(), property.to_string()]);
        entities.push(OutEntity { typ, form, params, status: "00000000", label: label_of(&name) });
    }
    if entities.is_empty() {
        return Err("a body needs at least one feature".to_string());
    }
    Ok(layout(&entities, max_coord))
}

/// The **file**: Start, Global, Directory Entry, Parameter Data and
/// Terminate sections in eighty-column lines.
fn layout(entities: &[OutEntity], max_coord: f64) -> String {
    let mut out = String::new();
    // The Start section.
    emit(&mut out, "craftkit solid IGES 5.3", 'S', 1);
    // The Global section.
    let stamp = "19700101.000000";
    let global: Vec<String> = vec![
        "1H,".to_string(),
        "1H;".to_string(),
        holl("craftkit"),
        holl("body.igs"),
        holl("craftkit"),
        holl("craftkit IGES 5.3"),
        "32".to_string(),
        "38".to_string(),
        "6".to_string(),
        "308".to_string(),
        "15".to_string(),
        holl("body.igs"),
        real(1.0),
        "2".to_string(),
        holl("MM"),
        "1".to_string(),
        real(1.0),
        holl(stamp),
        real(1e-6),
        real(max_coord),
        holl("craftkit"),
        holl("craftkit"),
        VERSION_5_3.to_string(),
        "0".to_string(),
        holl(stamp),
    ];
    let global_lines = wrap(&global, ',', ';', 72);
    let g_count = global_lines.len();
    for (index, line) in global_lines.iter().enumerate() {
        emit(&mut out, line, 'G', index + 1);
    }
    // The parameter data of every entity, wrapped at sixty-four columns.
    let mut pdata: Vec<Vec<String>> = Vec::with_capacity(entities.len());
    for entity in entities {
        let mut fields = vec![entity.typ.to_string()];
        fields.extend(entity.params.iter().cloned());
        pdata.push(wrap(&fields, ',', ';', 64));
    }
    let mut pstart: Vec<usize> = Vec::with_capacity(entities.len());
    let mut next = 1usize;
    for lines in &pdata {
        pstart.push(next);
        next += lines.len();
    }
    // The Directory Entry section: two lines per entity.
    let mut d_sequence = 0usize;
    for (index, entity) in entities.iter().enumerate() {
        let start = pstart.get(index).copied().unwrap_or(1);
        let count = pdata.get(index).map_or(0, |lines| lines.len());
        let first = format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{}",
            entity.typ, start, 0, 0, 0, 0, 0, 0, entity.status
        );
        let second = format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:<8}{:>8}",
            entity.typ, 0, 0, count, entity.form, 0, 0, entity.label, 0
        );
        d_sequence += 1;
        emit(&mut out, &first, 'D', d_sequence);
        d_sequence += 1;
        emit(&mut out, &second, 'D', d_sequence);
    }
    // The Parameter Data section: the first column pair is the entity's
    // directory entry number.
    let mut p_sequence = 0usize;
    for (index, lines) in pdata.iter().enumerate() {
        let owner = 2 * index + 1;
        for line in lines {
            p_sequence += 1;
            let mut padded = line.clone();
            while padded.chars().count() < 64 {
                padded.push(' ');
            }
            out.push_str(&padded);
            out.push_str(&format!("{owner:>8}P{p_sequence:>7}\n"));
        }
    }
    // The Terminate section.
    let terminate = format!("S{:>7}G{:>7}D{:>7}P{:>7}", 1, g_count, d_sequence, p_sequence);
    emit(&mut out, &terminate, 'T', 1);
    out
}

/// One **line** of the file: the data in columns one to seventy-two, the
/// section letter in column seventy-three and the sequence number after it.
fn emit(out: &mut String, data: &str, section: char, sequence: usize) {
    let mut padded = data.to_string();
    while padded.chars().count() < 72 {
        padded.push(' ');
    }
    out.push_str(&padded);
    out.push(section);
    out.push_str(&format!("{sequence:>7}\n"));
}

/// **Fields** joined by `delim`, ended by `end`, broken into lines of at
/// most `width` columns between fields; a longer field is split at `width`.
fn wrap(fields: &[String], delim: char, end: char, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for (index, field) in fields.iter().enumerate() {
        let sep = if index + 1 == fields.len() { end } else { delim };
        let item = format!("{field}{sep}");
        if current.chars().count() + item.chars().count() > width && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if item.chars().count() > width {
            let chars: Vec<char> = item.chars().collect();
            for chunk in chars.chunks(width) {
                let piece: String = chunk.iter().collect();
                if piece.chars().count() == width {
                    lines.push(piece);
                } else {
                    current = piece;
                }
            }
            continue;
        }
        current.push_str(&item);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// A **field** of an IGES parameter list: a number token or a decoded
/// Hollerith string.
fn fields_of(text: &str) -> Result<Vec<String>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0usize;
    loop {
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        if at >= chars.len() {
            return Err("the parameter data ends before its record delimiter".to_string());
        }
        if chars[at].is_ascii_digit() {
            let mut probe = at;
            while probe < chars.len() && chars[probe].is_ascii_digit() {
                probe += 1;
            }
            if probe < chars.len() && chars[probe] == 'H' {
                let count_text: String = chars[at..probe].iter().collect();
                let count: usize =
                    count_text.parse().map_err(|_| format!("`{count_text}H` is not a Hollerith string"))?;
                at = probe + 1;
                if at + count > chars.len() {
                    return Err(format!("the Hollerith string `{count_text}H` is longer than the file"));
                }
                let value: String = chars[at..at + count].iter().collect();
                at += count;
                out.push(value);
                if at < chars.len() && chars[at] == ',' {
                    at += 1;
                    continue;
                }
                if at < chars.len() && chars[at] == ';' {
                    break;
                }
                return Err(format!(
                    "a Hollerith string is followed by `{}` and not a delimiter",
                    chars.get(at).copied().unwrap_or(' ')
                ));
            }
        }
        let mut field = String::new();
        while at < chars.len() && chars[at] != ',' && chars[at] != ';' {
            field.push(chars[at]);
            at += 1;
        }
        out.push(field.trim().to_string());
        if at >= chars.len() {
            return Err("the parameter data ends before its record delimiter".to_string());
        }
        let end = chars[at];
        at += 1;
        if end == ';' {
            break;
        }
    }
    Ok(out)
}

/// A **number** field.
fn number_field(text: &str, what: &str) -> Result<f64, String> {
    let value = text.trim().parse::<f64>().map_err(|_| format!("{what} is `{text}` and not a number"))?;
    if !value.is_finite() {
        return Err(format!("{what} is `{text}` and not a finite number"));
    }
    Ok(value)
}

/// A **whole number** field.
fn integer_field(text: &str, what: &str) -> Result<usize, String> {
    text.trim().parse::<usize>().map_err(|_| format!("{what} is `{text}` and not a whole number"))
}

/// A **directory entry**: the pair of lines that describes one entity.
struct DirEntry {
    typ: u32,
    form: u32,
    pd_start: usize,
    pd_count: usize,
    label: String,
    /// Its directory entry number: the odd sequence number.
    de: u32,
}

/// One **solid** of an IGES file, as a feature of a solid document.
struct IgesFeature {
    name: String,
    kind: &'static str,
    values: Json,
}

/// The **field** of a directory entry line: eight columns of each of the
/// nine fields.
fn dir_field(line: &str, index: usize) -> String {
    line.chars().skip(index * 8).take(8).collect::<String>().trim().to_string()
}

/// The **IGES 5.3 file** read as the solids it holds, in the file's order.
fn parse_iges(text: &str) -> Result<Vec<IgesFeature>, String> {
    let mut start_seen = false;
    let mut g_lines: Vec<String> = Vec::new();
    let mut d_lines: Vec<String> = Vec::new();
    let mut p_lines: Vec<(String, usize)> = Vec::new();
    let mut terminate_seen = false;
    let mut phase = 0u8;
    let mut number = 0usize;
    for raw in text.split('\n') {
        number += 1;
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if raw.trim().is_empty() {
            continue;
        }
        let chars: Vec<char> = raw.chars().collect();
        if chars.len() < 73 {
            return Err(format!(
                "the file is not an IGES 5.3 file: the line {number} is shorter than an IGES line"
            ));
        }
        if chars.len() > 80 {
            return Err(format!(
                "the file is not an IGES 5.3 file: the line {number} is longer than 80 columns"
            ));
        }
        let code = chars[72];
        let section = match code {
            'S' | 'G' | 'D' | 'P' | 'T' => code,
            'B' | 'C' => {
                return Err(format!(
                    "the file is not an IGES 5.3 file: the line {number} is in the {code} format, and only the fixed text format is read"
                ));
            }
            other => {
                return Err(format!(
                    "the file is not an IGES 5.3 file: the line {number} has `{other}` in its section column"
                ));
            }
        };
        let sequence: String = chars[73..].iter().collect();
        let sequence = sequence.trim();
        if sequence.is_empty() || !sequence.chars().all(|ch| ch.is_ascii_digit()) {
            return Err(format!(
                "the file is not an IGES 5.3 file: the line {number} has no sequence number"
            ));
        }
        let data: String = chars[..72].iter().collect();
        match section {
            'S' if phase == 0 => start_seen = true,
            'G' if phase <= 1 => {
                phase = 1;
                g_lines.push(data);
            }
            'D' if phase <= 2 => {
                phase = 2;
                d_lines.push(data);
            }
            'P' if phase <= 3 => {
                phase = 3;
                let body: String = chars[..64].iter().collect();
                let pointer: String = chars[64..72].iter().collect();
                let owner = integer_field(pointer.trim(), "the entity pointer of a parameter line").map_err(
                    |message| format!("the file is not an IGES 5.3 file: line {number}: {message}"),
                )?;
                p_lines.push((body, owner));
            }
            'T' if phase <= 4 => {
                phase = 4;
                terminate_seen = true;
            }
            _ => {
                return Err(format!(
                    "the file is not an IGES 5.3 file: the line {number} is in the {section} section out of order"
                ));
            }
        }
    }
    if !start_seen {
        return Err("the file is not an IGES 5.3 file: it holds no Start section".to_string());
    }
    if g_lines.is_empty() {
        return Err("the file is not an IGES 5.3 file: it holds no Global section".to_string());
    }
    if d_lines.is_empty() {
        return Err("the file is not an IGES 5.3 file: it holds no Directory Entry section".to_string());
    }
    if p_lines.is_empty() {
        return Err("the file is not an IGES 5.3 file: it holds no Parameter Data section".to_string());
    }
    if !terminate_seen {
        return Err("the file is not an IGES 5.3 file: it holds no Terminate section".to_string());
    }

    // The Global section: version and units.
    let global: String = g_lines.concat();
    let trimmed = global.trim_end().to_string();
    if !trimmed.starts_with("1H,,1H;") {
        return Err(
            "the file is not an IGES 5.3 file: its Global section does not begin with the default delimiters `1H,,1H;`"
                .to_string(),
        );
    }
    let fields = fields_of(&trimmed)
        .map_err(|message| format!("the file is not an IGES 5.3 file: Global section: {message}"))?;
    // Fields 1 and 2 are the delimiters; field 23 is the version flag, field
    // 14 the units flag, field 15 the units name and field 13 the scale.
    let field = |number: usize| -> Result<&str, String> {
        fields.get(number - 1).map(String::as_str).ok_or_else(|| {
            format!("the file is not an IGES 5.3 file: the Global section has no field {number}")
        })
    };
    let version = field(23)?;
    if version != VERSION_5_3 {
        return Err(format!(
            "the file is not IGES 5.3: its version flag is `{version}` and it should be `{VERSION_5_3}`"
        ));
    }
    let units_flag = field(14)?;
    let units_name = field(15)?;
    if units_flag != "2" || !units_name.eq_ignore_ascii_case("mm") {
        return Err(format!(
            "the file is not an IGES 5.3 body in millimetres: its units flag is `{units_flag}` and its units name is `{units_name}`"
        ));
    }
    let scale = number_field(field(13)?, "the model space scale")?;
    if (scale - 1.0).abs() > 1e-12 {
        return Err(format!(
            "the file is not an IGES 5.3 body at a scale of one: its model space scale is {scale}"
        ));
    }

    // The directory entries.
    if !d_lines.len().is_multiple_of(2) {
        return Err("the file is not an IGES 5.3 file: a directory entry is half a pair of lines".to_string());
    }
    if d_lines.len() / 2 > MAX_IGES_ENTITIES {
        return Err(format!(
            "the file is not an IGES 5.3 body: it holds more than {MAX_IGES_ENTITIES} entities"
        ));
    }
    let mut entries: Vec<DirEntry> = Vec::with_capacity(d_lines.len() / 2);
    for (pair, lines) in d_lines.chunks(2).enumerate() {
        let Some(first) = lines.first() else { continue };
        let Some(second) = lines.get(1) else { continue };
        let typ_one = integer_field(&dir_field(first, 0), "the entity type")? as u32;
        let typ_two = integer_field(&dir_field(second, 0), "the entity type")? as u32;
        if typ_one != typ_two {
            return Err(format!(
                "the file is not an IGES 5.3 file: the two lines of the directory entry `#{}` state different entity types ({typ_one} and {typ_two})",
                2 * pair + 1
            ));
        }
        let pd_start = integer_field(&dir_field(first, 1), "a directory entry's parameter pointer")?;
        let pd_count = integer_field(&dir_field(second, 3), "a directory entry's parameter line count")?;
        let form = integer_field(&dir_field(second, 4), "a directory entry's form number")? as u32;
        let label = dir_field(second, 7);
        entries.push(DirEntry { typ: typ_one, form, pd_start, pd_count, label, de: 2 * pair as u32 + 1 });
    }

    // Each entity's parameter data, checked against the directory entry that
    // points at it.
    let mut used = vec![false; p_lines.len()];
    let mut properties: BTreeMap<u32, String> = BTreeMap::new();
    let mut solids_pending: Vec<(usize, Vec<String>)> = Vec::new();
    for (position, entry) in entries.iter().enumerate() {
        if entry.pd_start == 0 || entry.pd_start - 1 + entry.pd_count > p_lines.len() {
            return Err(format!(
                "the file is not an IGES 5.3 file: the directory entry `#{}` points at parameter lines that are not in the file",
                entry.de
            ));
        }
        let mut text = String::new();
        for offset in 0..entry.pd_count {
            let index = entry.pd_start - 1 + offset;
            let Some((data, owner)) = p_lines.get(index) else {
                continue;
            };
            if *owner != entry.de as usize {
                return Err(format!(
                    "the file is not an IGES 5.3 file: the parameter line {} belongs to `#{}` and not to `#{}`",
                    index + 1,
                    owner,
                    entry.de
                ));
            }
            if let Some(used_line) = used.get_mut(index) {
                if *used_line {
                    return Err(format!(
                        "the file is not an IGES 5.3 file: the parameter line {} is used twice",
                        index + 1
                    ));
                }
                *used_line = true;
            }
            text.push_str(data);
        }
        let fields = fields_of(&text).map_err(|message| {
            format!("the file is not an IGES 5.3 file: the entity `#{}`: {message}", entry.de)
        })?;
        let stated = fields.first().and_then(|first| first.parse::<u32>().ok());
        if stated != Some(entry.typ) {
            return Err(format!(
                "the file is not an IGES 5.3 file: the directory entry `#{}` is `{}` and its parameter data is `{}`",
                entry.de,
                entry.typ,
                fields.first().cloned().unwrap_or_default()
            ));
        }
        match entry.typ {
            406 => {
                if entry.form != 15 {
                    return Err(format!(
                        "the file is not an IGES 5.3 body: the property `406` form `{}` is not a Name property this reader builds",
                        entry.form
                    ));
                }
                if fields.len() < 3 {
                    return Err(format!(
                        "the file is not an IGES 5.3 body: the Name property `#{}` holds no name",
                        entry.de
                    ));
                }
                let count = integer_field(&fields[1], "a property's value count")?;
                if count < 1 {
                    return Err(format!(
                        "the file is not an IGES 5.3 body: the Name property `#{}` holds no name",
                        entry.de
                    ));
                }
                properties.insert(entry.de, fields.get(2).cloned().unwrap_or_default());
            }
            150 | 154 => solids_pending.push((position, fields)),
            other => {
                return Err(format!(
                    "the file is not an IGES 5.3 body: `{other}` is not an entity this reader builds: a body is a Block (150) and a Right Circular Cylinder (154) with Name (406 form 15) properties"
                ));
            }
        }
    }
    if used.iter().any(|used_line| !used_line) {
        return Err(
            "the file is not an IGES 5.3 file: it holds a parameter line that belongs to no directory entry"
                .to_string(),
        );
    }

    // The solids, in the file's order.
    let mut solids: Vec<IgesFeature> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (position, fields) in solids_pending {
        let Some(entry) = entries.get(position) else { continue };
        let is_block = entry.typ == 150;
        let (own, trailing_at) = if is_block {
            if fields.len() < 13 {
                return Err(format!(
                    "the file is not an IGES 5.3 body: the Block `#{}` holds {} parameters and expects twelve",
                    entry.de,
                    fields.len().saturating_sub(1)
                ));
            }
            (1usize, 13usize)
        } else {
            if fields.len() < 9 {
                return Err(format!(
                    "the file is not an IGES 5.3 body: the Right Circular Cylinder `#{}` holds {} parameters and expects eight",
                    entry.de,
                    fields.len().saturating_sub(1)
                ));
            }
            (1usize, 9usize)
        };
        // The additional pointers: the associativity group, then the property
        // group that names the solid.
        let mut at = trailing_at;
        let na = integer_field(
            fields.get(at).map(String::as_str).unwrap_or(""),
            "the associativity pointer count",
        )
        .map_err(|message| format!("the file is not an IGES 5.3 body: `#{}`: {message}", entry.de))?;
        at += 1;
        if fields.len() < at + na + 1 {
            return Err(format!(
                "the file is not an IGES 5.3 body: the solid `#{}` is cut short after its associativity pointers",
                entry.de
            ));
        }
        at += na;
        let np =
            integer_field(fields.get(at).map(String::as_str).unwrap_or(""), "the property pointer count")
                .map_err(|message| format!("the file is not an IGES 5.3 body: `#{}`: {message}", entry.de))?;
        at += 1;
        if fields.len() < at + np {
            return Err(format!(
                "the file is not an IGES 5.3 body: the solid `#{}` is cut short in its property pointers",
                entry.de
            ));
        }
        let mut name: Option<String> = None;
        for pointer in fields.iter().skip(at).take(np) {
            let property = integer_field(pointer, "a property pointer")? as u32;
            if let Some(property_name) = properties.get(&property)
                && name.is_none()
            {
                name = Some(property_name.clone());
            }
        }
        let raw_name = match name {
            Some(name) => name,
            None => entry.label.clone(),
        };
        let name = raw_name.trim().to_string();
        if name.is_empty() {
            return Err(format!(
                "the file is not an IGES 5.3 body: the {} `#{}` has no name",
                if is_block { "Block" } else { "Right Circular Cylinder" },
                entry.de
            ));
        }
        if names.iter().any(|held| held == &name) {
            return Err(format!("the file is not an IGES 5.3 body: it has two solids named `{name}`"));
        }
        let number = |index: usize| -> Result<f64, String> {
            number_field(
                fields.get(index).map(String::as_str).unwrap_or(""),
                &format!("the parameter {index} of `{name}`"),
            )
        };
        let mut values: Json;
        let kind: &'static str;
        if is_block {
            let length = number(own)?;
            let width = number(own + 1)?;
            let height = number(own + 2)?;
            let place = [number(own + 3)?, number(own + 4)?, number(own + 5)?];
            let local_x = [number(own + 6)?, number(own + 7)?, number(own + 8)?];
            let local_z = [number(own + 9)?, number(own + 10)?, number(own + 11)?];
            let along_x =
                (local_x[0] - 1.0).abs() <= 1e-12 && local_x[1].abs() <= 1e-12 && local_x[2].abs() <= 1e-12;
            let along_z =
                local_z[0].abs() <= 1e-12 && local_z[1].abs() <= 1e-12 && (local_z[2] - 1.0).abs() <= 1e-12;
            if !along_x || !along_z {
                return Err(format!(
                    "the file is not an IGES 5.3 body: the Block `{name}` is rotated: a feature has a place and no rotation"
                ));
            }
            values = json!({ "length": length, "width": width, "height": height });
            kind = "box";
            add_place(&mut values, &place);
        } else {
            let height = number(own)?;
            let radius = number(own + 1)?;
            let place = [number(own + 2)?, number(own + 3)?, number(own + 4)?];
            let axis = [number(own + 5)?, number(own + 6)?, number(own + 7)?];
            let along_z = axis[0].abs() <= 1e-12 && axis[1].abs() <= 1e-12 && (axis[2] - 1.0).abs() <= 1e-12;
            if !along_z {
                return Err(format!(
                    "the file is not an IGES 5.3 body: the Right Circular Cylinder `{name}` is rotated: a feature has a place and no rotation"
                ));
            }
            values = json!({ "radius": radius, "height": height });
            kind = "cylinder";
            add_place(&mut values, &place);
        }
        let checked = crate::body::checked_values(kind, &values, "solid.iges.import").map_err(|error| {
            let reason = match error {
                EngineError::Failed { message, .. } => message,
                other => other.to_string(),
            };
            format!("the file is not an IGES 5.3 body: the solid `{name}` is not a {kind}: {reason}")
        })?;
        names.push(name.clone());
        solids.push(IgesFeature { name, kind, values: checked });
        if solids.len() > crate::body::MAX_FEATURES {
            return Err(format!(
                "the file is not an IGES 5.3 body: it holds more than {} solids",
                crate::body::MAX_FEATURES
            ));
        }
    }
    if solids.is_empty() {
        return Err(
            "the file is not an IGES 5.3 body: it holds no solid: a body is at least one Block (150) or Right Circular Cylinder (154)".to_string(),
        );
    }
    Ok(solids)
}

/// A **place** on a feature's values, left out at the origin.
fn add_place(values: &mut Json, place: &[f64; 3]) {
    if let Some(object) = values.as_object_mut() {
        for (axis, key) in place.iter().zip(["x", "y", "z"]) {
            if *axis != 0.0 {
                object.insert(key.to_string(), json!(axis));
            }
        }
    }
}

commands! {
    /// **Write** the body of a solid document as an **IGES 5.3** file.
    ///
    /// The body is written only when it can be represented: a document with
    /// no body, or a feature list that cannot be built, is refused and
    /// nothing is written.
    solid.iges.export {
        area: "solid",
        layer: "solid",
        icon: "file",
        params: {
            /// The document whose body is written.
            document: NodeRef,
            /// Where to write the file.
            path: Text,
        },
        run: {
            let id = "solid.iges.export".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed { id, message: "a file has a path".to_string() });
            }
            let document = self.document.0;
            let node = crate::body::document_of(session, &id, document)?;
            crate::body::body_of(&node).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the body cannot be exported: {message}"),
            })?;
            let text = iges_text(&node).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the body cannot be exported: {message}"),
            })?;
            std::fs::write(&path, text.as_bytes()).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("the file cannot be written to `{path}`: {error}"),
            })?;
            let features = node.children.iter().filter(|child| child.kind == crate::body::FEATURE_KIND).count();
            Ok(Outcome::new(format!("wrote {path}")).with_data(json!({
                "path": path,
                "document": document,
                "features": features,
                "entities": features * 2,
                "bytes": text.len(),
            })))
        }
    }

    /// **Read** an **IGES 5.3** file and make the solid document its body
    /// names.
    ///
    /// Every entity of the file is one this reader builds, and the solids
    /// become the features of a new solid document; an IGES file of another
    /// version, of another unit, or of no body is refused by name.
    solid.iges.import {
        area: "solid",
        layer: "solid",
        icon: "file",
        mutates,
        undoable,
        params: {
            /// The file to read.
            path: Text,
            /// What to call the document.
            ///
            /// Without it, the name of the file.
            name: Option<Text>,
        },
        run: {
            let id = "solid.iges.import".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed { id, message: "a file has a path".to_string() });
            }
            let text = craftkit_sdk::files::read_text_bounded(std::path::Path::new(&path), MAX_IGES_BYTES)
                .map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file cannot be read: {message}"),
                })?;
            let solids = parse_iges(&text).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => std::path::Path::new(&path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "the part".to_string()),
            };
            let document = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                crate::body::DOCUMENT_KIND,
                None,
                json!({}),
            );
            for solid in &solids {
                session.document_mut()?.add_node_with_under(
                    Some(document),
                    solid.name.clone(),
                    crate::body::FEATURE_KIND,
                    None,
                    json!({ "kind": solid.kind, "values": solid.values }),
                );
            }
            Ok(Outcome::changed(format!("read {path}")).with_data(json!({
                "document": document,
                "name": name,
                "features": solids.len(),
            })))
        }
    }
}
