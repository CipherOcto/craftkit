//! The **snapshot** and the **patch**: the state a consumer diffs against,
//! and what changed since.
//!
//! What is proved here: a snapshot carries the version the document stood
//! at; the version advances when the document changes and not when it does
//! not; a patch names the typed change and applies to the snapshot the
//! session last gave; a snapshot the session did not last give is refused by
//! name; and the two commands carry the snapshot and the patch with the same
//! shape.

#![forbid(unsafe_code)]

use std::sync::Arc;

use craftkit_sdk::command::{CommandRun, CommandSpec};
use craftkit_sdk::contribution::Registry;
use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Change, EngineError, Outcome, Session};

/// A session over the kit's commands, and a `test.nest` command that puts a
/// child under a node.
///
/// The kit has no command that adds a node under another one, and a patch
/// has to say which parent a node is under: the test's own command makes
/// the tree it needs.
fn a_session() -> Session {
    let mut commands: Registry<CommandSpec> =
        Registry::from_inventory().expect("the kit's commands are collected");
    commands
        .register(CommandSpec {
            id: "test.nest",
            label: "Nest",
            area: "test",
            capability: "command",
            layer: "core",
            icon: "plus",
            doc: "Add a group with a child under it.",
            shortcut: None,
            menu: &["test"],
            params: &[],
            mutates: true,
            example: false,
            undoable: true,
            journal: true,
            enabled: craftkit_sdk::always,
            run: CommandRun::Dynamic(Arc::new(|session, _params| {
                let parent = session.document_mut()?.add_node("group", "test.group", None);
                let child = session.document_mut()?.add_node_under(Some(parent), "child", "test.child", None);
                Ok(Outcome::changed(format!("nested {child} under {parent}"))
                    .with_data(json!({ "parent": parent, "child": child })))
            })),
        })
        .expect("the command is registered");
    commands
        .register(CommandSpec {
            id: "test.edit",
            label: "Edit",
            area: "test",
            capability: "command",
            layer: "core",
            icon: "minus",
            doc: "Take a child to the top level, drop the relations and assets, and drop a named node.",
            shortcut: None,
            menu: &["test"],
            params: &[],
            mutates: true,
            example: false,
            undoable: true,
            journal: true,
            enabled: craftkit_sdk::always,
            run: CommandRun::Dynamic(Arc::new(|session, _params| {
                let child = session
                    .document()
                    .nodes()
                    .find_map(|node| node.children.first().map(|child| child.id))
                    .ok_or_else(|| EngineError::Failed {
                        id: "test.edit".to_string(),
                        message: "there is no child to take out".to_string(),
                    })?;
                let gone = session
                    .document()
                    .nodes()
                    .find(|node| node.name == "gone")
                    .map(|node| node.id)
                    .ok_or_else(|| EngineError::Failed {
                        id: "test.edit".to_string(),
                        message: "there is no node named `gone`".to_string(),
                    })?;
                session.document_mut()?.move_node_under(child, None);
                session.document_mut()?.remove_relations(|_| true);
                session.document_mut()?.remove_assets(|_| true);
                session.document_mut()?.remove_node(gone);
                Ok(Outcome::changed(format!("moved {child} and dropped {gone}")))
            })),
        })
        .expect("the command is registered");
    Session::new(commands, Registry::new())
}

/// A snapshot carries the version the document stood at, and the document.
#[test]
fn a_snapshot_carries_the_version_and_the_document() {
    let mut session = a_session();
    let before = session.snapshot();
    assert_eq!(before.version(), 0, "the document has not changed yet");
    assert!(before.document().nodes.is_empty(), "and it is empty");

    session.execute("core.layer.add", &json!({ "name": "layer" })).expect("the layer is added");
    let after = session.snapshot();
    assert!(after.version() > before.version(), "the version advanced with the change");
    assert_eq!(after.document().nodes.len(), 1, "the snapshot holds the document it was taken of");
    assert_eq!(after.to_json()["version"], json!(after.version()), "and says its version");
    assert!(after.to_json()["document"].is_object(), "beside the document");
}

/// A command that changes nothing does not move the version.
#[test]
fn a_command_that_changes_nothing_leaves_the_version_alone() {
    let mut session = a_session();
    let before = session.revision();
    session.execute("doc.assets", &json!({})).expect("the query runs");
    session.execute("session.memory", &json!({})).expect("the query runs");
    assert_eq!(session.revision(), before, "the version is the document's, not the log's");
}

