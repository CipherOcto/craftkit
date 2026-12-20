//! The **STEP** exchange of a body: a body is written as a Part 21 file and
//! read back as the body it was.
//!
//! A body is written as ISO 10303-21 — a `HEADER` section and a `DATA`
//! section — holding each solid of the feature list as a CSG primitive: a
//! `BLOCK` for a box and a `RIGHT_CIRCULAR_CYLINDER` for a cylinder, each
//! placed by an `AXIS2_PLACEMENT_3D` at a `CARTESIAN_POINT` with its axes
//! along `x`, `y` and `z`. The reader builds the same features back from the
//! same entities.
//!
//! # The rules
//!
//! - a **body** is written only when it can be represented: a document with
//!   no body, or a feature list that cannot be built, is refused and nothing
//!   is written to the file;
//! - an **entity** the reader does not build — anything other than
//!   `CARTESIAN_POINT`, `DIRECTION`, `AXIS2_PLACEMENT_3D`, `BLOCK` and
//!   `RIGHT_CIRCULAR_CYLINDER` — is refused **by name**, so a STEP file that
//!   is not a body is refused rather than half-read;
//! - a **placement** that is rotated is refused: a feature of this battery
//!   has a place and no rotation;
//! - a file that does not begin with `ISO-10303-21;`, does not end with
//!   `END-ISO-10303-21;`, or holds no `DATA` section is refused by name;
//! - a **solid** whose lengths are not above zero, whose name is empty or
//!   repeated, or whose placement is not in the file is refused **by name**;
//! - a file of at most sixteen million bytes and a hundred thousand entities
//!   and ten thousand solids is read; a longer one is refused by name.

use std::collections::BTreeMap;

use craftkit_derive::commands;
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The most **bytes** of a STEP file one import reads.
///
/// The bound is this battery's: a caller that hands over an enormous file is
/// refused before it is read into memory.
const MAX_STEP_BYTES: u64 = 16 * 1024 * 1024;

/// The most **entities** one STEP file may hold.
const MAX_STEP_ENTITIES: usize = 100_000;

/// One **entity** of a Part 21 `DATA` section: its number, its name and its
/// arguments.
struct Statement {
    id: u64,
    name: String,
    args: Vec<String>,
}

/// One **solid** of a STEP file, as a feature of a solid document.
struct StepFeature {
    name: String,
    kind: &'static str,
    values: Json,
}

/// A STEP **string** argument: single-quoted, with a quote doubled inside.
fn arg_string(text: &str) -> Result<String, String> {
    let trimmed = text.trim();
    let Some(inner) = trimmed.strip_prefix('\'').and_then(|inner| inner.strip_suffix('\'')) else {
        return Err(format!("`{trimmed}` is not a string of the file"));
    };
    let chars: Vec<char> = inner.chars().collect();
    let mut out = String::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch == '\'' {
            if chars.get(at + 1) == Some(&'\'') {
                out.push('\'');
                at += 2;
                continue;
            }
            return Err(format!("`{trimmed}` has a lone quote"));
        }
        out.push(ch);
        at += 1;
    }
    Ok(out)
}

/// A **list of three numbers**, as a STEP list argument `(x,y,z)`.
fn arg_list3(text: &str) -> Result<[f64; 3], String> {
    let trimmed = text.trim();
    let Some(inner) = trimmed.strip_prefix('(').and_then(|inner| inner.strip_suffix(')')) else {
        return Err(format!("`{trimmed}` is not a list of three numbers"));
    };
    let items = split_args(inner);
    if items.len() != 3 {
        return Err(format!("`{trimmed}` holds {} numbers and expects three", items.len()));
    }
    let mut out = [0.0; 3];
    for (at, item) in items.iter().enumerate() {
        out[at] = arg_number(item)?;
    }
    Ok(out)
}

/// A STEP **number** argument: a finite decimal.
fn arg_number(text: &str) -> Result<f64, String> {
    let trimmed = text.trim();
    let value = trimmed.parse::<f64>().map_err(|_| format!("`{trimmed}` is not a number"))?;
    if !value.is_finite() {
        return Err(format!("`{trimmed}` is not a finite number"));
    }
    Ok(value)
}

