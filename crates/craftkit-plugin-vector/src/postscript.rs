//! The **PostScript** of an EPS file: a reader for the drawing in it.
//!
//! # What is read
//!
//! An EPS file is a **program** in PostScript, and this module plays
//! the part of it that draws:
//!
//! - the **path** operators — `newpath`, `moveto`, `lineto`,
//!   `curveto`, `closepath` and their relatives;
//! - the **painting** operators — `stroke`, `fill` and `eofill`;
//! - the **ink** — `setgray`, `setrgbcolor`, `setcmykcolor`,
//!   `setlinewidth`, `setlinecap`, `setlinejoin`, `setmiterlimit` and
//!   `setdash`;
//! - the **state** — `gsave` and `grestore`;
//! - the **place** — `concat`, `translate`, `scale` and `rotate`;
//! - the **definitions** — `def`, `dict`, `begin` and `end`, so that a
//!   file that names its own operators is read.
//!
//! # What is not read
//!
//! - **Text.** `show` and the fonts are not read, and a file that draws
//!   text says so.
//! - **Images.** `image`, `colorimage` and the rest are not read.
//! - **The shading** of a fill: `shfill` and the others are not read,
//!   and a file that fills with a shading is a file whose fill this
//!   reader cannot say.
//! - **The clip.** `clip` is played as far as the path goes, and the
//!   clip itself is not held.
//!
//! Every operator this reader does not know is **counted**, and the
//! count is in the answer: a file that draws more than this reader can
//! read says what it did not read.

use std::collections::BTreeMap;

use craftkit_sdk::{Cap, Colour, FillRule, Join, Path, Point, Segment, SubPath};

/// The most **tokens** one file may hold.
pub const MAX_EPS_TOKENS: usize = 4_000_000;

/// The most **paths** one file may draw.
pub const MAX_EPS_PATHS: usize = 100_000;

/// The most **points** one path may hold.
pub const MAX_EPS_POINTS: usize = 1_000_000;

/// One **token** of a PostScript program.
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    /// A number.
    Number(f64),
    /// A name: an operator or a name of a definition.
    Name(String),
    /// A **literal** name: the name of something, and not the thing.
    Literal(String),
    /// A text in brackets.
    Text(String),
    /// The start of an array.
    ArrayBegin,
    /// The end of an array.
    ArrayEnd,
    /// The start of a procedure.
    ProcBegin,
    /// The end of a procedure.
    ProcEnd,
}

/// One **value** on the stack.
#[derive(Clone, Debug)]
pub enum Value {
    /// A number.
    Number(f64),
    /// A literal name.
    Name(String),
    /// An array of tokens.
    Array(Vec<Token>),
    /// A procedure: the tokens of it.
    Procedure(Vec<Token>),
    /// A dictionary of names and what they are.
    Dict(BTreeMap<String, Value>),
    /// A text.
    Text(String),
}

/// One **path** of the drawing, and the paint it was given.
#[derive(Clone, Debug)]
pub struct Painted {
    /// The path itself.
    pub path: Path,
    /// The colour it is filled with, when it is filled.
    pub fill: Option<Colour>,
    /// The colour and the width it is stroked with, when it is stroked.
    pub stroke: Option<(Colour, f64)>,
}

/// The **drawing** of a file: the paths, and what was not read.
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    /// The paths of the drawing.
    pub paths: Vec<Painted>,
    /// The operators the reader did not know.
    pub skipped: Vec<String>,
    /// The **box** the file says it draws in.
    pub box_: Option<(f64, f64, f64, f64)>,
}

/// The **state** of the drawing.
#[derive(Clone, Debug)]
struct Graphics {
    /// The **matrix** the points are put through.
    matrix: [f64; 6],
    /// The colour of the ink.
    colour: Colour,
    /// How wide the line is.
    width: f64,
    /// How the ends of the line are drawn.
    cap: Cap,
    /// How the corners of the line are drawn.
    join: Join,
    /// The dashes of the line.
    dash: Vec<f64>,
}

impl Default for Graphics {
    fn default() -> Graphics {
        Graphics {
            matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            colour: Colour::BLACK,
            width: 1.0,
            cap: Cap::Butt,
            join: Join::Miter,
            dash: Vec::new(),
        }
    }
}

