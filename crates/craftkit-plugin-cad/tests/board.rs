//! The **board**: a KiCad PCB file is read into the cad battery's board, the
//! board read back is the board that was in the file, and a file that is not
//! a board is refused by name.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The cad battery's **anchor**: the one name that keeps its commands
/// linked.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_cad::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the cad battery.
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

/// A scratch **file** holding the given text.
fn a_file(name: &str, content: &str) -> String {
    let path = craftkit_scratch::file(name).expect("the scratch is made");
    std::fs::write(&path, content).expect("the board file is written");
    path.to_string_lossy().to_string()
}

/// The **facts** of a node, as the evaluator says them.
fn facts_of(session: &Session, node: u64) -> Json {
    let plan = session.evaluate();
    plan.items.iter().find(|item| item.node == node).expect("the node is in the plan").value.clone()
}

/// A **board file**: a rectangular outline, two footprints with pads, a
/// track, a track arc, a via and a filled zone.
const BOARD: &str = r#"(kicad_pcb
  (version 20250101)
  (generator "pcbnew")
  (general (thickness 1.6))
  (layers
    (0 "F.Cu" signal)
    (31 "B.Cu" signal)
    (44 "Edge.Cuts" user)
  )
  (net 0 "")
  (net 1 "GND")
  (gr_line (start 0 0) (end 20 0) (layer "Edge.Cuts"))
  (gr_line (start 20 0) (end 20 10) (layer "Edge.Cuts"))
  (gr_line (start 20 10) (end 0 10) (layer "Edge.Cuts"))
  (gr_line (start 0 10) (end 0 0) (layer "Edge.Cuts"))
  (footprint "Device:R_0603" (layer "F.Cu") (at 5 5 90)
    (property "Reference" "R7")
    (property "Value" "10k")
    (pad "1" smd roundrect (at -1 0 90) (size 1.2 1.4) (layers "F.Cu" "F.Paste" "F.Mask"))
    (pad "2" thru_hole circle (at 1 0 90) (size 1.6 1.6) (drill 0.8) (layers "*.Cu" "*.Mask"))
  )
  (segment (start 5 5) (end 10 5) (width 0.25) (layer "F.Cu") (net 1))
  (arc (start 10 5) (mid 11 6) (end 10 7) (width 0.25) (layer "B.Cu") (net 1))
  (via (at 10 5) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (net 1))
  (zone (net 1) (layer "F.Cu")
    (filled_polygon (layer "F.Cu") (pts (xy 1 1) (xy 3 1) (xy 3 3) (xy 1 3))))
)"#;

