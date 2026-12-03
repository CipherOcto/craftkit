//! The **markup**: text with marks in it, read and written.
//!
//! The markup this reader knows is the plain one: a **heading** — a
//! line of `#`s — a **paragraph**, an **item** of a list, a **table**
//! of lines with `|` in them, and the two **marks** inside a line:
//! `**bold**` and `*italic*`.
//!
//! The writer writes what the reader reads: a heading is a paragraph
//! whose run is bold, an item is a paragraph that begins with `- `, and
//! a table is a table of lines with `|` in them.

use crate::{Block, Cell, Document, Paragraph, Run, Table};

/// Read markup into a document.
pub fn read(bytes: &[u8]) -> Document {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<Block> = Vec::new();
    let mut at = 0usize;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        // A **table**: a line with `|` in it, and a line of dashes
        // under it.
        if line.contains('|') && at + 1 < lines.len() && is_a_rule(lines[at + 1]) {
            let mut rows: Vec<Vec<Cell>> = Vec::new();
            rows.push(row_of(line));
            at += 2;
            while at < lines.len() && lines[at].contains('|') {
                rows.push(row_of(lines[at]));
                at += 1;
            }
            blocks.push(Block::Table(Table { rows }));
            continue;
        }
        // A **heading**: a line of `#`s.
        if let Some(rest) = line.trim_start().strip_prefix('#') {
            let level = 1 + rest.chars().take_while(|hash| *hash == '#').count();
            let text = rest.trim_start_matches('#').trim();
            let _ = level;
            blocks.push(Block::Paragraph(Paragraph {
                runs: vec![Run { text: text.to_string(), bold: true, italic: false }],
                align: None,
            }));
            at += 1;
            continue;
        }
        // An **item** of a list: a line that begins with `- ` or `* `.
        if let Some(text) = item_of(line) {
            blocks.push(Block::Paragraph(paragraph_of(text, false, false)));
            at += 1;
            continue;
        }
        // A **paragraph**: the lines of it, joined with a space.
        let mut words: Vec<String> = Vec::new();
        while at < lines.len() {
            let line = lines[at];
            if line.trim().is_empty() {
                break;
            }
            if line.trim_start().starts_with('#') || item_of(line).is_some() || line.contains('|') {
                break;
            }
            words.push(line.trim().to_string());
            at += 1;
        }
        if words.is_empty() {
            at += 1;
            continue;
        }
        blocks.push(Block::Paragraph(paragraph_of(&words.join(" "), false, false)));
    }
    Document { blocks }
}

/// Write a document as markup.
pub fn write(document: &Document) -> String {
    let mut out: Vec<String> = Vec::new();
    for block in &document.blocks {
        match block {
            Block::Paragraph(paragraph) => {
                let text: String = paragraph
                    .runs
                    .iter()
                    .map(|run| {
                        if run.bold {
                            format!("**{}**", run.text)
                        } else if run.italic {
                            format!("*{}*", run.text)
                        } else {
                            run.text.clone()
                        }
                    })
                    .collect();
                let bold = paragraph.runs.iter().all(|run| run.bold) && !paragraph.runs.is_empty();
                if bold && paragraph.runs.len() == 1 {
                    out.push(format!("# {text}").replace("**", ""));
                } else {
                    out.push(text);
                }
            }
            Block::Table(table) => {
                for row in &table.rows {
                    let cells: Vec<String> = row
                        .iter()
                        .map(|cell| {
                            cell.blocks
                                .iter()
                                .map(|block| match block {
                                    Block::Paragraph(paragraph) => {
                                        paragraph.runs.iter().map(|run| run.text.as_str()).collect::<String>()
                                    }
                                    Block::Table(_) => String::new(),
                                })
                                .collect::<Vec<String>>()
                                .join(" ")
                        })
                        .collect();
                    out.push(format!("| {} |", cells.join(" | ")));
                }
                out.push("| --- | --- |".to_string());
            }
        }
    }
    out.join("\n\n")
}

/// Whether a line is the **rule** under a table's head.
fn is_a_rule(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('|')
        && trimmed.chars().all(|character| character == '|' || character == '-' || character == ' ')
        && trimmed.contains('-')
}

/// The **text** of an item of a list, if the line is one.
fn item_of(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            return Some(rest.trim());
        }
    }
    None
}

/// The **cells** of a row of a table.
fn row_of(line: &str) -> Vec<Cell> {
    let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
    let cells: Vec<Cell> = trimmed
        .split('|')
        .map(|cell| Cell { blocks: vec![Block::Paragraph(paragraph_of(cell.trim(), false, false))] })
        .collect();
    cells
}

/// A **paragraph** of one run, with the marks inside it read.
fn paragraph_of(text: &str, bold: bool, italic: bool) -> Paragraph {
    Paragraph { runs: runs_of(text, bold, italic), align: None }
}

/// The **runs** of a line of markup: the marks inside it.
fn runs_of(text: &str, bold: bool, italic: bool) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut current = String::new();
    let characters: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    while at < characters.len() {
        let rest: String = characters[at..].iter().collect();
        if let Some(after) = rest.strip_prefix("**")
            && let Some(end) = after.find("**")
        {
            if !current.is_empty() {
                runs.push(Run { text: current.clone(), bold, italic });
                current.clear();
            }
            runs.push(Run { text: after[..end].to_string(), bold: true, italic });
            at += 2 + end + 2;
            continue;
        }
        if rest.starts_with('*')
            && let Some(end) = rest[1..].find('*')
            && end > 0
        {
            if !current.is_empty() {
                runs.push(Run { text: current.clone(), bold, italic });
                current.clear();
            }
            runs.push(Run { text: rest[1..1 + end].to_string(), bold, italic: true });
            at += 1 + end + 1;
            continue;
        }
        current.push(characters[at]);
        at += 1;
    }
    if !current.is_empty() {
        runs.push(Run { text: current, bold, italic });
    }
    if runs.is_empty() {
        runs.push(Run { text: String::new(), bold, italic });
    }
    runs
}