/// The **machine** that plays the program.
struct Machine {
    stack: Vec<Value>,
    dicts: Vec<BTreeMap<String, Value>>,
    graphics: Graphics,
    saved: Vec<Graphics>,
    path: Path,
    current: Option<Point>,
    painting: Vec<Painted>,
    skipped: Vec<String>,
    depth: usize,
}

impl Machine {
    /// A machine with nothing on it.
    fn new() -> Machine {
        Machine {
            stack: Vec::new(),
            dicts: vec![BTreeMap::new()],
            graphics: Graphics::default(),
            saved: Vec::new(),
            path: Path { subpaths: Vec::new(), rule: FillRule::NonZero },
            current: None,
            painting: Vec::new(),
            skipped: Vec::new(),
            depth: 0,
        }
    }

    /// The **number** on the top of the stack.
    fn number(&mut self) -> f64 {
        match self.stack.pop() {
            Some(Value::Number(value)) => value,
            Some(other) => {
                self.stack.push(other);
                0.0
            }
            None => 0.0,
        }
    }

    /// The **name** on the top of the stack: a literal name.
    fn name(&mut self) -> Option<String> {
        match self.stack.pop() {
            Some(Value::Name(name)) => Some(name),
            Some(other) => {
                self.stack.push(other);
                None
            }
            None => None,
        }
    }

    /// The **value** on the top of the stack.
    fn value(&mut self) -> Option<Value> {
        self.stack.pop()
    }

    /// A point, put through the matrix.
    fn point(&self, x: f64, y: f64) -> Point {
        let m = &self.graphics.matrix;
        Point::new(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    /// The **current point** of the path.
    fn current_point(&self) -> Point {
        self.current.unwrap_or(Point::new(0.0, 0.0))
    }

    /// The path **starts** again.
    fn new_path(&mut self) {
        self.path = Path { subpaths: Vec::new(), rule: FillRule::NonZero };
        self.current = None;
    }

    /// The path **moves** to a point.
    fn move_to(&mut self, x: f64, y: f64) {
        let point = self.point(x, y);
        let start = point;
        self.path.subpaths.push(SubPath { start, segments: Vec::new(), closed: false });
        self.current = Some(point);
    }

    /// A **line** to a point.
    fn line_to(&mut self, x: f64, y: f64) {
        let point = self.point(x, y);
        if self.path.subpaths.is_empty() {
            self.move_to(x, y);
            return;
        }
        if let Some(subpath) = self.path.subpaths.last_mut() {
            subpath.segments.push(Segment::Line { to: point });
        }
        self.current = Some(point);
    }

    /// A **curve** to a point.
    fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) {
        let control = self.point(x1, y1);
        let second = self.point(x2, y2);
        let end = self.point(x3, y3);
        if self.path.subpaths.is_empty() {
            self.move_to(x1, y1);
        }
        if let Some(subpath) = self.path.subpaths.last_mut() {
            subpath.segments.push(Segment::Cubic { c1: control, c2: second, to: end });
        }
        self.current = Some(end);
    }

    /// The shape is **closed**.
    fn close_path(&mut self) {
        if let Some(subpath) = self.path.subpaths.last_mut() {
            subpath.closed = true;
        }
    }

    /// The path is **painted**, and it is done with.
    fn paint(&mut self, fill: bool, stroke: bool, even_odd: bool) {
        let path = std::mem::replace(&mut self.path, Path { subpaths: Vec::new(), rule: FillRule::NonZero });
        self.current = None;
        if path.subpaths.is_empty() {
            return;
        }
        let points: usize = path.subpaths.iter().map(|subpath| subpath.segments.len() + 1).sum();
        if points > MAX_EPS_POINTS {
            self.skipped.push(format!("a path of more than {MAX_EPS_POINTS} points"));
            return;
        }
        if self.painting.len() >= MAX_EPS_PATHS {
            self.skipped.push(format!("more than {MAX_EPS_PATHS} paths"));
            return;
        }
        let mut path = path;
        if even_odd {
            path.rule = FillRule::EvenOdd;
        }
        self.painting.push(Painted {
            path,
            fill: if fill { Some(self.graphics.colour) } else { None },
            stroke: if stroke { Some((self.graphics.colour, self.graphics.width)) } else { None },
        });
    }
}

/// Read the **drawing** of a PostScript program.
pub fn read(text: &str) -> Result<Drawing, String> {
    let tokens = tokenize(text)?;
    let mut machine = Machine::new();
    let mut drawing = Drawing { box_: the_bounding_box(text), ..Drawing::default() };
    machine.execute(&tokens)?;
    drawing.paths = machine.painting;
    drawing.skipped = machine.skipped;
    Ok(drawing)
}

/// The **bounding box** of the file, from the comments at its head.
fn the_bounding_box(text: &str) -> Option<(f64, f64, f64, f64)> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("%%BoundingBox:") else { continue };
        let numbers: Vec<f64> = rest.split_whitespace().filter_map(|word| word.parse::<f64>().ok()).collect();
        if numbers.len() >= 4 {
            return Some((numbers[0], numbers[1], numbers[2], numbers[3]));
        }
    }
    None
}