/// A patch names every kind of change the typed document can have.
#[test]
fn a_patch_names_every_kind_of_change() {
    let mut session = a_session();
    let first = session.execute("core.layer.add", &json!({ "name": "first" })).expect("the layer is added");
    let id = first.data["id"].as_u64().expect("the layer has an id");
    let snapshot = session.snapshot();
    let second = session.execute("core.layer.add", &json!({ "name": "second" })).expect("the layer is added");
    let other = second.data["id"].as_u64().expect("the layer has an id");
    session.execute("node.name.set", &json!({ "node": id, "name": "renamed" })).expect("the node is renamed");
    session
        .execute("doc.asset.add", &json!({ "path": "sound.wav", "kind": "audio" }))
        .expect("the asset is added");
    session
        .execute("relation.add", &json!({ "from": id, "to": other, "kind": "test.edge" }))
        .expect("the relation is added");
    let nested = session.execute("test.nest", &json!({})).expect("the group is added");
    let parent = nested.data["parent"].as_u64().expect("the group has an id");

    let patch = session.patch(&snapshot).expect("the patch applies to the snapshot");
    assert_eq!(patch.from, snapshot.version(), "the patch names its base");
    assert_eq!(patch.to, session.revision(), "and the version now");
    assert!(!patch.is_empty(), "and it says something");

    assert!(patch.changes.iter().any(|change| matches!(
        change,
        Change::NodeAdded { id: found, parent: None, index: 1, node } if *found == other && node["name"] == json!("second")
    )), "the second node is an addition at the top level: {:?}", patch.changes);
    assert!(
        patch.changes.iter().any(|change| matches!(
            change,
            Change::NodeAdded { parent: Some(found), index: 0, node, .. }
                if *found == parent && node["name"] == json!("child")
        )),
        "the child is an addition under its parent: {:?}",
        patch.changes
    );
    assert!(patch.changes.iter().any(|change| matches!(
        change,
        Change::NodeChanged { id: found, field: "name", value } if *found == id && *value == json!("renamed")
    )), "the rename is a change of the name field: {:?}", patch.changes);
    assert!(
        patch.changes.iter().any(|change| matches!(
            change,
            Change::RelationAdded { relation } if relation["kind"] == json!("test.edge")
        )),
        "the edge is an added relation: {:?}",
        patch.changes
    );
    assert!(
        patch.changes.iter().any(|change| matches!(
            change,
            Change::AssetAdded { asset } if asset["path"] == json!("sound.wav")
        )),
        "the asset is an added asset: {:?}",
        patch.changes
    );

    let json = patch.to_json();
    assert_eq!(json["from"], json!(patch.from));
    assert_eq!(json["to"], json!(patch.to));
    let changes = json["changes"].as_array().expect("a list of changes");
    assert!(changes.iter().any(|change| change["kind"] == json!("node.added")), "{changes:?}");
    assert!(changes.iter().any(|change| change["kind"] == json!("node.changed")), "{changes:?}");
}

/// A patch names a moved node and a removed node, relation and asset.
#[test]
fn a_patch_names_a_move_and_a_removal() {
    let mut session = a_session();
    session.execute("core.layer.add", &json!({ "name": "one" })).expect("the layer is added");
    session.execute("core.layer.add", &json!({ "name": "two" })).expect("the layer is added");
    session.execute("core.layer.add", &json!({ "name": "gone" })).expect("the layer is added");
    session.execute("test.nest", &json!({})).expect("the group is added");
    session
        .execute("doc.asset.add", &json!({ "path": "sound.wav", "kind": "audio" }))
        .expect("the asset is added");
    session
        .execute("relation.add", &json!({ "from": 1, "to": 2, "kind": "test.edge" }))
        .expect("the relation is added");
    let snapshot = session.snapshot();
    session.execute("test.edit", &json!({})).expect("the edit runs");

    let patch = session.patch(&snapshot).expect("the patch applies to the snapshot");
    assert!(
        patch
            .changes
            .iter()
            .any(|change| matches!(change, Change::NodeMoved { id: 5, from: Some(4), to: None, index: 3 })),
        "the child moved to the end of the top level: {:?}",
        patch.changes
    );
    assert!(
        patch
            .changes
            .iter()
            .any(|change| matches!(change, Change::NodeMoved { id: 4, from: None, to: None, index: 2 })),
        "the group took the removed node's place: {:?}",
        patch.changes
    );
    assert!(
        patch.changes.iter().any(|change| matches!(change, Change::NodeRemoved { id: 3 })),
        "the node named `gone` is removed: {:?}",
        patch.changes
    );
    assert!(patch.changes.iter().any(|change| matches!(change, Change::RelationRemoved { relation } if relation["kind"] == json!("test.edge"))),
        "the relation is removed: {:?}", patch.changes);
    assert!(
        patch.changes.iter().any(
            |change| matches!(change, Change::AssetRemoved { asset } if asset["path"] == json!("sound.wav"))
        ),
        "the asset is removed: {:?}",
        patch.changes
    );
}

