//! The **word-processing document**: a package read and written.
//!
//! A DOCX file is a **package** — a ZIP archive — and the document in
//! it is one XML part, `word/document.xml`. The reader opens the
//! package with the tree's own package reader, reads that part with
//! the tree's own XML reader, and walks it: a **paragraph** is a `p`, a
//! **run** is an `r`, the text of a run is its `t` children, and a
//! **table** is a `tbl` of `tr` rows of `tc` cells.
//!
//! The writer writes the same parts back, and the package it writes
//! holds its parts **stored**: the format does not ask for compression,
//! and a stored part is a part that cannot be wrong.

use crate::{Align, Block, Cell, Document, Error, Paragraph, Run, Table};

/// The most a **document part** may hold, in bytes.
pub const MAX_DOCUMENT_PART: u64 = 64 * 1024 * 1024;

/// The **part** that holds the document.
const DOCUMENT_PART: &str = "word/document.xml";

/// Read a package into a document.
pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    let mut package = craftkit_zip::Package::open(bytes).map_err(|why| Error::Package(why.to_string()))?;
    let part = package
        .read_limited(DOCUMENT_PART, MAX_DOCUMENT_PART)
        .map_err(|why| Error::Package(why.to_string()))?;
    let Some(part) = part else {
        return Err(Error::Format(format!("the package holds no {DOCUMENT_PART}")));
    };
    let root = craftkit_xml::parse(&part).map_err(|why| Error::Xml(why.to_string()))?;
    let Some(body) = root.path(&["body"]) else {
        return Err(Error::Format("the document holds no body".to_string()));
    };
    let mut blocks: Vec<Block> = Vec::new();
    for child in &body.children {
        match child.name.as_str() {
            "p" => blocks.push(Block::Paragraph(paragraph_of(child))),
            "tbl" => blocks.push(Block::Table(table_of(child))),
            _ => {}
        }
    }
    Ok(Document { blocks })
}

/// The **paragraph** an element holds.
fn paragraph_of(element: &craftkit_xml::El) -> Paragraph {
    let align = element.path(&["pPr", "jc"]).and_then(|jc| jc.attr("val")).and_then(Align::of_name);
    let mut runs: Vec<Run> = Vec::new();
    for run in element.kids("r") {
        let bold = run.path(&["rPr", "b"]).map(|bold| bold.flag("val", true)).unwrap_or(false);
        let italic = run.path(&["rPr", "i"]).map(|italic| italic.flag("val", true)).unwrap_or(false);
        let mut text = String::new();
        for child in &run.children {
            match child.name.as_str() {
                "t" => text.push_str(&child.text),
                "tab" => text.push('\t'),
                "br" => text.push('\n'),
                _ => {}
            }
        }
        if text.is_empty() && !bold && !italic {
            continue;
        }
        runs.push(Run { text, bold, italic });
    }
    Paragraph { runs, align }
}

/// The **table** an element holds.
fn table_of(element: &craftkit_xml::El) -> Table {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    for row in element.kids("tr") {
        let mut cells: Vec<Cell> = Vec::new();
        for cell in row.kids("tc") {
            let mut blocks: Vec<Block> = Vec::new();
            for child in &cell.children {
                match child.name.as_str() {
                    "p" => blocks.push(Block::Paragraph(paragraph_of(child))),
                    "tbl" => blocks.push(Block::Table(table_of(child))),
                    _ => {}
                }
            }
            cells.push(Cell { blocks });
        }
        rows.push(cells);
    }
    Table { rows }
}

/// Write a document as a package.
pub fn write(document: &Document) -> Result<Vec<u8>, Error> {
    let mut body = String::new();
    for block in &document.blocks {
        match block {
            Block::Paragraph(paragraph) => body.push_str(&paragraph_xml(paragraph)),
            Block::Table(table) => body.push_str(&table_xml(table)),
        }
    }
    let document_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\n\
         <w:body>{body}</w:body>\n</w:document>\n"
    );
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\n\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\n\
        </Types>\n";
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\n\
        </Relationships>\n";
    let document_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"/>\n";
    let parts: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", content_types.as_bytes().to_vec()),
        ("_rels/.rels", root_rels.as_bytes().to_vec()),
        ("word/_rels/document.xml.rels", document_rels.as_bytes().to_vec()),
        (DOCUMENT_PART, document_xml.as_bytes().to_vec()),
    ];
    Ok(zip(&parts))
}

/// The **XML** of a paragraph.
fn paragraph_xml(paragraph: &Paragraph) -> String {
    let mut out = String::from("<w:p>");
    if let Some(align) = paragraph.align {
        out.push_str(&format!("<w:pPr><w:jc w:val=\"{}\"/></w:pPr>", align.name()));
    }
    for run in &paragraph.runs {
        out.push_str("<w:r>");
        if run.bold || run.italic {
            out.push_str("<w:rPr>");
            if run.bold {
                out.push_str("<w:b/>");
            }
            if run.italic {
                out.push_str("<w:i/>");
            }
            out.push_str("</w:rPr>");
        }
        out.push_str(&format!("<w:t xml:space=\"preserve\">{}</w:t>", escape(&run.text)));
        out.push_str("</w:r>");
    }
    out.push_str("</w:p>");
    out
}

/// The **XML** of a table.
fn table_xml(table: &Table) -> String {
    let mut out = String::from("<w:tbl>");
    for row in &table.rows {
        out.push_str("<w:tr>");
        for cell in row {
            out.push_str("<w:tc>");
            for block in &cell.blocks {
                match block {
                    Block::Paragraph(paragraph) => out.push_str(&paragraph_xml(paragraph)),
                    Block::Table(table) => out.push_str(&table_xml(table)),
                }
            }
            out.push_str("</w:tc>");
        }
        out.push_str("</w:tr>");
    }
    out.push_str("</w:tbl>");
    out
}

/// The **escaped** text of a run.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// Write a **package**: its parts, stored.
///
/// The format is the tree's own: a local header for each part, the
/// directory in the middle, and the end of the directory at the end.
fn zip(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    let mut count: u16 = 0;
    for (name, data) in parts {
        let offset = out.len() as u32;
        let crc = craftkit_zip::crc32(data);
        let size = data.len() as u32;
        let bytes = name.as_bytes();
        // The **local header**.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(bytes);
        out.extend_from_slice(data);
        // The **directory entry**.
        directory.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&crc.to_le_bytes());
        directory.extend_from_slice(&size.to_le_bytes());
        directory.extend_from_slice(&size.to_le_bytes());
        directory.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u32.to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(bytes);
        count = count.saturating_add(1);
    }
    let directory_offset = out.len() as u32;
    let directory_size = directory.len() as u32;
    out.extend_from_slice(&directory);
    // The **end of the directory**.
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&directory_size.to_le_bytes());
    out.extend_from_slice(&directory_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