/// The **tokens** of a program.
pub fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if out.len() >= MAX_EPS_TOKENS {
            return Err(format!("the file holds more than {MAX_EPS_TOKENS} tokens"));
        }
        let character = bytes[at];
        if character.is_whitespace() {
            at += 1;
            continue;
        }
        if character == '%' {
            while at < bytes.len() && bytes[at] != '\n' {
                at += 1;
            }
            continue;
        }
        if character == '(' {
            let (value, next) = read_text(&bytes, at)?;
            out.push(Token::Text(value));
            at = next;
            continue;
        }
        if character == '/' {
            at += 1;
            let start = at;
            while at < bytes.len() && !is_delimiter(bytes[at]) {
                at += 1;
            }
            out.push(Token::Literal(bytes[start..at].iter().collect()));
            continue;
        }
        if character == '<' && at + 1 < bytes.len() && bytes[at + 1] == '<' {
            out.push(Token::ArrayBegin);
            at += 2;
            continue;
        }
        if character == '>' && at + 1 < bytes.len() && bytes[at + 1] == '>' {
            out.push(Token::ArrayEnd);
            at += 2;
            continue;
        }
        match character {
            '[' => {
                out.push(Token::ArrayBegin);
                at += 1;
                continue;
            }
            ']' => {
                out.push(Token::ArrayEnd);
                at += 1;
                continue;
            }
            '{' => {
                out.push(Token::ProcBegin);
                at += 1;
                continue;
            }
            '}' => {
                out.push(Token::ProcEnd);
                at += 1;
                continue;
            }
            _ => {}
        }
        if character.is_ascii_digit() || character == '.' || character == '-' || character == '+' {
            let start = at;
            let mut seen = false;
            while at < bytes.len() {
                let character = bytes[at];
                if character.is_ascii_digit() {
                    seen = true;
                    at += 1;
                } else if character == '.'
                    || ((character == '-' || character == '+')
                        && (at == start || bytes[at - 1] == 'e' || bytes[at - 1] == 'E'))
                    || ((character == 'e' || character == 'E')
                        && seen
                        && at + 1 < bytes.len()
                        && (bytes[at + 1].is_ascii_digit() || bytes[at + 1] == '-' || bytes[at + 1] == '+'))
                {
                    at += 1;
                } else {
                    break;
                }
            }
            let word: String = bytes[start..at].iter().collect();
            match word.parse::<f64>() {
                Ok(value) if value.is_finite() => out.push(Token::Number(value)),
                _ => return Err(format!("`{word}` is not a number")),
            }
            continue;
        }
        let start = at;
        while at < bytes.len() && !is_delimiter(bytes[at]) {
            at += 1;
        }
        out.push(Token::Name(bytes[start..at].iter().collect()));
    }
    Ok(out)
}

/// Whether a character **ends** a word.
fn is_delimiter(character: char) -> bool {
    character.is_whitespace()
        || matches!(character, '(' | ')' | '<' | '>' | '[' | ']' | '{' | '}' | '/' | '%')
}

/// The **text** in brackets, and the place after it.
fn read_text(bytes: &[char], at: usize) -> Result<(String, usize), String> {
    let mut out = String::new();
    let mut depth = 1usize;
    let mut index = at + 1;
    while index < bytes.len() {
        let character = bytes[index];
        match character {
            '\\' => {
                index += 1;
                let Some(next) = bytes.get(index) else { break };
                match next {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(*other),
                }
                index += 1;
            }
            '(' => {
                depth += 1;
                out.push('(');
                index += 1;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok((out, index + 1));
                }
                out.push(')');
                index += 1;
            }
            other => {
                out.push(other);
                index += 1;
            }
        }
    }
    Err("the text in brackets is never closed".to_string())
}