/// A STEP **entity reference** `#12`.
fn arg_ref(text: &str) -> Result<u64, String> {
    let trimmed = text.trim();
    let Some(rest) = trimmed.strip_prefix('#') else {
        return Err(format!("`{trimmed}` is not an entity reference"));
    };
    rest.parse::<u64>().map_err(|_| format!("`{trimmed}` is not an entity reference"))
}

/// The **arguments** of an entity, split at the commas that are not inside a
/// list or a string.
fn split_args(inner: &str) -> Vec<String> {
    let chars: Vec<char> = inner.chars().collect();
    let mut args: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut current = String::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if in_string {
            current.push(ch);
            if ch == '\'' {
                if chars.get(at + 1) == Some(&'\'') {
                    current.push('\'');
                    at += 2;
                    continue;
                }
                in_string = false;
            }
        } else {
            match ch {
                '\'' => {
                    in_string = true;
                    current.push(ch);
                }
                '(' => {
                    depth += 1;
                    current.push(ch);
                }
                ')' => {
                    depth -= 1;
                    current.push(ch);
                }
                ',' if depth == 0 => {
                    args.push(current.trim().to_string());
                    current.clear();
                }
                _ => current.push(ch),
            }
        }
        at += 1;
    }
    if !current.trim().is_empty() || !args.is_empty() {
        args.push(current.trim().to_string());
    }
    args
}

