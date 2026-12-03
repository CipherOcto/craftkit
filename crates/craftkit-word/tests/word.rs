//! The **word-processing document**: read and written.

use craftkit_word::{Align, Block, Document, Format, MAX_DOCUMENT_PART, Paragraph, Run, Table, Word};

/// A document of two paragraphs and a table.
fn a_document() -> Document {
    Document {
        blocks: vec![
            Block::Paragraph(Paragraph {
                runs: vec![
                    Run { text: "The ".to_string(), bold: false, italic: false },
                    Run { text: "letter".to_string(), bold: true, italic: false },
                    Run { text: " is here.".to_string(), bold: false, italic: true },
                ],
                align: Some(Align::Center),
            }),
            Block::Paragraph(Paragraph {
                runs: vec![Run { text: "And the second one.".to_string(), bold: false, italic: false }],
                align: None,
            }),
            Block::Table(Table {
                rows: vec![
                    vec![
                        craftkit_word::Cell {
                            blocks: vec![Block::Paragraph(Paragraph {
                                runs: vec![Run { text: "one".to_string(), bold: false, italic: false }],
                                align: None,
                            })],
                        },
                        craftkit_word::Cell {
                            blocks: vec![Block::Paragraph(Paragraph {
                                runs: vec![Run { text: "two".to_string(), bold: false, italic: false }],
                                align: None,
                            })],
                        },
                    ],
                    vec![
                        craftkit_word::Cell {
                            blocks: vec![Block::Paragraph(Paragraph {
                                runs: vec![Run { text: "three".to_string(), bold: false, italic: false }],
                                align: None,
                            })],
                        },
                        craftkit_word::Cell {
                            blocks: vec![Block::Paragraph(Paragraph {
                                runs: vec![Run { text: "four".to_string(), bold: false, italic: false }],
                                align: None,
                            })],
                        },
                    ],
                ],
            }),
        ],
    }
}

/// A document written as a **package** is read back as it was.
#[test]
fn a_document_written_as_a_package_is_read_back_as_it_was() {
    let document = a_document();
    let bytes = Word::write(&document, Format::Docx).expect("the document is written");
    let read = Word::read(&bytes, Format::Docx).expect("the document is read");
    assert_eq!(read, document, "the document is the document");
}

/// The **alignment** of a paragraph is read back.
#[test]
fn the_alignment_of_a_paragraph_is_read_back() {
    let document = Document {
        blocks: vec![Block::Paragraph(Paragraph {
            runs: vec![Run { text: "The letter.".to_string(), bold: false, italic: false }],
            align: Some(Align::Right),
        })],
    };
    let bytes = Word::write(&document, Format::Docx).expect("the document is written");
    let read = Word::read(&bytes, Format::Docx).expect("the document is read");
    match &read.blocks[0] {
        Block::Paragraph(paragraph) => {
            assert_eq!(paragraph.align, Some(Align::Right), "it stands to the right")
        }
        Block::Table(_) => panic!("the block is a paragraph"),
    }
}

/// Bytes that are **not a package** are refused.
#[test]
fn bytes_that_are_not_a_package_are_refused() {
    let error = Word::read(b"not a package at all", Format::Docx).expect_err("it is not a package");
    assert!(error.to_string().contains("package"), "the refusal says why, and it says {error}");
}