impl Machine {
    /// **Play** a program.
    fn execute(&mut self, tokens: &[Token]) -> Result<(), String> {
        let mut at = 0usize;
        while at < tokens.len() {
            let token = tokens[at].clone();
            at += 1;
            match token {
                Token::Number(value) => self.stack.push(Value::Number(value)),
                Token::Literal(name) => self.stack.push(Value::Name(name)),
                Token::Text(text) => self.stack.push(Value::Text(text)),
                Token::ArrayBegin => {
                    let (array, next) = collect(tokens, at, &Token::ArrayEnd)?;
                    self.stack.push(Value::Array(array));
                    at = next;
                }
                Token::ProcBegin => {
                    let (procedure, next) = collect(tokens, at, &Token::ProcEnd)?;
                    self.stack.push(Value::Procedure(procedure));
                    at = next;
                }
                Token::ArrayEnd | Token::ProcEnd => {}
                Token::Name(name) => {
                    if self.run_defined(&name)? {
                        continue;
                    }
                    self.run_operator(&name);
                }
            }
        }
        Ok(())
    }

    /// Whether the name is **defined**, and play it when it is.
    fn run_defined(&mut self, name: &str) -> Result<bool, String> {
        let found = self.dicts.iter().rev().find_map(|dict| dict.get(name).cloned());
        let Some(Value::Procedure(body)) = found else { return Ok(false) };
        self.depth += 1;
        if self.depth > 64 {
            self.depth -= 1;
            return Err("the definitions of the file are too deep".to_string());
        }
        let result = self.execute(&body);
        self.depth -= 1;
        result?;
        Ok(true)
    }