/// The **statements** of a `DATA` section, in their file order.
fn statements_of(data: &str) -> Result<Vec<Statement>, String> {
    let chars: Vec<char> = data.chars().collect();
    let mut at = 0usize;
    let mut out: Vec<Statement> = Vec::new();
    while at < chars.len() {
        loop {
            while at < chars.len() && chars[at].is_whitespace() {
                at += 1;
            }
            if at + 1 < chars.len() && chars[at] == '/' && chars[at + 1] == '*' {
                at += 2;
                let mut closed = false;
                while at + 1 < chars.len() {
                    if chars[at] == '*' && chars[at + 1] == '/' {
                        at += 2;
                        closed = true;
                        break;
                    }
                    at += 1;
                }
                if !closed {
                    return Err("the file is not a STEP file: a comment in the DATA section is not closed"
                        .to_string());
                }
                continue;
            }
            break;
        }
        if at >= chars.len() {
            break;
        }
        if chars[at] != '#' {
            return Err(format!(
                "the file is not a STEP file: the DATA section holds `{}`, which is not an entity",
                chars[at]
            ));
        }
        at += 1;
        let id_start = at;
        while at < chars.len() && chars[at].is_ascii_digit() {
            at += 1;
        }
        if at == id_start {
            return Err("the file is not a STEP file: `#` has no number after it".to_string());
        }
        let id_text: String = chars[id_start..at].iter().collect();
        let id = id_text
            .parse::<u64>()
            .map_err(|_| format!("the file is not a STEP file: `#{id_text}` is not an entity number"))?;
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        if at >= chars.len() || chars[at] != '=' {
            return Err(format!("the file is not a STEP file: the entity `#{id}` has no `=`"));
        }
        at += 1;
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        let name_start = at;
        while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
            at += 1;
        }
        if at == name_start {
            return Err(format!("the file is not a STEP file: the entity `#{id}` has no name"));
        }
        let name: String = chars[name_start..at].iter().collect();
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        if at >= chars.len() || chars[at] != '(' {
            return Err(format!("the file is not a STEP file: the entity `#{id}` has no arguments"));
        }
        at += 1;
        let arg_start = at;
        let mut depth = 1usize;
        let mut in_string = false;
        while at < chars.len() && depth > 0 {
            let ch = chars[at];
            if in_string {
                if ch == '\'' {
                    if chars.get(at + 1) == Some(&'\'') {
                        at += 2;
                        continue;
                    }
                    in_string = false;
                }
            } else {
                match ch {
                    '\'' => in_string = true,
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            if depth > 0 {
                at += 1;
            }
        }
        if depth != 0 {
            return Err(format!("the file is not a STEP file: the arguments of `#{id}` are not closed"));
        }
        let inner: String = chars[arg_start..at].iter().collect();
        at += 1;
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        if at >= chars.len() || chars[at] != ';' {
            return Err(format!("the file is not a STEP file: the entity `#{id}` has no `;`"));
        }
        at += 1;
        out.push(Statement { id, name, args: split_args(&inner) });
        if out.len() > MAX_STEP_ENTITIES {
            return Err(format!(
                "the file is not a STEP body: it holds more than {MAX_STEP_ENTITIES} entities"
            ));
        }
    }
    Ok(out)
}

/// A **STEP file** read as the solids it holds, in the file's order.
fn parse_step(text: &str) -> Result<Vec<StepFeature>, String> {
    let trimmed = text.trim();
    if !trimmed.starts_with("ISO-10303-21;") {
        return Err("the file is not a STEP file: it does not begin with `ISO-10303-21;`".to_string());
    }
    if !trimmed.ends_with("END-ISO-10303-21;") {
        return Err("the file is not a STEP file: it does not end with `END-ISO-10303-21;`".to_string());
    }
    let body = &trimmed["ISO-10303-21;".len()..trimmed.len() - "END-ISO-10303-21;".len()];
    let header_at = body
        .find("HEADER;")
        .ok_or_else(|| "the file is not a STEP file: it holds no HEADER section".to_string())?;
    let after_header = header_at + "HEADER;".len();
    let header_end = body[after_header..]
        .find("ENDSEC;")
        .ok_or_else(|| "the file is not a STEP file: the HEADER section is not closed".to_string())?;
    let after_header_end = after_header + header_end + "ENDSEC;".len();
    let data_at = body[after_header_end..]
        .find("DATA;")
        .ok_or_else(|| "the file is not a STEP file: it holds no DATA section".to_string())?;
    let after_data = after_header_end + data_at + "DATA;".len();
    let data_end = body[after_data..]
        .find("ENDSEC;")
        .ok_or_else(|| "the file is not a STEP file: the DATA section is not closed".to_string())?;
    let data_text = &body[after_data..after_data + data_end];
    if !body[after_data + data_end + "ENDSEC;".len()..].trim().is_empty() {
        return Err("the file is not a STEP file: the file holds text after the DATA section".to_string());
    }
    let statements = statements_of(data_text)?;

    // One entity has one number.
    let mut index: BTreeMap<u64, usize> = BTreeMap::new();
    for (position, statement) in statements.iter().enumerate() {
        if index.insert(statement.id, position).is_some() {
            return Err(format!("the file is not a STEP body: it defines `#{}` twice", statement.id));
        }
    }

    // The points and directions, and the refusal of every entity this reader
    // does not build.
    let mut points: BTreeMap<u64, [f64; 3]> = BTreeMap::new();
    let mut directions: BTreeMap<u64, [f64; 3]> = BTreeMap::new();
    for statement in &statements {
        match statement.name.as_str() {
            "CARTESIAN_POINT" => {
                if statement.args.len() != 2 {
                    return Err(format!(
                        "the file is not a STEP body: the `CARTESIAN_POINT` `#{}` holds {} arguments and expects two",
                        statement.id,
                        statement.args.len()
                    ));
                }
                arg_string(&statement.args[0]).map_err(|message| {
                    format!("the file is not a STEP body: `#{}`: {message}", statement.id)
                })?;
                let coordinates = arg_list3(&statement.args[1]).map_err(|message| {
                    format!("the file is not a STEP body: `#{}`: {message}", statement.id)
                })?;
                points.insert(statement.id, coordinates);
            }
            "DIRECTION" => {
                if statement.args.len() != 2 {
                    return Err(format!(
                        "the file is not a STEP body: the `DIRECTION` `#{}` holds {} arguments and expects two",
                        statement.id,
                        statement.args.len()
                    ));
                }
                arg_string(&statement.args[0]).map_err(|message| {
                    format!("the file is not a STEP body: `#{}`: {message}", statement.id)
                })?;
                let ratios = arg_list3(&statement.args[1]).map_err(|message| {
                    format!("the file is not a STEP body: `#{}`: {message}", statement.id)
                })?;
                directions.insert(statement.id, ratios);
            }
            "AXIS2_PLACEMENT_3D" | "BLOCK" | "RIGHT_CIRCULAR_CYLINDER" => {}
            other => {
                return Err(format!(
                    "the file is not a STEP body: `{other}` is not an entity this reader builds: a body is BLOCK and RIGHT_CIRCULAR_CYLINDER primitives placed by AXIS2_PLACEMENT_3D"
                ));
            }
        }
    }

    // The placements: a point and two directions, with no rotation.
    let mut placements: BTreeMap<u64, [f64; 3]> = BTreeMap::new();
    for statement in &statements {
        if statement.name != "AXIS2_PLACEMENT_3D" {
            continue;
        }
        if statement.args.len() != 4 {
            return Err(format!(
                "the file is not a STEP body: the `AXIS2_PLACEMENT_3D` `#{}` holds {} arguments and expects four",
                statement.id,
                statement.args.len()
            ));
        }
        arg_string(&statement.args[0])
            .map_err(|message| format!("the file is not a STEP body: `#{}`: {message}", statement.id))?;
        let location_ref = arg_ref(&statement.args[1])
            .map_err(|message| format!("the file is not a STEP body: `#{}`: {message}", statement.id))?;
        let axis_ref = arg_ref(&statement.args[2])
            .map_err(|message| format!("the file is not a STEP body: `#{}`: {message}", statement.id))?;
        let reference_ref = arg_ref(&statement.args[3])
            .map_err(|message| format!("the file is not a STEP body: `#{}`: {message}", statement.id))?;
        let location = points.get(&location_ref).copied().ok_or_else(|| {
            missing(&index, "the placement", statement.id, "a CARTESIAN_POINT", location_ref)
        })?;
        let axis = directions
            .get(&axis_ref)
            .copied()
            .ok_or_else(|| missing(&index, "the placement", statement.id, "a DIRECTION", axis_ref))?;
        let reference = directions
            .get(&reference_ref)
            .copied()
            .ok_or_else(|| missing(&index, "the placement", statement.id, "a DIRECTION", reference_ref))?;
        let is_z = axis[0].abs() <= 1e-12 && axis[1].abs() <= 1e-12 && (axis[2] - 1.0).abs() <= 1e-12;
        let is_x =
            (reference[0] - 1.0).abs() <= 1e-12 && reference[1].abs() <= 1e-12 && reference[2].abs() <= 1e-12;
        if !is_z || !is_x {
            return Err(format!(
                "the file is not a STEP body: the placement `#{}` is rotated: a feature has a place and no rotation",
                statement.id
            ));
        }
        placements.insert(statement.id, location);
    }

    // The solids, in the file's order.
    let mut solids: Vec<StepFeature> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for statement in &statements {
        let (kind, expected) = match statement.name.as_str() {
            "BLOCK" => ("box", 5usize),
            "RIGHT_CIRCULAR_CYLINDER" => ("cylinder", 4usize),
            _ => continue,
        };
        if statement.args.len() != expected {
            return Err(format!(
                "the file is not a STEP body: the `{}` `#{}` holds {} arguments and expects {expected}",
                statement.name,
                statement.id,
                statement.args.len()
            ));
        }
        let name = arg_string(&statement.args[0]).map_err(|message| {
            format!("the file is not a STEP body: the `{}` `#{}`: {message}", statement.name, statement.id)
        })?;
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(format!(
                "the file is not a STEP body: the `{}` `#{}` has no name",
                statement.name, statement.id
            ));
        }
        if names.iter().any(|held| held == &name) {
            return Err(format!("the file is not a STEP body: it has two solids named `{name}`"));
        }
        let place_ref = arg_ref(&statement.args[1]).map_err(|message| {
            format!("the file is not a STEP body: the `{}` `#{name}`: {message}", statement.name)
        })?;
        let place = placements.get(&place_ref).copied().ok_or_else(|| {
            missing(
                &index,
                &format!("the `{}` `{name}`", statement.name),
                statement.id,
                "an AXIS2_PLACEMENT_3D",
                place_ref,
            )
        })?;
        let mut values = if kind == "box" {
            let length = arg_number(&statement.args[2])
                .map_err(|message| format!("the file is not a STEP body: the `BLOCK` `{name}`: {message}"))?;
            let width = arg_number(&statement.args[3])
                .map_err(|message| format!("the file is not a STEP body: the `BLOCK` `{name}`: {message}"))?;
            let height = arg_number(&statement.args[4])
                .map_err(|message| format!("the file is not a STEP body: the `BLOCK` `{name}`: {message}"))?;
            json!({ "length": length, "width": width, "height": height })
        } else {
            let radius = arg_number(&statement.args[2]).map_err(|message| {
                format!("the file is not a STEP body: the `RIGHT_CIRCULAR_CYLINDER` `{name}`: {message}")
            })?;
            let height = arg_number(&statement.args[3]).map_err(|message| {
                format!("the file is not a STEP body: the `RIGHT_CIRCULAR_CYLINDER` `{name}`: {message}")
            })?;
            json!({ "radius": radius, "height": height })
        };
        // A place at the origin is no place at all: the model's own zero.
        if let Some(object) = values.as_object_mut() {
            for (axis, key) in place.iter().zip(["x", "y", "z"]) {
                if *axis != 0.0 {
                    object.insert(key.to_string(), json!(axis));
                }
            }
        }
        let checked = crate::body::checked_values(kind, &values, "solid.step.import").map_err(|error| {
            let reason = match error {
                EngineError::Failed { message, .. } => message,
                other => other.to_string(),
            };
            format!(
                "the file is not a STEP body: the `{}` `{name}` is not a {kind}: {reason}",
                statement.name
            )
        })?;
        names.push(name.clone());
        solids.push(StepFeature { name, kind, values: checked });
        if solids.len() > crate::body::MAX_FEATURES {
            return Err(format!(
                "the file is not a STEP body: it holds more than {} solids",
                crate::body::MAX_FEATURES
            ));
        }
    }
    if solids.is_empty() {
        return Err(
            "the file is not a STEP body: it holds no solid: a body is at least one BLOCK or RIGHT_CIRCULAR_CYLINDER primitive"
                .to_string(),
        );
    }
    Ok(solids)
}