/// **A board** is read into the cad battery's board: its thickness, layers,
/// nets, closed outline, footprints with their pads, tracks, vias and zones
/// are the ones the file held, the counts and the bounds are derived, and a
/// second read of the same bytes is the same board.
#[test]
fn a_board_is_read_into_the_cad_battery_and_reads_back_as_itself() {
    let mut session = session();
    let path = a_file("board.kicad_pcb", BOARD);
    let outcome =
        session.execute("cad.board.import", &json!({ "path": path })).expect("the board is imported");
    let id = outcome.data["id"].as_u64().expect("the board has an id");
    assert_eq!(outcome.data["name"], json!("board"), "the board is named for the file's stem");
    assert_eq!(outcome.data["thickness"], json!(1.6), "the answer says the thickness");
    assert_eq!(outcome.data["outlines"], json!(1), "the answer counts the outline");
    assert_eq!(outcome.data["footprints"], json!(1), "and the footprints");
    assert_eq!(outcome.data["pads"], json!(2), "and the pads");
    assert_eq!(outcome.data["tracks"], json!(2), "and the tracks");
    assert_eq!(outcome.data["vias"], json!(1), "and the vias");
    assert_eq!(outcome.data["zones"], json!(1), "and the zones");
    assert_eq!(outcome.data["warnings"], json!([]), "the file reads without a warning");

    let node = session.document().node(id).expect("the board is there");
    assert_eq!(node.kind, "cad.board", "the board is the cad battery's own");
    assert_eq!(node.name, "board", "named what it was called");
    assert_eq!(session.document().parent_of(id), Some(None), "the board is at the top level");

    let facts = facts_of(&session, id);
    assert_eq!(facts["name"], json!("board"), "the facts name the board");
    assert_eq!(facts["frame"], json!("kicad"), "in the file's own frame");
    assert_eq!(facts["thickness"], json!(1.6), "with its thickness");
    assert_eq!(
        facts["layers"],
        json!([
            { "id": 0, "name": "F.Cu", "kind": "signal" },
            { "id": 31, "name": "B.Cu", "kind": "signal" },
            { "id": 44, "name": "Edge.Cuts", "kind": "user" },
        ]),
        "the layer table is the file's"
    );
    assert_eq!(
        facts["nets"],
        json!([{ "id": 0, "name": "" }, { "id": 1, "name": "GND" }]),
        "and the nets are the file's"
    );
    assert_eq!(
        facts["outlines"],
        json!([[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]]]),
        "the four Edge.Cuts lines close into one outline"
    );
    assert_eq!(
        facts["bounds"],
        json!({ "min": [0.0, 0.0], "max": [20.0, 10.0] }),
        "the bounds are derived from the outline"
    );

    let footprint = &facts["footprints"][0];
    assert_eq!(footprint["name"], json!("Device:R_0603"), "the footprint is the file's");
    assert_eq!(footprint["reference"], json!("R7"), "with its reference");
    assert_eq!(footprint["value"], json!("10k"), "and its value");
    assert_eq!(footprint["layer"], json!("F.Cu"), "on its layer");
    assert_eq!(footprint["at"], json!({ "x": 5.0, "y": 5.0, "rot": 90.0 }), "at its place");
    let pads = footprint["pads"].as_array().expect("the footprint holds its pads");
    assert_eq!(pads.len(), 2, "two pads");
    assert_eq!(pads[0]["number"], json!("1"), "the first pad");
    assert_eq!(pads[0]["kind"], json!("smd"), "is an SMD pad");
    assert_eq!(pads[0]["shape"], json!("roundrect"), "roundrect");
    assert_eq!(pads[0]["at"], json!({ "x": -1.0, "y": 0.0, "rot": 90.0 }), "at its place");
    assert_eq!(pads[0]["size"], json!({ "w": 1.2, "h": 1.4 }), "with its size");
    assert_eq!(pads[0]["layers"], json!(["F.Cu", "F.Paste", "F.Mask"]), "on its copper and mask");
    assert_eq!(pads[0]["drill"], Json::Null, "and no drill");
    assert_eq!(pads[1]["number"], json!("2"), "the second pad");
    assert_eq!(pads[1]["kind"], json!("thru_hole"), "is a through-hole pad");
    assert_eq!(pads[1]["drill"], json!({ "w": 0.8, "h": 0.8 }), "with its drill");

    let tracks = facts["tracks"].as_array().expect("the board holds its tracks");
    assert_eq!(tracks.len(), 2, "a segment and an arc");
    assert_eq!(tracks[0]["layer"], json!("F.Cu"), "the segment is on the front copper");
    assert_eq!(tracks[0]["points"], json!([[5.0, 5.0], [10.0, 5.0]]), "between its ends");
    assert_eq!(tracks[0]["width"], json!(0.25), "with its width");
    assert_eq!(tracks[0]["net"], json!(1), "on its net");
    assert_eq!(tracks[1]["layer"], json!("B.Cu"), "the arc is on the back copper");
    let arc = tracks[1]["points"].as_array().expect("the arc is a polyline");
    assert!(arc.len() > 2, "the arc is drawn as a polyline: {arc:?}");
    assert_eq!(arc[0], json!([10.0, 5.0]), "the arc starts where the file says");
    assert_eq!(arc.last(), Some(&json!([10.0, 7.0])), "and ends where the file says");
    assert_eq!(tracks[1]["width"], json!(0.25), "with its width");

    assert_eq!(
        facts["vias"],
        json!([{
            "at": [10.0, 5.0],
            "size": 0.6,
            "drill": 0.3,
            "layers": ["F.Cu", "B.Cu"],
            "net": 1,
        }]),
        "the via is the file's"
    );
    assert_eq!(
        facts["zones"],
        json!([{
            "layer": "F.Cu",
            "net": 1,
            "points": [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]],
        }]),
        "the zone's filled polygon is the file's"
    );
    assert_eq!(
        facts["counts"],
        json!({ "outlines": 1, "footprints": 1, "pads": 2, "tracks": 2, "vias": 1, "zones": 1 }),
        "the counts are derived"
    );
    assert_eq!(facts["warnings"], json!([]), "and the board read without a warning");

    // The board that is read back is the board that was in the file: reading
    // the same bytes again gives the same facts.
    let again = session
        .execute("cad.board.import", &json!({ "path": path, "name": "again" }))
        .expect("the board is imported again");
    let again_id = again.data["id"].as_u64().expect("the second board has an id");
    let mut again_facts = facts_of(&session, again_id);
    assert_eq!(again.data["name"], json!("again"), "the name given is the name it takes");
    let mut first = facts;
    first["name"] = json!("same");
    again_facts["name"] = json!("same");
    assert_eq!(first, again_facts, "the board reads back as the board that was in the file");
}

