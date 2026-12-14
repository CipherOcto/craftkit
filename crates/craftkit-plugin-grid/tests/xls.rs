//! The **legacy workbook**: the file of the old format, read into the
//! tree's sheets.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_grid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the grid battery.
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

/// One **record** of the stream: its id, its length and its bytes.
fn record(id: u16, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&id.to_le_bytes());
    bytes.extend_from_slice(&(data.len() as u16).to_le_bytes());
    bytes.extend_from_slice(data);
    bytes
}

/// A **string** of BIFF8: the count of its characters, the way they
/// are written and the characters themselves.
fn a_biff_string(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(text.chars().count() as u16).to_le_bytes());
    bytes.push(0x00);
    for character in text.chars() {
        bytes.push(character as u8);
    }
    bytes
}

/// The **shared string table** of the workbook.
fn a_sst(strings: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(strings.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(strings.len() as u32).to_le_bytes());
    for text in strings {
        bytes.extend_from_slice(&a_biff_string(text));
    }
    bytes
}

/// The **head** of a cell record: its row, its column and its format.
fn a_cell_head(row: u16, column: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&row.to_le_bytes());
    bytes.extend_from_slice(&column.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

/// The **stream** of a legacy workbook: the globals of it and one sheet
/// with a cell of every kind.
fn a_legacy_stream() -> Vec<u8> {
    let mut bytes = Vec::new();
    // The **globals** of the workbook.
    bytes.extend(record(0x0809, &[0x05, 0x00, 0x00, 0x06]));
    let mut boundsheet = vec![0u8; 6];
    boundsheet.extend_from_slice(&a_biff_string("Sheet1"));
    bytes.extend(record(0x0085, &boundsheet));
    bytes.extend(record(0x00FC, &a_sst(&["kept"])));
    bytes.extend(record(0x0022, &[0x00, 0x00]));
    bytes.extend(record(0x000A, &[]));
    // The **sheet**.
    bytes.extend(record(0x0809, &[0x10, 0x00, 0x00, 0x06]));
    // A **number**.
    let mut number = a_cell_head(0, 0);
    number.extend_from_slice(&3.5f64.to_le_bytes());
    bytes.extend(record(0x0203, &number));
    // A **string** of the shared table.
    let mut label = a_cell_head(0, 1);
    label.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend(record(0x00FD, &label));
    // A **number in the RK way**: the whole number seven.
    let mut rk = a_cell_head(1, 0);
    rk.extend_from_slice(&((7u32) << 2 | 0x02).to_le_bytes());
    bytes.extend(record(0x027E, &rk));
    // A **boolean**.
    let mut boolean = a_cell_head(1, 1);
    boolean.push(1);
    boolean.push(0);
    bytes.extend(record(0x0205, &boolean));
    // An **error**.
    let mut error = a_cell_head(1, 2);
    error.push(0x07);
    error.push(1);
    bytes.extend(record(0x0205, &error));
    // A **formula** with a number it kept.
    let mut formula = a_cell_head(2, 0);
    formula.extend_from_slice(&42.0f64.to_le_bytes());
    formula.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend(record(0x0006, &formula));
    // A **formula** with a string it kept.
    let mut formula = a_cell_head(2, 1);
    formula.extend_from_slice(&[0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    formula.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend(record(0x0006, &formula));
    bytes.extend(record(0x0207, &a_biff_string("kept")));
    bytes.extend(record(0x000A, &[]));
    bytes
}

/// A **compound file** with one stream in it: the file the legacy
/// reader opens.
fn a_compound_file(name: &str, stream: &[u8]) -> Vec<u8> {
    let sector = 512usize;
    let mini = 64usize;
    // The **mini stream**: the stream of the file in the small sectors.
    let mut mini_stream = stream.to_vec();
    while !mini_stream.len().is_multiple_of(mini) {
        mini_stream.push(0);
    }
    let mini_sectors = mini_stream.len() / mini;
    // The header and the four sectors that follow it: the table of
    // allocation, the directory, the table of the small sectors and the
    // small sectors themselves.
    let mut bytes = vec![0u8; sector * 5];
    bytes[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
    bytes[24..26].copy_from_slice(&0x003Eu16.to_le_bytes());
    bytes[26..28].copy_from_slice(&0x0003u16.to_le_bytes());
    bytes[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
    bytes[30..32].copy_from_slice(&0x0009u16.to_le_bytes());
    bytes[32..34].copy_from_slice(&0x0006u16.to_le_bytes());
    bytes[44..48].copy_from_slice(&1u32.to_le_bytes());
    bytes[48..52].copy_from_slice(&1u32.to_le_bytes());
    bytes[56..60].copy_from_slice(&4096u32.to_le_bytes());
    bytes[60..64].copy_from_slice(&2u32.to_le_bytes());
    bytes[64..68].copy_from_slice(&1u32.to_le_bytes());
    bytes[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
    bytes[76..80].copy_from_slice(&0u32.to_le_bytes());
    // The **table of allocation**: the sectors of the file.
    for (index, value) in [0xFFFF_FFFDu32, 0xFFFF_FFFE, 0xFFFF_FFFE, 0xFFFF_FFFE].iter().enumerate() {
        let at = sector + index * 4;
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    // The **directory**: the root and the stream.
    let entry = |bytes: &mut Vec<u8>, at: usize, name: &str, kind: u8, start: u32, size: u64| {
        let mut wide: Vec<u8> = Vec::new();
        for character in name.chars() {
            wide.extend_from_slice(&(character as u16).to_le_bytes());
        }
        wide.extend_from_slice(&[0, 0]);
        bytes[at..at + wide.len()].copy_from_slice(&wide);
        bytes[at + 64..at + 66].copy_from_slice(&(wide.len() as u16).to_le_bytes());
        bytes[at + 66] = kind;
        bytes[at + 67] = 1;
        bytes[at + 68..at + 80].copy_from_slice(&[0xFF; 12]);
        bytes[at + 116..at + 120].copy_from_slice(&start.to_le_bytes());
        bytes[at + 120..at + 128].copy_from_slice(&size.to_le_bytes());
    };
    entry(&mut bytes, sector * 2, "Root Entry", 5, 3, mini_stream.len() as u64);
    entry(&mut bytes, sector * 2 + 128, name, 2, 0, stream.len() as u64);
    // The **table of the small sectors**.
    for index in 0..mini_sectors {
        let at = sector * 3 + index * 4;
        let next = if index + 1 == mini_sectors { 0xFFFF_FFFE } else { index as u32 + 1 };
        bytes[at..at + 4].copy_from_slice(&next.to_le_bytes());
    }
    // The **small sectors** themselves.
    let at = sector * 4;
    bytes[at..at + mini_stream.len()].copy_from_slice(&mini_stream);
    bytes
}

/// A **file** on disk with the bytes in it.
fn a_file(bytes: Vec<u8>, name: &str) -> String {
    let path = craftkit_scratch::file(name).expect("the scratch is made");
    std::fs::write(&path, bytes).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// **A legacy workbook is read, and its sheets hold their values.**
#[test]
fn a_legacy_workbook_is_read() {
    let mut session = session();
    let bytes = a_compound_file("Workbook", &a_legacy_stream());
    let path = a_file(bytes, "craftkit-v2-grid-legacy.xls");
    let outcome = session.execute("grid.import.xls", &json!({ "path": path })).expect("the workbook is read");
    assert_eq!(outcome.data["sheets"].as_u64(), Some(1), "one sheet is read: {outcome:?}");
    assert_eq!(outcome.data["cells"].as_u64(), Some(7), "and its cells: {outcome:?}");
    let workbook = outcome.data["id"].as_u64().expect("the workbook has an id");
    let sheet = session.document().node(workbook).expect("the workbook is there").children[0].id;
    let node = session.document().node(sheet).expect("the sheet is there");
    assert_eq!(node.name, "Sheet1", "the sheet is named as the file names it");
    let cells = node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["value"], json!(3.5), "the number is read");
    assert_eq!(cells["B1"]["value"], json!("kept"), "the string is read");
    assert_eq!(cells["A2"]["value"], json!(7.0), "the number of the RK way is read");
    assert_eq!(cells["B2"]["value"], json!(true), "the boolean is read");
    assert_eq!(cells["C2"]["value"], json!({ "error": "#DIV/0!" }), "the error is read");
    assert_eq!(cells["A3"]["value"], json!(42.0), "the result of the formula is read");
    assert_eq!(cells["B3"]["value"], json!("kept"), "and the string it kept");
}

/// **The cells of a legacy workbook are read within the tree's own
/// bounds.**
#[test]
fn the_cells_of_a_legacy_workbook_are_read_within_the_bounds() {
    // The reader reads the cells of a legacy workbook within
    // `MAX_XLS_CELLS` of them, and a file of more than
    // `MAX_XLS_BYTES` is not read at all.
    let mut session = session();
    let bytes = a_compound_file("Workbook", &a_legacy_stream());
    let path = a_file(bytes, "craftkit-v2-grid-legacy-bounds.xls");
    let outcome = session.execute("grid.import.xls", &json!({ "path": path })).expect("the workbook is read");
    let cells = outcome.data["cells"].as_u64().expect("the count of the cells is there");
    assert!(cells <= craftkit_plugin_grid::MAX_XLS_CELLS as u64, "{cells} cells are read within the bound");
}

/// **A file that is not a legacy workbook is refused by name.**
#[test]
fn a_file_that_is_not_a_legacy_workbook_is_refused() {
    let mut session = session();
    let path = a_file(b"not a workbook at all".to_vec(), "craftkit-v2-grid-not-legacy.xls");
    let failure =
        session.execute("grid.import.xls", &json!({ "path": path })).expect_err("the file is refused");
    let message = failure.to_string();
    assert!(message.contains("legacy workbook"), "the refusal says what the file is not: {message}");
}

/// **A legacy workbook of the older format is refused by name.**
#[test]
fn a_workbook_of_the_older_format_is_refused() {
    let mut session = session();
    let mut stream = Vec::new();
    stream.extend(record(0x0809, &[0x05, 0x00, 0x00, 0x05]));
    stream.extend(record(0x000A, &[]));
    let bytes = a_compound_file("Book", &stream);
    let path = a_file(bytes, "craftkit-v2-grid-legacy-95.xls");
    let failure =
        session.execute("grid.import.xls", &json!({ "path": path })).expect_err("the file is refused");
    let message = failure.to_string();
    assert!(message.contains("Excel 5.0"), "the refusal says what the file is: {message}");
}
