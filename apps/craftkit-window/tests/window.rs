//! The **window**: thin, and it says so.
//!
//! A front end reads the engine's state and acts through the registry.
//! These tests are about the window doing exactly that: the commands it
//! shows are the registry's, the document it shows is the document,
//! and the only way it changes anything is the session's one way in.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{CommandSpec, Outcome};
use craftkit_window::Window;

/// A window over the kit.
fn window() -> Window {
    Window::new().expect("the ecosystem is built")
}

/// The window shows **every command that was linked in**.
///
/// It has no list of its own: the commands it shows are the registry's,
/// and a command that is added to the registry appears without the
/// window being told.
#[test]
fn the_window_shows_every_command() {
    let window = window();
    let commands = window.commands();
    assert!(!commands.is_empty(), "there are commands");
    let ids: Vec<&str> = commands.iter().map(|command| command.id).collect();
    assert!(ids.contains(&"node.add"), "the core's own command is there: {ids:?}");
    assert!(ids.contains(&"hello.greet"), "and a plugin's: {ids:?}");
    // The commands are in order, so the window draws them the same way
    // every time.
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "the commands are in order");
}

/// The window runs a command **through the registry**.
///
/// The document changes, and the only way it changed is the session's
/// one way in.
#[test]
fn the_window_runs_a_command_through_the_registry() {
    let mut window = window();
    assert!(window.open("node.add"), "the command opens");
    assert!(window.set("name", json!("a shape")), "the name is set");
    assert!(window.set("kind", json!("geometry.rect")), "and the kind");
    let outcome = window.run().expect("the command runs");
    assert!(outcome.message.contains("a shape"), "{}", outcome.message);

    let tree = window.tree();
    assert_eq!(tree.len(), 1, "the document has a node: {tree:?}");
    assert_eq!(tree[0].name, "a shape");
    assert_eq!(tree[0].kind, "geometry.rect");
    assert_eq!(window.log().len(), 1, "and the window said so");
}

/// The window shows the **plan**: what the document means.
///
/// It is read from the **command** — `doc.plan` — and it is read again
/// every time it is asked for: a window that kept it would show a
/// document that is not there any more.
#[test]
fn the_window_shows_the_plan() {
    let mut window = window();
    window.open("node.add");
    window.set("name", json!("a shape"));
    window.set("kind", json!("geometry.rect"));
    window.run().expect("the command runs");

    let plan = window.plan();
    let about = plan.iter().find(|line| line.contains("geometry.rect"));
    assert!(about.is_some(), "the plan says what the node means: {plan:?}");

    // The plan is read again, and it is the same: the window keeps
    // nothing.
    assert_eq!(window.plan(), plan, "the plan is read again");
}

/// The plan is the **command's** work, and the window asks for it.
///
/// The door and the window must say the same thing about the same
/// document, and they do it the same way: through the registry.
#[test]
fn the_plan_is_the_commands_work() {
    let mut window = window();
    window.open("node.add");
    window.set("name", json!("a shape"));
    window.set("kind", json!("geometry.rect"));
    window.run().expect("the command runs");

    let outcome = window.session().execute("doc.plan", &json!({})).expect("the plan is made");
    let items = outcome.data.get("items").and_then(|items| items.as_array()).expect("the items");
    let from_the_command = items
        .iter()
        .map(|item| {
            let node = item.get("node").and_then(|node| node.as_u64()).unwrap_or_default();
            let kind = item.get("kind").and_then(|kind| kind.as_str()).unwrap_or("?");
            let value = item.get("value").map(|value| value.to_string()).unwrap_or_default();
            format!("{node}  {kind}  {value}")
        })
        .collect::<Vec<String>>();
    assert_eq!(window.plan(), from_the_command, "the window asks the command");
}

/// A command that is **not there** opens nothing.
#[test]
fn a_command_that_is_not_there_opens_nothing() {
    let mut window = window();
    assert!(!window.open("nothing.here"), "there is no such command");
    assert!(window.form().is_none(), "and no form was opened");
    assert!(window.run().is_err(), "and there is nothing to run");
}