/// The **refusal** of a reference that is not the entity it should be.
fn missing(
    index: &BTreeMap<u64, usize>,
    owner: &str,
    owner_id: u64,
    wanted: &str,
    referenced: u64,
) -> String {
    if index.contains_key(&referenced) {
        format!(
            "the file is not a STEP body: {owner} `#{owner_id}` names `#{referenced}`, which is not {wanted}"
        )
    } else {
        format!(
            "the file is not a STEP body: {owner} `#{owner_id}` names `#{referenced}`, which is not in the file"
        )
    }
}

/// A **STEP string**: single-quoted, with a quote doubled and control
/// characters flattened to spaces.
fn step_string(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '\'' => out.push_str("''"),
            ch if ch.is_control() => out.push(' '),
            ch => out.push(ch),
        }
    }
    out
}

/// A **STEP number**: a decimal literal, with a point after a whole number.
fn step_number(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('e') || text.contains('E') {
        return format!("{value:.17}");
    }
    if text.contains('.') { text } else { format!("{text}.") }
}

/// The **STEP text** the features of a body are written as.
fn step_text(document: &craftkit_sdk::Node) -> Result<String, String> {
    let mut lines: Vec<String> = Vec::new();
    let mut next = 1u64;
    for feature in document.children.iter().filter(|child| child.kind == crate::body::FEATURE_KIND) {
        let Some(kind) = feature.data.get("kind").and_then(|kind| kind.as_str()) else {
            return Err(format!("the feature `{}` has no kind", feature.name));
        };
        let Some(values) = feature.data.get("values") else {
            return Err(format!("the feature `{}` has no values", feature.name));
        };
        let number = |key: &str| values.get(key).and_then(|value| value.as_f64());
        let place = [number("x").unwrap_or(0.0), number("y").unwrap_or(0.0), number("z").unwrap_or(0.0)];
        let point = next;
        next += 1;
        lines.push(format!(
            "#{point}=CARTESIAN_POINT('',({},{},{}));",
            step_number(place[0]),
            step_number(place[1]),
            step_number(place[2])
        ));
        let axis = next;
        next += 1;
        lines.push(format!("#{axis}=DIRECTION('',({}));", [0.0f64, 0.0, 1.0].map(step_number).join(",")));
        let reference = next;
        next += 1;
        lines
            .push(format!("#{reference}=DIRECTION('',({}));", [1.0f64, 0.0, 0.0].map(step_number).join(",")));
        let placement = next;
        next += 1;
        lines.push(format!("#{placement}=AXIS2_PLACEMENT_3D('',#{point},#{axis},#{reference});"));
        let name = step_string(&feature.name);
        match kind {
            "box" => {
                let (Some(length), Some(width), Some(height)) =
                    (number("length"), number("width"), number("height"))
                else {
                    return Err(format!("the box `{}` has no length, width and height", feature.name));
                };
                lines.push(format!(
                    "#{next}=BLOCK('{name}',#{placement},{},{},{});",
                    step_number(length),
                    step_number(width),
                    step_number(height)
                ));
            }
            "cylinder" => {
                let (Some(radius), Some(height)) = (number("radius"), number("height")) else {
                    return Err(format!("the cylinder `{}` has no radius and height", feature.name));
                };
                lines.push(format!(
                    "#{next}=RIGHT_CIRCULAR_CYLINDER('{name}',#{placement},{},{});",
                    step_number(radius),
                    step_number(height)
                ));
            }
            other => {
                return Err(format!(
                    "`{other}` is not a kind of feature this writer can represent: it writes a box and a cylinder"
                ));
            }
        }
        next += 1;
    }
    if lines.is_empty() {
        return Err("a body needs at least one feature".to_string());
    }
    let mut out = String::new();
    out.push_str("ISO-10303-21;\n");
    out.push_str("HEADER;\n");
    out.push_str("FILE_DESCRIPTION(('craftkit solid body'),'2;1');\n");
    out.push_str(
        "FILE_NAME('body.step','1970-01-01T00:00:00',('craftkit'),(''),'craftkit','craftkit','');\n",
    );
    out.push_str("FILE_SCHEMA(('CRAFTKIT_SOLID_1'));\n");
    out.push_str("ENDSEC;\n");
    out.push_str("DATA;\n");
    for line in lines {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("ENDSEC;\n");
    out.push_str("END-ISO-10303-21;\n");
    Ok(out)
}

commands! {
    /// **Write** the body of a solid document as a **STEP** file.
    ///
    /// The body is written only when it can be represented: a document with
    /// no body, or a feature list that cannot be built, is refused and
    /// nothing is written.
    solid.step.export {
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
            let id = "solid.step.export".to_string();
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
            let text = step_text(&node).map_err(|message| EngineError::Failed {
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
                "bytes": text.len(),
            })))
        }
    }

    /// **Read** a **STEP** file and make the solid document its body names.
    ///
    /// Every entity of the file is one this reader builds, and the solids
    /// become the features of a new solid document; a STEP file that is not a
    /// body is refused by name.
    solid.step.import {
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
            let id = "solid.step.import".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed { id, message: "a file has a path".to_string() });
            }
            let text = craftkit_sdk::files::read_text_bounded(std::path::Path::new(&path), MAX_STEP_BYTES)
                .map_err(|message| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the file cannot be read: {message}"),
                })?;
            let solids = parse_step(&text).map_err(|message| EngineError::Failed {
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