/// **Refusals**: a file that is not a board, a board that is malformed, a
/// board whose numbers are out of range and a second board of the same name
/// are refused by name with nothing written; a closed rectangular outline is
/// read and an open contour is dropped with a warning.
#[test]
fn a_file_that_is_not_a_board_is_refused() {
    let mut session = session();
    let refused = |session: &mut Session, params: Json, needle: &str| {
        let error = session.execute("cad.board.import", &params).expect_err("the import is refused");
        let text = error.to_string();
        assert!(text.contains(needle), "the refusal names `{needle}`: {text}");
    };

    // A file that is not a board, and a file that is not an s-expression.
    let notes = a_file("notes.txt", "this is not a board");
    refused(&mut session, json!({ "path": notes }), "not a KiCad board file");
    let other = a_file("other.kicad_pcb", "(foo (bar 1))");
    refused(&mut session, json!({ "path": other }), "not a KiCad board file");
    let unclosed = a_file("unclosed.kicad_pcb", "(kicad_pcb (version 20250101)");
    refused(&mut session, json!({ "path": unclosed }), "ends in the middle of a list");
    let trailing = a_file("trailing.kicad_pcb", "(kicad_pcb) (extra)");
    refused(&mut session, json!({ "path": trailing }), "trailing");
    let bracket = a_file("bracket.kicad_pcb", "kicad_pcb )");
    refused(&mut session, json!({ "path": bracket }), "not a KiCad board file");
    let nested = format!("{}x{}", "(kicad_pcb ".repeat(80), ")".repeat(80));
    let deep = a_file("deep.kicad_pcb", &nested);
    refused(&mut session, json!({ "path": deep }), "nests");

    // A board whose numbers or items are malformed is refused by name.
    let thick = a_file("thick.kicad_pcb", "(kicad_pcb (general (thickness 0)))");
    refused(&mut session, json!({ "path": thick }), "thickness of the board");
    let huge = a_file("huge.kicad_pcb", "(kicad_pcb (general (thickness 100000)))");
    refused(&mut session, json!({ "path": huge }), "thickness of the board");
    let nowhere = a_file("nowhere.kicad_pcb", r#"(kicad_pcb (footprint "Device:R" (layer "F.Cu")))"#);
    refused(&mut session, json!({ "path": nowhere }), "has no position");
    let zero_pad = a_file(
        "zeropad.kicad_pcb",
        r#"(kicad_pcb (footprint "Device:R" (layer "F.Cu") (at 0 0)
            (pad "1" smd rect (at 0 0) (size 0 1))))"#,
    );
    refused(&mut session, json!({ "path": zero_pad }), "not above zero");
    let nan_track = a_file(
        "nantrack.kicad_pcb",
        r#"(kicad_pcb (segment (start 0 nan) (end 1 1) (width 0.25) (layer "F.Cu") (net 1)))"#,
    );
    refused(&mut session, json!({ "path": nan_track }), "out of range");
    let no_layer =
        a_file("nolayer.kicad_pcb", r#"(kicad_pcb (segment (start 0 0) (end 1 1) (width 0.25) (net 1)))"#);
    refused(&mut session, json!({ "path": no_layer }), "has no layer");
    let bad_net = a_file("badnet.kicad_pcb", "(kicad_pcb (net 1.5 \"GND\"))");
    refused(&mut session, json!({ "path": bad_net }), "not a whole number");

    // A path that is not given or cannot be read is refused.
    refused(&mut session, json!({ "path": "  " }), "needs a file");
    refused(&mut session, json!({ "path": "/no/such/board.kicad_pcb" }), "could not be read");

    // Nothing was written by any refusal.
    assert!(session.document().nodes.is_empty(), "a refused import writes no node");

    // A closed rectangular outline is read as a rectangle.
    let rect =
        a_file("rect.kicad_pcb", r#"(kicad_pcb (gr_rect (start 0 0) (end 20 10) (layer "Edge.Cuts")))"#);
    let outcome =
        session.execute("cad.board.import", &json!({ "path": rect })).expect("the rectangle imports");
    let id = outcome.data["id"].as_u64().expect("the board has an id");
    let facts = facts_of(&session, id);
    assert_eq!(
        facts["outlines"],
        json!([[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]]]),
        "a gr_rect is a closed outline"
    );
    assert_eq!(facts["bounds"], json!({ "min": [0.0, 0.0], "max": [20.0, 10.0] }), "and its bounds");

    // A second board of the same name is refused.
    refused(&mut session, json!({ "path": rect, "name": "rect" }), "already has a board named `rect`");

    // An open contour is dropped with a warning, and the board is kept.
    let open = a_file(
        "open.kicad_pcb",
        r#"(kicad_pcb
          (gr_line (start 0 0) (end 10 0) (layer "Edge.Cuts"))
          (gr_line (start 10 0) (end 10 10) (layer "Edge.Cuts")))"#,
    );
    let outcome = session.execute("cad.board.import", &json!({ "path": open })).expect("the board imports");
    let open_id = outcome.data["id"].as_u64().expect("the board has an id");
    let facts = facts_of(&session, open_id);
    assert_eq!(facts["outlines"], json!([]), "an open contour is not an outline");
    assert_eq!(
        facts["warnings"],
        json!(["an open Edge.Cuts contour was dropped"]),
        "and the reader says it dropped it"
    );
    assert_eq!(facts["bounds"], Json::Null, "with no outline and nothing placed there are no bounds");
}