/// A patch from a snapshot the session did not last give is refused by name.
#[test]
fn a_patch_from_a_snapshot_the_session_did_not_last_give_is_refused() {
    let mut session = a_session();
    let first = session.snapshot();
    session.execute("core.layer.add", &json!({ "name": "layer" })).expect("the layer is added");
    let second = session.snapshot();
    assert!(second.version() > first.version(), "the second snapshot is a later version");

    let error = session.patch(&first).expect_err("the older snapshot is not the last given");
    assert!(error.to_string().contains("last gave"), "{error}");
    assert!(error.to_string().contains(&first.version().to_string()), "{error}");
    assert!(
        session.patch(&second).expect("the last snapshot is the base").is_empty(),
        "the document is the last snapshot, so the patch says nothing"
    );
}

/// A patch from a session that has given no snapshot is refused by name.
#[test]
fn a_patch_from_a_session_that_gave_no_snapshot_is_refused() {
    let session = a_session();
    let other = a_session().snapshot();
    let error = session.patch(&other).expect_err("this session has given no snapshot");
    assert!(error.to_string().contains("no snapshot"), "{error}");
    assert_eq!(session.patch_at(0).err().map(|error| error.to_string()), Some(error.to_string()));
}

/// An undo is a change of version, and the patch from before the change is
/// empty when the document came back to the snapshot.
#[test]
fn an_undo_is_a_change_and_its_patch_is_empty() {
    let mut session = a_session();
    let before = session.snapshot();
    session.execute("core.layer.add", &json!({ "name": "layer" })).expect("the layer is added");
    session.execute("doc.undo", &json!({})).expect("the layer is undone");
    let patch = session.patch(&before).expect("the snapshot is the last given");
    assert!(patch.to > patch.from, "the undo moved the version");
    assert!(patch.is_empty(), "the document is the snapshot again: {:?}", patch.changes);
}

/// The two commands carry the snapshot and the patch, and a version the
/// session did not give is refused.
#[test]
fn the_commands_carry_the_snapshot_and_the_patch() {
    let mut session = a_session();
    let answer = session.execute("session.snapshot", &json!({})).expect("the snapshot is taken");
    assert!(!answer.changed, "a snapshot changes nothing");
    let version = answer.data["version"].as_u64().expect("the snapshot has a version");
    assert_eq!(answer.data["document"]["name"], json!("untitled"), "and the document");

    session.execute("core.layer.add", &json!({ "name": "layer" })).expect("the layer is added");
    let patch =
        session.execute("session.patch", &json!({ "version": version })).expect("the patch is emitted");
    assert!(!patch.changed, "a patch changes nothing");
    assert_eq!(patch.data["from"], json!(version), "the patch names its base");
    assert_eq!(patch.data["to"], json!(session.revision()), "and the version now");
    let changes = patch.data["changes"].as_array().expect("a list of changes");
    assert!(
        changes.iter().any(|change| change["kind"] == json!("node.added")),
        "the layer is an addition: {changes:?}"
    );

    let wrong = version + 1000;
    let error = session
        .execute("session.patch", &json!({ "version": wrong }))
        .expect_err("a version the session did not give is refused");
    assert!(error.to_string().contains("last gave"), "{error}");
    let error = session
        .execute("session.patch", &json!({ "version": "one" }))
        .expect_err("a version is a whole number");
    assert!(matches!(error, EngineError::Param { .. }), "{error:?}");
}