/// A **package**: some parts, stored. The same shape the writer
/// writes, so a test may hold a package the writer did not write.
fn a_package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    let mut count: u16 = 0;
    for (name, data) in parts {
        let offset = out.len() as u32;
        let crc = craftkit_zip::crc32(data);
        let size = data.len() as u32;
        let bytes = name.as_bytes();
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

/// A package with **no document** in it is refused.
#[test]
fn a_package_with_no_document_is_refused() {
    let bytes = a_package(&[("word/styles.xml", b"<styles/>")]);
    let error = Word::read(&bytes, Format::Docx).expect_err("the package holds no document");
    assert!(error.to_string().contains("document.xml"), "the refusal says why, and it says {error}");
}

/// A package whose document is **not XML** is refused.
#[test]
fn a_package_whose_document_is_not_xml_is_refused() {
    let bytes = a_package(&[("word/document.xml", b"this is not xml at all")]);
    let error = Word::read(&bytes, Format::Docx).expect_err("the document is not XML");
    assert!(error.to_string().contains("XML"), "the refusal says why, and it says {error}");
}

/// The **markup** is read: a heading, a paragraph with marks in it, an
/// item of a list and a table.
#[test]
fn the_markup_is_read() {
    let markup = "# The heading\n\nThe letter is **bold** and *italic*.\n\n- the first item\n\n| one | two |\n| --- | --- |\n| three | four |\n";
    let document = Word::read(markup.as_bytes(), Format::Markdown).expect("the markup is read");
    assert_eq!(document.blocks.len(), 4, "there are four blocks: {document:?}");
    match &document.blocks[0] {
        Block::Paragraph(paragraph) => {
            assert_eq!(paragraph.runs[0].text, "The heading", "the heading is the heading");
            assert!(paragraph.runs[0].bold, "and it is bold");
        }
        Block::Table(_) => panic!("the block is a paragraph"),
    }
    match &document.blocks[1] {
        Block::Paragraph(paragraph) => {
            assert_eq!(paragraph.runs.len(), 5, "the marks are runs: {paragraph:?}");
            assert!(paragraph.runs[1].bold, "the bold is bold");
            assert!(paragraph.runs[3].italic, "and the italic is italic");
        }
        Block::Table(_) => panic!("the block is a paragraph"),
    }
    match &document.blocks[2] {
        Block::Paragraph(paragraph) => {
            assert_eq!(paragraph.runs[0].text, "the first item", "the item is the item");
        }
        Block::Table(_) => panic!("the block is a paragraph"),
    }
    match &document.blocks[3] {
        Block::Table(table) => {
            assert_eq!(table.rows.len(), 2, "the table has two rows");
            assert_eq!(table.rows[0].len(), 2, "and two columns");
        }
        Block::Paragraph(_) => panic!("the block is a table"),
    }
}

/// The **markup** is written, and read back.
#[test]
fn the_markup_is_written_and_read_back() {
    let document = Document {
        blocks: vec![Block::Paragraph(Paragraph {
            runs: vec![
                Run { text: "The ".to_string(), bold: false, italic: false },
                Run { text: "letter".to_string(), bold: true, italic: false },
            ],
            align: None,
        })],
    };
    let bytes = Word::write(&document, Format::Markdown).expect("the markup is written");
    let text = String::from_utf8(bytes).expect("the markup is text");
    assert_eq!(text, "The **letter**", "the mark is written: {text}");
}

/// **Plain text** is read: a blank line ends a paragraph.
#[test]
fn plain_text_is_read() {
    let text = "The first one.\n\nThe second one.";
    let document = Word::read(text.as_bytes(), Format::Text).expect("the text is read");
    assert_eq!(document.blocks.len(), 2, "there are two paragraphs: {document:?}");
    let written = Word::write(&document, Format::Text).expect("the text is written");
    assert_eq!(String::from_utf8(written).expect("the text is text"), text, "and it is written back");
}

/// A format the library does **not** hold is refused by name.
#[test]
fn a_format_that_is_not_held_is_refused_by_name() {
    assert!(Format::of_name("docx").is_some(), "the docx is held");
    assert!(Format::of_name("markdown").is_some(), "the markup is held");
    assert!(Format::of_name("text").is_some(), "the plain text is held");
    let error = craftkit_word::format_of("odt").expect_err("the library holds no such format");
    assert!(error.to_string().contains("odt"), "the refusal names the format: {error}");
}

/// The **plain text** of a document is every block, as text.
#[test]
fn the_plain_text_of_a_document_is_every_block() {
    let text = craftkit_word::plain_text(&a_document());
    assert!(text.contains("The letter is here."), "the paragraph is in the text: {text}");
    assert!(text.contains("one\ttwo"), "and the table: {text}");
}

/// The **most** a document part may hold is named here, so that the
/// bound is a fact of the tree and not a number in a comment.
#[test]
fn the_document_part_bound_is_named() {
    assert_eq!(MAX_DOCUMENT_PART, 64 * 1024 * 1024, "the bound is sixty-four megabytes");
}