    /// Play an **operator** of PostScript.
    fn run_operator(&mut self, name: &str) {
        match name {
            "def" => {
                let Some(value) = self.value() else { return };
                let Some(key) = self.name() else { return };
                if let Some(dict) = self.dicts.last_mut() {
                    dict.insert(key, value);
                }
            }
            "dict" => {
                self.number();
                self.stack.push(Value::Dict(BTreeMap::new()));
            }
            "begin" => {
                if let Some(Value::Dict(dict)) = self.value() {
                    self.dicts.push(dict);
                }
            }
            "end" => {
                if self.dicts.len() > 1 {
                    self.dicts.pop();
                }
            }
            "bind" => {
                if let Some(value) = self.value() {
                    self.stack.push(value);
                }
            }
            "load" => {
                if let Some(Value::Name(key)) = self.value() {
                    let found = self.dicts.iter().rev().find_map(|dict| dict.get(&key).cloned());
                    match found {
                        Some(value) => self.stack.push(value),
                        None => self.skipped.push(key),
                    }
                }
            }
            "newpath" => self.new_path(),
            "moveto" => {
                let y = self.number();
                let x = self.number();
                self.move_to(x, y);
            }
            "rmoveto" => {
                let y = self.number();
                let x = self.number();
                let here = self.current_point();
                self.move_to(here.x + x, here.y + y);
            }
            "lineto" => {
                let y = self.number();
                let x = self.number();
                self.line_to(x, y);
            }
            "rlineto" => {
                let y = self.number();
                let x = self.number();
                let here = self.current_point();
                self.line_to(here.x + x, here.y + y);
            }
            "curveto" => {
                let y3 = self.number();
                let x3 = self.number();
                let y2 = self.number();
                let x2 = self.number();
                let y1 = self.number();
                let x1 = self.number();
                self.curve_to(x1, y1, x2, y2, x3, y3);
            }
            "rcurveto" => {
                let y3 = self.number();
                let x3 = self.number();
                let y2 = self.number();
                let x2 = self.number();
                let y1 = self.number();
                let x1 = self.number();
                let here = self.current_point();
                self.curve_to(here.x + x1, here.y + y1, here.x + x2, here.y + y2, here.x + x3, here.y + y3);
            }
            "closepath" => self.close_path(),
            "stroke" => self.paint(false, true, false),
            "fill" => self.paint(true, false, false),
            "eofill" => self.paint(true, false, true),
            "clip" | "eoclip" => {
                // The clip is played as far as the path goes, and the
                // path is done with.
                self.new_path();
            }
            "setgray" => {
                let value = self.number();
                self.graphics.colour = grey(value);
            }
            "setrgbcolor" => {
                let blue = self.number();
                let green = self.number();
                let red = self.number();
                self.graphics.colour = Colour([red as f32, green as f32, blue as f32, 1.0]);
            }
            "setcmykcolor" => {
                let black = self.number();
                let yellow = self.number();
                let magenta = self.number();
                let cyan = self.number();
                self.graphics.colour = cmyk(cyan, magenta, yellow, black);
            }
            "setlinewidth" => {
                let value = self.number();
                self.graphics.width = value;
            }
            "setlinecap" => {
                let value = self.number();
                self.graphics.cap = match value as i64 {
                    1 => Cap::Round,
                    2 => Cap::Square,
                    _ => Cap::Butt,
                };
            }
            "setlinejoin" => {
                let value = self.number();
                self.graphics.join = match value as i64 {
                    1 => Join::Round,
                    2 => Join::Bevel,
                    _ => Join::Miter,
                };
            }
            "setmiterlimit" | "setflat" | "setlineadapt" | "setstrokeadjust" | "setoverprint" => {
                self.number();
            }
            "setdash" => {
                let _offset = self.number();
                let dash = match self.value() {
                    Some(Value::Array(tokens)) => tokens
                        .iter()
                        .filter_map(|token| match token {
                            Token::Number(value) => Some(*value),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                self.graphics.dash = dash;
            }
            "gsave" => {
                let state = self.graphics.clone();
                self.saved.push(state);
            }
            "grestore" => {
                if let Some(state) = self.saved.pop() {
                    self.graphics = state;
                }
            }
            "concat" => {
                let f = self.number();
                let e = self.number();
                let d = self.number();
                let c = self.number();
                let b = self.number();
                let a = self.number();
                self.graphics.matrix = multiply([a, b, c, d, e, f], self.graphics.matrix);
            }
            "translate" => {
                let y = self.number();
                let x = self.number();
                self.graphics.matrix = multiply([1.0, 0.0, 0.0, 1.0, x, y], self.graphics.matrix);
            }
            "scale" => {
                let y = self.number();
                let x = self.number();
                self.graphics.matrix = multiply([x, 0.0, 0.0, y, 0.0, 0.0], self.graphics.matrix);
            }
            "rotate" => {
                let angle = self.number();
                let (sin, cos) = angle.sin_cos();
                self.graphics.matrix = multiply([cos, sin, -sin, cos, 0.0, 0.0], self.graphics.matrix);
            }
            "showpage" | "erasepage" | "initgraphics" | "initclip" | "setpagedevice" => {}
            "show" => {
                let text = match self.value() {
                    Some(Value::Text(text)) => text,
                    _ => String::new(),
                };
                self.skipped.push(format!("the text `{text}`"));
            }
            "stringwidth" | "findfont" | "scalefont" | "setfont" => {
                self.value();
                self.skipped.push(name.to_string());
            }
            _ => self.skipped.push(name.to_string()),
        }
    }
}

/// The **tokens** of an array or a procedure, and the place after it.
fn collect(tokens: &[Token], at: usize, end: &Token) -> Result<(Vec<Token>, usize), String> {
    let mut out = Vec::new();
    let mut index = at;
    while index < tokens.len() {
        if &tokens[index] == end {
            return Ok((out, index + 1));
        }
        out.push(tokens[index].clone());
        index += 1;
    }
    Err("the file ends inside an array or a procedure".to_string())
}

/// The product of two **matrices**.
fn multiply(first: [f64; 6], second: [f64; 6]) -> [f64; 6] {
    let (a, b, c, d, e, f) = (first[0], first[1], first[2], first[3], first[4], first[5]);
    let (g, h, i, j, k, l) = (second[0], second[1], second[2], second[3], second[4], second[5]);
    [a * g + b * h, a * i + b * j, c * g + d * h, c * i + d * j, e * g + f * h + k, e * i + f * j + l]
}

/// A **grey**, as a colour.
fn grey(value: f64) -> Colour {
    let value = value.clamp(0.0, 1.0) as f32;
    Colour([value, value, value, 1.0])
}

/// A colour of the **press**, as a colour of the screen.
fn cmyk(cyan: f64, magenta: f64, yellow: f64, black: f64) -> Colour {
    let red = (1.0 - cyan) * (1.0 - black);
    let green = (1.0 - magenta) * (1.0 - black);
    let blue = (1.0 - yellow) * (1.0 - black);
    Colour([red as f32, green as f32, blue as f32, 1.0])
}