/// A command that **refuses** says so, and the window says it too.
#[test]
fn a_command_that_refuses_says_so() {
    let mut window = window();
    // Grouping wants two nodes, and the document has none.
    assert!(window.open("node.group"), "the command opens");
    let error = window.run().expect_err("there is nothing to group");
    assert!(
        window.log().iter().any(|line| line.contains("refused")),
        "the window said so: {:?}",
        window.log()
    );
    assert!(error.to_string().contains("group"), "{error}");
}

/// The window **draws** the document, through the kinds.
///
/// Every node is offered to the kind that says what it is, and the
/// camera is the session's — so the picture is seen through the same
/// controls every other front end uses.
#[test]
fn the_window_draws_the_document_through_the_kinds() {
    let mut window = window();
    // A rectangle with a colour of its own: the shapes plugin's own
    // rectangle is white, and a white rectangle on a white picture is
    // a rectangle nobody sees.
    window.open("vector.rectangle");
    window.set("x", json!(-5.0));
    window.set("y", json!(-5.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.set("fill", json!("#3366cc"));
    window.run().expect("the command runs");

    let picture = window.picture(64, 64).expect("the document is drawn");
    assert_eq!(picture.width, 64, "the picture is the size it was asked for");
    assert_eq!(picture.height, 64);
    assert_eq!(picture.pixels.len(), 64 * 64 * 4, "four bytes a pixel");

    // The shape is **in** the picture: some pixel carries the colour it
    // was given.
    let painted = picture.pixels.chunks(4).any(|pixel| pixel[2] > 200 && pixel[0] < 100);
    assert!(painted, "the shape was drawn in its own colour");
}

/// The window **picks** the node under the pointer.
///
/// Every node is offered to the kind that says what it is, so the hit
/// is the kind's own — and the deepest hit wins.
#[test]
fn the_window_picks_the_node_under_the_pointer() {
    let mut window = window();
    window.open("node.add");
    window.set("name", json!("a shape"));
    window.set("kind", json!("geometry.rect"));
    window.set("rect", json!({ "x": 0.0, "y": 0.0, "w": 10.0, "h": 10.0 }));
    window.run().expect("the command runs");

    let inside = window.pick(craftkit_sdk::Point::new(5.0, 5.0));
    assert_eq!(inside, Some(1), "the shape is under the pointer");
    let outside = window.pick(craftkit_sdk::Point::new(500.0, 500.0));
    assert_eq!(outside, None, "and nothing is under that");
}

/// A click **selects** through the registry.
///
/// The selection is the session's state, and the command that sets it is
/// in the registry like every other.
#[test]
fn a_click_selects_through_the_registry() {
    let mut window = window();
    window.open("node.add");
    window.set("name", json!("a shape"));
    window.set("kind", json!("geometry.rect"));
    window.set("rect", json!({ "x": 0.0, "y": 0.0, "w": 10.0, "h": 10.0 }));
    window.run().expect("the command runs");

    window.select_node(1).expect("the selection runs");
    assert_eq!(window.session().selected_ids(), vec![1], "the node is selected");
}

/// The **camera** is the session's, and it has its own caps.
///
/// The wheel can send anything, and a camera that refuses to move feels
/// broken: so a zoom outside the caps is clamped, not refused.
#[test]
fn the_camera_is_the_sessions_and_it_clamps() {
    let mut window = window();
    window.zoom_by(2.0);
    assert_eq!(window.session().camera().zoom(), 2.0, "the zoom moved");

    window.pan(3.0, -4.0);
    let offset = window.session().camera().offset();
    assert_eq!(offset.x, 3.0, "the camera moved across");
    assert_eq!(offset.y, -4.0, "and down");

    window.zoom_by(1_000_000.0);
    assert_eq!(window.session().camera().zoom(), craftkit_sdk::Camera::MAX_ZOOM, "and it is capped");
}

/// A node **moves**, through the registry.
///
/// The node keeps its size: a move is a move, and a command that
/// changed the size as well would be two commands wearing one name.
#[test]
fn a_node_moves_through_the_registry() {
    let mut window = window();
    window.open("node.add");
    window.set("name", json!("a shape"));
    window.set("kind", json!("geometry.rect"));
    window.set("rect", json!({ "x": 0.0, "y": 0.0, "w": 10.0, "h": 10.0 }));
    window.run().expect("the command runs");

    window.move_node(1, 20.0, 30.0).expect("the move runs");
    let session = window.session();
    let node = session.document().node(1).expect("the node is there");
    let rect = node.rect.expect("the node has a place");
    assert_eq!(rect.x, 20.0, "the node moved across");
    assert_eq!(rect.y, 30.0, "and up");
    assert_eq!(rect.w, 10.0, "and it kept its size");
    assert_eq!(rect.h, 10.0);
}

/// The wheel zooms **about the pointer**.
///
/// The thing under the pointer stays under the pointer: a camera that
/// zooms about the middle of the screen slides the world out from under
/// the hand.
#[test]
fn the_wheel_zooms_about_the_pointer() {
    let mut window = window();
    window.pan(10.0, 10.0);
    let pointer = craftkit_sdk::Point::new(40.0, 20.0);
    let camera = *window.session().camera();
    let before = camera.to_world(pointer);

    window.zoom_at(2.0, pointer);

    let camera = *window.session().camera();
    assert_eq!(camera.zoom(), 2.0, "the zoom happened");
    let after = camera.to_world(pointer);
    assert!((after.x - before.x).abs() < 1e-9, "the world under the pointer did not move across");
    assert!((after.y - before.y).abs() < 1e-9, "and it did not move up");
}

/// The **handle** that resizes a node is the kit's own.
///
/// Every front end that resizes a node puts its handle in the same
/// corner, and the window finds it through the kit's rectangle and not
/// through a rule of its own.
#[test]
fn the_handle_is_the_kits_own() {
    let mut window = window();
    window.open("geometry.rectangle");
    window.set("x", json!(0.0));
    window.set("y", json!(0.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.run().expect("the rectangle is added");

    let handle = craftkit_sdk::Point::new(10.0, 0.0);
    assert_eq!(window.handle_at(handle, 0.5), Some(1), "the handle is under the pointer");
    assert_eq!(window.handle_at(craftkit_sdk::Point::new(5.0, 5.0), 0.5), None, "and not elsewhere");
}

/// A node **resizes**, through the registry.
///
/// The node keeps its place: a resize changes the size and not where
/// the node is.
#[test]
fn a_node_resizes_through_the_registry() {
    let mut window = window();
    window.open("geometry.rectangle");
    window.set("x", json!(0.0));
    window.set("y", json!(0.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.run().expect("the rectangle is added");

    window.resize_node(1, 20.0, 30.0).expect("the resize runs");
    let session = window.session();
    let rect = session.document().node(1).and_then(|node| node.rect).expect("it has a place");
    assert_eq!(rect.x, 0.0, "the node did not move across");
    assert_eq!(rect.y, 0.0, "and it did not move up");
    assert_eq!(rect.w, 20.0, "the width changed");
    assert_eq!(rect.h, 30.0, "and the height");
}

/// A **hidden** node is neither drawn nor picked.
///
/// It is in the document and not on the screen, and the window does not
/// decide that: the kit's walk of what is not hidden says so, and the
/// window draws and picks with that walk.
#[test]
fn a_hidden_node_is_neither_drawn_nor_picked() {
    let mut window = window();
    window.open("node.add");
    window.set("name", json!("a shape"));
    window.set("kind", json!("geometry.rect"));
    window.set("rect", json!({ "x": 0.0, "y": 0.0, "w": 10.0, "h": 10.0 }));
    window.run().expect("the command runs");

    assert_eq!(window.pick(craftkit_sdk::Point::new(5.0, 5.0)), Some(1), "the shape is picked");

    window.run_id("node.hide", json!({ "node": 1 })).expect("the node is hidden");
    assert_eq!(window.pick(craftkit_sdk::Point::new(5.0, 5.0)), None, "a hidden node is not picked");

    // And the tree still says it is there: it is in the document.
    let rows = window.tree();
    assert_eq!(rows.len(), 1, "the node is in the document");
    assert!(rows[0].hidden, "and the tree says it is hidden");
}

/// The **handle** is drawn where the drag finds it.
///
/// A handle that is drawn somewhere else is a handle that lies, and the
/// kit draws it: the session paints the document and the handle of the
/// selected node with it.
#[test]
fn the_handle_is_drawn_where_the_drag_finds_it() {
    let mut window = window();
    window.open("geometry.rectangle");
    window.set("x", json!(0.0));
    window.set("y", json!(0.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.run().expect("the rectangle is added");
    window.select_node(1).expect("the node is selected");

    // The handle is the corner opposite the anchor.
    let handle = window.handle_at(craftkit_sdk::Point::new(10.0, 0.0), 0.5);
    assert_eq!(handle, Some(1), "the handle is under the pointer");

    // And it is **drawn**: the picture has a black pixel where the
    // handle is.
    let picture = window.picture(64, 64).expect("the document is drawn");
    let (x, y) = (32 + 10, 32);
    let pixel = &picture.pixels[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4];
    assert_eq!(pixel, &[0, 0, 0, 0xff], "the handle is drawn at the corner");
}

/// The **selection** moves as one.
///
/// A drag on a node that is selected moves the whole of the selection:
/// that is what a person means when they drag one of the things they
/// picked, and the command that does it is the registry's.
#[test]
fn the_selection_moves_as_one() {
    let mut window = window();
    for name in ["one", "two"] {
        window.open("geometry.rectangle");
        window.set("name", json!(name));
        window.set("x", json!(0.0));
        window.set("y", json!(0.0));
        window.set("width", json!(10.0));
        window.set("height", json!(10.0));
        window.run().expect("the rectangle is added");
    }
    window.run_id("select.all", json!({})).expect("everything is selected");
    assert!(window.is_selected(1), "the first node is selected");

    window.move_selection(7.0, 0.0).expect("the selection moves");
    for id in [1, 2] {
        let session = window.session();
        let rect = session.document().node(id).and_then(|node| node.rect).expect("it has a place");
        assert_eq!(rect.x, 7.0, "the node moved across");
    }
}

/// The **panels** are shown, and their commands are shown once.
///
/// A panel is a battery's own window of commands: it names the
/// commands it shows, and a front end shows them together. A command
/// that is shown twice is a command with two doors.
#[test]
fn the_panels_are_shown_and_their_commands_once() {
    let window = window();
    let panels = window.panels();
    assert!(!panels.is_empty(), "there are panels");

    let mut shown: Vec<String> = Vec::new();
    for panel in &panels {
        for id in &panel.commands {
            assert!(!shown.contains(id), "the command `{id}` is shown twice");
            shown.push(id.clone());
            assert!(window.command(id).is_some(), "the command `{id}` is linked in");
        }
    }

    // And the commands that no panel shows are the rest.
    let outside: Vec<&str> = window.commands_outside_panels().iter().map(|command| command.id).collect();
    for id in &shown {
        assert!(!outside.contains(&id.as_str()), "the command `{id}` is shown twice");
    }
}

/// The **control channel** drives the window's own document.
///
/// The channel serves the window's session and not a session of its
/// own: the two are one document, and a command that an agent runs
/// over the channel changes what the window is drawing.
#[test]
fn the_control_channel_drives_the_windows_document() {
    let window = window();
    let options = craftkit_control::Options {
        token: "a-secret".to_string(),
        address: "127.0.0.1:0".parse().expect("an address"),
        announce: None,
        render: None,
    };
    let mut server =
        craftkit_control::Server::serve_shared(window.shared_session(), options).expect("the channel opens");
    let mut client =
        craftkit_control::Client::connect(server.address(), "a-secret").expect("the client connects");

    client
        .call(
            craftkit_control::Method::Execute,
            json!({
                "command": "node.add",
                "params": { "name": "a shape", "kind": "geometry.rect" },
            }),
        )
        .expect("the command runs over the channel");

    // And the window sees it: one document, two doors.
    let rows = window.tree();
    assert_eq!(rows.len(), 1, "the node is in the window's document");
    assert_eq!(rows[0].name, "a shape", "and it is the node the agent added");
    server.shutdown();
}

/// The channel can **show** what the window is showing.
///
/// The channel knows the session and the window knows the screen, so
/// the window gives the channel a way to ask for the picture. An agent
/// that changes the document can then look at the result instead of
/// believing it.
#[test]
fn the_channel_can_show_the_windows_document() {
    let mut window = window();
    window.open("vector.rectangle");
    window.set("x", json!(-5.0));
    window.set("y", json!(-5.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.set("fill", json!("#3366cc"));
    window.run().expect("the command runs");

    let render = std::sync::Arc::new(std::sync::Mutex::new(craftkit_window::WindowControl::new(
        window.shared_session(),
    )));
    let options = craftkit_control::Options {
        token: "a-secret".to_string(),
        address: "127.0.0.1:0".parse().expect("an address"),
        announce: None,
        render: Some(render),
    };
    let mut server =
        craftkit_control::Server::serve_shared(window.shared_session(), options).expect("the channel opens");
    let mut client =
        craftkit_control::Client::connect(server.address(), "a-secret").expect("the client connects");

    let answer = client.call(craftkit_control::Method::UiRender, json!({})).expect("the picture comes");
    let data = answer["data"].as_str().unwrap_or_else(|| panic!("the picture is there: {answer}"));
    assert_eq!(answer["format"], "png", "the picture is a PNG");
    let bytes = craftkit_sdk::bytes::decode(data).expect("the picture is base64");
    assert_eq!(&bytes[1..4], b"PNG", "and the bytes say so");
    server.shutdown();
}

/// The channel can **click** in the document.
///
/// The click is the same click a person makes: the node under the
/// pointer is picked through the kinds and selected through the
/// registry, so a click over the channel is not a second way into the
/// design.
#[test]
fn the_channel_can_click_in_the_document() {
    let mut window = window();
    window.open("geometry.rectangle");
    window.set("x", json!(0.0));
    window.set("y", json!(0.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.run().expect("the rectangle is added");

    let render = std::sync::Arc::new(std::sync::Mutex::new(craftkit_window::WindowControl::new(
        window.shared_session(),
    )));
    let options = craftkit_control::Options {
        token: "a-secret".to_string(),
        address: "127.0.0.1:0".parse().expect("an address"),
        announce: None,
        render: Some(render),
    };
    let mut server =
        craftkit_control::Server::serve_shared(window.shared_session(), options).expect("the channel opens");
    let mut client =
        craftkit_control::Client::connect(server.address(), "a-secret").expect("the client connects");

    let answer = client
        .call(craftkit_control::Method::UiClick, json!({ "x": 5.0, "y": 5.0 }))
        .expect("the click comes");
    assert_eq!(answer["clicked"], json!(1), "the rectangle was clicked");

    // And it is selected, through the registry.
    assert!(window.is_selected(1), "the node is selected");

    // A click on nothing says so.
    let answer = client
        .call(craftkit_control::Method::UiClick, json!({ "x": 500.0, "y": 500.0 }))
        .expect("the click comes");
    assert!(answer["clicked"].is_null(), "nothing was clicked: {answer}");
    server.shutdown();
}

/// The channel can **drag** in the document.
///
/// It is the same drag a person makes: what is under the pointer says
/// whether the node moves, resizes, or the camera slides.
#[test]
fn the_channel_can_drag_in_the_document() {
    let mut window = window();
    window.open("geometry.rectangle");
    window.set("x", json!(0.0));
    window.set("y", json!(0.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.run().expect("the rectangle is added");

    let render = std::sync::Arc::new(std::sync::Mutex::new(craftkit_window::WindowControl::new(
        window.shared_session(),
    )));
    let options = craftkit_control::Options {
        token: "a-secret".to_string(),
        address: "127.0.0.1:0".parse().expect("an address"),
        announce: None,
        render: Some(render),
    };
    let mut server =
        craftkit_control::Server::serve_shared(window.shared_session(), options).expect("the channel opens");
    let mut client =
        craftkit_control::Client::connect(server.address(), "a-secret").expect("the client connects");

    // A drag that starts on the node moves it.
    client
        .call(
            craftkit_control::Method::UiDrag,
            json!({ "from": { "x": 5.0, "y": 5.0 }, "to": { "x": 15.0, "y": 25.0 } }),
        )
        .expect("the drag comes");

    let session = window.session();
    let rect = session.document().node(1).and_then(|node| node.rect).expect("the node has a place");
    assert_eq!(rect.x, 10.0, "the node moved across");
    assert_eq!(rect.y, 20.0, "and up");
    server.shutdown();
}

/// The window's **form** is the command's own parameters.
///
/// The window does not publish a schema: it opens a command and asks it
/// what it wants, and the fields it shows are the parameters the
/// command declared. A person at a window fills in a form; an agent
/// reads a schema; the two are not re-expressions of one another.
#[test]
fn the_form_is_the_commands_own_parameters() {
    let mut window = window();
    assert!(window.open("node.add"), "the command opens");
    let form = window.form().expect("there is a form");
    assert_eq!(form.id, "node.add", "the form is the command's");
    assert!(!form.label.is_empty(), "the form has a label for the button");
    let names: Vec<&str> = form.fields.iter().map(|field| field.name.as_str()).collect();
    assert!(names.contains(&"kind"), "the form asks for the kind: {names:?}");
    assert!(names.contains(&"name"), "the form asks for the name: {names:?}");
}

/// The undo is a **command**, and the window runs it as one.
///
/// The window does not open the history's own door: it asks
/// `history.undo`, which is the same answer every other door gets.
#[test]
fn the_undo_is_a_command() {
    let mut window = window();
    window.run_id("node.add", json!({ "name": "box", "kind": "geometry.rect" })).expect("the node is added");
    assert_eq!(window.session().document().nodes.len(), 1, "the node was added");

    let outcome = window.run_id("history.undo", json!({})).expect("the undo runs");
    assert!(outcome.message.contains("node.add"), "the undo says what it undid: {}", outcome.message);
    assert_eq!(window.session().document().nodes.len(), 0, "the node was not undone");
}

/// A command that joins the session while the window is open is in the
/// window's list.
///
/// The window has no list of its own: it reads the session's registry
/// every time it draws, so a command that arrives while the program runs
/// is a button with the rest.
///
/// A **panel** is a battery's own window of commands — a contribution, and
/// a fixed set — so the new command is in the kit's own list and not in a
/// panel. That is the whole of what a panel is: the batteries' commands,
/// and the kit's own for everything else.
#[test]
fn a_command_that_joins_the_session_is_in_the_windows_list() {
    let window = window();
    let command = CommandSpec::dynamic(
        "runtime.wave",
        "Wave",
        "runtime",
        "Say hello.",
        Vec::new(),
        |_session, _params| Ok(Outcome::new("hello")),
    );
    {
        let mut session = window.session();
        session.register(command).expect("the command joins the session");
    }

    let ids: Vec<&str> = window.commands().iter().map(|command| command.id).collect();
    assert!(ids.contains(&"runtime.wave"), "the command is in the list: {ids:?}");

    // And it is in the kit's own list, and not in a panel.
    let outside: Vec<&str> = window.commands_outside_panels().iter().map(|command| command.id).collect();
    assert!(outside.contains(&"runtime.wave"), "and it is the kit's own: {outside:?}");
    let in_panels: Vec<String> = window.panels().iter().flat_map(|panel| panel.commands.clone()).collect();
    assert!(!in_panels.iter().any(|id| id == "runtime.wave"), "and not in a panel: {in_panels:?}");
}

/// The **toolbar** is the tools the ecosystem contributed.
///
/// The window keeps no list of its own: the rows are the `tool`
/// contributions, in id order, and every row names a command the
/// registry holds. A tool is a gesture that runs a command, and the
/// toolbar is the row of them.
#[test]
fn the_toolbar_is_derived_from_the_tools() {
    let window = window();
    let toolbar = window.toolbar();
    assert!(!toolbar.is_empty(), "there are tools: {toolbar:?}");

    let ids: Vec<&str> = toolbar.iter().map(|tool| tool.id.as_str()).collect();
    assert!(ids.contains(&"tool.rect"), "the shapes plugin's tool is there: {ids:?}");
    assert!(ids.contains(&"tool.vector"), "and the vector battery's: {ids:?}");
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "the tools are in order, so the toolbar is the same every time");

    for tool in &toolbar {
        assert!(!tool.label.is_empty(), "a toolbar button says something: {tool:?}");
        assert!(window.command(&tool.command).is_some(), "the command `{}` is linked in", tool.command);
        assert!(!tool.held, "no tool is in the hand yet: {tool:?}");
    }
}

/// A **toolbar press** puts the tool in the hand through the registry.
///
/// The hand is the session's state: the button that was pressed is the
/// one the toolbar reports as held, holding another tool takes the hand,
/// and releasing it leaves no tool in the hand.
#[test]
fn a_toolbar_press_holds_the_tool_through_the_registry() {
    let mut window = window();
    assert_eq!(window.held_tool(), None, "nothing is in the hand");

    let outcome = window.hold_tool("tool.rect").expect("the tool is held");
    assert!(outcome.message.contains("tool.rect"), "the command said so: {}", outcome.message);
    assert_eq!(window.held_tool().as_deref(), Some("tool.rect"), "the tool is in the hand");
    let toolbar = window.toolbar();
    let held: Vec<&str> = toolbar.iter().filter(|tool| tool.held).map(|tool| tool.id.as_str()).collect();
    assert_eq!(held, vec!["tool.rect"], "the toolbar says which tool is held");

    window.hold_tool("tool.vector").expect("another tool is held");
    assert_eq!(window.held_tool().as_deref(), Some("tool.vector"), "the hand changed");
    let toolbar = window.toolbar();
    let held: Vec<&str> = toolbar.iter().filter(|tool| tool.held).map(|tool| tool.id.as_str()).collect();
    assert_eq!(held, vec!["tool.vector"], "exactly one tool is held");

    window.release_tool().expect("the tool is released");
    assert_eq!(window.held_tool(), None, "no tool is in the hand");
    assert!(window.toolbar().iter().all(|tool| !tool.held), "and the toolbar says so");
}

/// A tool the toolbar does not show is **refused**.
///
/// The window knows the tools the ecosystem contributed, and a name that
/// is not one of them is not a tool this program has. The refusal says
/// the name and leaves the hand as it was.
#[test]
fn a_tool_that_is_not_in_the_toolbar_is_refused() {
    let mut window = window();
    let error = window.hold_tool("tool.none").expect_err("there is no such tool");
    assert!(error.to_string().contains("tool.none"), "the refusal names the tool: {error}");
    assert_eq!(window.held_tool(), None, "the hand is unchanged");
    assert!(
        window.log().iter().any(|line| line.contains("refused")),
        "the window said so: {:?}",
        window.log()
    );
}

/// A **held tool** turns a drag into the tool's gesture.
///
/// The drag's rectangle is written into the command's own numeric
/// parameters that name it — `x`, `y`, `width` and `height` — and the
/// command is opened as a form that the person runs; the gesture itself
/// runs nothing and the tool stays in the hand.
#[test]
fn a_held_tool_turns_a_drag_into_its_command_form() {
    let mut window = window();
    window.hold_tool("tool.rect").expect("the tool is held");

    let drag = window.pointer_down(craftkit_sdk::Point::new(15.0, 30.0));
    assert!(matches!(drag, craftkit_window::pointer::Drag::Tool { .. }), "the drag is the tool's");
    window.pointer_dragged(craftkit_sdk::Point::new(25.0, 40.0));
    let outcome = window.pointer_up(craftkit_sdk::Point::new(25.0, 40.0));
    assert!(outcome.is_none(), "a gesture runs no command yet");

    let form = window.form().expect("the gesture opened the tool's command form");
    assert_eq!(form.id, "geometry.rectangle", "the form is the tool's command");
    let value =
        |name: &str| form.fields.iter().find(|field| field.name == name).map(|field| field.value.clone());
    assert_eq!(value("x"), Some(json!(15.0)), "the drag's left edge");
    assert_eq!(value("y"), Some(json!(30.0)), "the drag's bottom edge");
    assert_eq!(value("width"), Some(json!(10.0)), "the drag's width");
    assert_eq!(value("height"), Some(json!(10.0)), "the drag's height");
    let name = form.fields.iter().find(|field| field.name == "name").expect("the command names the node");
    assert!(!name.set, "the gesture gave no name: the option is the command's own");

    // And what the form says is what the command does when it is run.
    window.run().expect("the command runs");
    let rect = window.session().document().node(1).and_then(|node| node.rect).expect("a node");
    assert_eq!((rect.x, rect.y, rect.w, rect.h), (15.0, 30.0, 10.0, 10.0));
    assert_eq!(window.held_tool().as_deref(), Some("tool.rect"), "the tool stayed in the hand");
}

/// A **tool in the hand** takes the drag before anything under it.
///
/// A drag that starts on a node does not move the node while a tool is
/// held: the person is holding a gesture, and the gesture is the drag.
#[test]
fn a_held_tool_takes_the_drag_before_a_node_under_it() {
    let mut window = window();
    window.open("geometry.rectangle");
    window.set("x", json!(0.0));
    window.set("y", json!(0.0));
    window.set("width", json!(10.0));
    window.set("height", json!(10.0));
    window.run().expect("the rectangle is added");

    window.hold_tool("tool.rect").expect("the tool is held");
    let drag = window.pointer_down(craftkit_sdk::Point::new(5.0, 5.0));
    assert!(matches!(drag, craftkit_window::pointer::Drag::Tool { .. }), "the tool takes the drag");
    window.pointer_dragged(craftkit_sdk::Point::new(25.0, 25.0));
    window.pointer_up(craftkit_sdk::Point::new(25.0, 25.0));

    let rect = window.session().document().node(1).and_then(|node| node.rect).expect("a node");
    assert_eq!((rect.x, rect.y), (0.0, 0.0), "the node under the pointer did not move");
    let form = window.form().expect("the tool's command form opened");
    assert_eq!(form.id, "geometry.rectangle");
}

/// A tool whose command names **no rectangle** opens it unfilled.
///
/// Nothing is guessed: the sound battery's clip tool is not handed a
/// track, a start or a length because the drag was somewhere.
#[test]
fn a_tool_with_no_rectangle_opens_its_command_unfilled() {
    let mut window = window();
    window.hold_tool("tool.sound.clip").expect("the tool is held");
    window.pointer_down(craftkit_sdk::Point::new(0.0, 0.0));
    window.pointer_dragged(craftkit_sdk::Point::new(10.0, 10.0));
    window.pointer_up(craftkit_sdk::Point::new(10.0, 10.0));

    let form = window.form().expect("the tool's command form opened");
    assert_eq!(form.id, "sound.clip.add", "the form is the tool's command");
    let value =
        |name: &str| form.fields.iter().find(|field| field.name == name).map(|field| field.value.clone());
    assert_eq!(value("start"), Some(json!(0.0)), "the start was not filled from the drag");
    assert_eq!(value("length"), Some(json!(0.0)), "nor the length");
}

/// With **no tool in the hand**, a drag is what it was.
///
/// The rule the pointer had does not change for a drag made with an empty
/// hand: the background moves the camera.
#[test]
fn a_drag_with_no_tool_in_the_hand_still_moves_the_camera() {
    let mut window = window();
    assert_eq!(window.held_tool(), None, "nothing is in the hand");
    let drag = window.pointer_down(craftkit_sdk::Point::new(100.0, 100.0));
    assert!(matches!(drag, craftkit_window::pointer::Drag::Camera), "the background is the camera's");
    window.pointer_dragged(craftkit_sdk::Point::new(90.0, 95.0));
    window.pointer_up(craftkit_sdk::Point::new(90.0, 95.0));
    let offset = window.session().camera().offset();
    assert_eq!((offset.x, offset.y), (10.0, 5.0), "the camera moved with the drag");
}

/// The **channel** opens no form, so a tool's drag is refused there.
///
/// A tool's gesture is a form's opening, and programmatic calls never open
/// a form: the refusal names the tool and the reason.
#[test]
fn the_channel_refuses_a_drag_with_a_tool_in_the_hand() {
    use craftkit_control::Render;
    let mut window = window();
    window.hold_tool("tool.rect").expect("the tool is held");
    let mut control = craftkit_window::WindowControl::new(window.shared_session());
    let error = control
        .drag(craftkit_sdk::Point::new(0.0, 0.0), craftkit_sdk::Point::new(10.0, 10.0))
        .expect_err("the channel opens no form");
    assert!(error.contains("tool.rect"), "the refusal names the tool: {error}");
    assert!(error.contains("no form"), "and the reason: {error}");
    assert_eq!(window.session().document().nodes.len(), 0, "nothing was added");
}
