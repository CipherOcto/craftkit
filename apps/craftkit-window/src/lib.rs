//! `craftkit-window` — a **window** over the kit.
//!
//! # What it is
//!
//! Three things, and nothing else:
//!
//! 1. **the registry** — every command that was linked in, by area,
//!    with the parameters it wants;
//! 2. **the document** — the tree of nodes, as it is now;
//! 3. **the plan** — what the document means, as the kinds say it.
//!
//! # What it is not
//!
//! It is **thin**, and the rule is the tree's rule: a front end reads
//! the engine's state and acts through the registry. So the window
//!
//! - never writes the document: everything goes through
//!   [`Session::execute`];
//! - never evaluates the document itself: it asks the **command**
//!   `doc.plan` for the plan, the way every other door does;
//! - keeps no value the plan computes: the plan is read when it is
//!   drawn.
//!
//! The third one is a matter of **shape**, and the window's shape says
//! it: there is no row type of the window's own, and no list of them.
//! The plan is asked for when it is drawn, and what is drawn is text. A
//! window that had rows of its own would have two answers to every
//! question — the command's and its own — and one of them would be the
//! day before.
//!
//! The gate in `craftkit-gates` checks the first two, because a front
//! end that grows a second path is a front end nobody can reason
//! about.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

pub mod pointer;

use std::sync::{Arc, Mutex, MutexGuard};

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{CommandSpec, Doc, EcosystemError, EngineError, Outcome, Session};

/// The window's own state.
///
/// The session is the whole of it: the document, the history, the
/// registry and the plan are all the session's, and the window holds
/// nothing else but the form being filled in and what it has to say.
pub struct Window {
    /// The session: the document, the history and the registry.
    ///
    /// It is behind a **lock** and shared: a program that opens a
    /// control channel over the window (§110) hands the same lock to
    /// the channel, so a command that an agent runs over the channel
    /// changes the document the window is drawing. Without the lock
    /// the window would have a session of its own and the channel
    /// another, and one of them would be a copy.
    session: Arc<Mutex<Session>>,
    /// The **panels** the ecosystem brought.
    ///
    /// A panel is a contribution and not a session's state: the session
    /// is what a person changes, and a panel is what a battery shows.
    panels: Vec<craftkit_sdk::PanelSpec>,
    /// The **tools** the ecosystem contributed.
    ///
    /// A tool is a **gesture that runs a command**, and the toolbar is
    /// made of them: the list is the contributions and not a list the
    /// window keeps. Which tool is **held** is not here — it is the
    /// session's state, and the toolbar reads it when it is drawn.
    tools: Vec<craftkit_sdk::ToolSpec>,
    /// The command being filled in, if one is.
    form: Option<Form>,
    /// What the window has to say.
    log: Vec<String>,
    /// The **pointer**: what the hand is doing, if it is doing
    /// something.
    ///
    /// It is the front end's own state and not the session's: it is a
    /// hand, and it is over when the mouse is let go.
    pointer: Option<Pointer>,
    /// How many commands the window has run.
    ///
    /// It is a **counter**, and it is what the drawing knows: the
    /// picture is drawn again when the document or the camera has
    /// changed, and the counter is how the window knows that a command
    /// has run.
    runs: u64,
}

impl Window {
    /// A window over the kit.
    ///
    /// The ecosystem is the application's own — every battery that was
    /// linked in — and the session is built from it.
    pub fn new() -> Result<Window, EcosystemError> {
        let ecosystem = craftkit_studio::ecosystem()?;
        let panels = ecosystem.panels.all().to_vec();
        let tools = ecosystem.tools.all().to_vec();
        Ok(Window {
            session: Arc::new(Mutex::new(ecosystem.session())),
            panels,
            tools,
            form: None,
            log: Vec::new(),
            pointer: None,
            runs: 0,
        })
    }

    /// The session the window draws, **locked**.
    ///
    /// The lock is not a rule about what the window may do: it is the
    /// price of the session being shared with a control channel, and a
    /// lock that is poisoned by a panic is a lock that is taken anyway
    /// — a panic in one thread must not take the window down with it.
    pub fn session(&self) -> MutexGuard<'_, Session> {
        match self.session.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// The session **shared**, for a program that opens a channel over
    /// it.
    ///
    /// The handle is the same lock the window uses, so the two are one
    /// session and not two.
    pub fn shared_session(&self) -> Arc<Mutex<Session>> {
        Arc::clone(&self.session)
    }

    /// Every **command** in the registry, in the order they are named.
    pub fn commands(&self) -> Vec<CommandSpec> {
        let mut found: Vec<CommandSpec> = self.session().registry().all().to_vec();
        found.sort_by(|left, right| left.id.cmp(right.id));
        found
    }

    /// The **panels**: the groups of commands a battery brings.
    ///
    /// A panel is a **contribution**: it names the commands it shows,
    /// and a front end shows them together. The commands that are not
    /// linked in are left out: a panel that names a command this
    /// program does not have is a panel with a hole in it, and the hole
    /// is not drawn.
    pub fn panels(&self) -> Vec<PanelRow> {
        let session = self.session();
        let mut panels: Vec<&craftkit_sdk::PanelSpec> = self.panels.iter().collect();
        panels.sort_by(|left, right| left.id.cmp(right.id));
        panels
            .into_iter()
            .map(|panel| PanelRow {
                id: panel.id.to_string(),
                label: panel.label.to_string(),
                commands: panel
                    .commands
                    .iter()
                    .filter(|id| session.registry().all().iter().any(|command| command.id == **id))
                    .map(|id| id.to_string())
                    .collect(),
            })
            .collect()
    }

    /// The **command** with this id, if it is linked in.
    pub fn command(&self, id: &str) -> Option<CommandSpec> {
        self.session().registry().all().iter().find(|command| command.id == id).cloned()
    }

    /// The **commands** that no panel shows.
    ///
    /// The panels are the batteries' own windows of commands, and what
    /// is left over is the kit's own: a front end shows both, and a
    /// command that is shown twice is a command with two doors.
    pub fn commands_outside_panels(&self) -> Vec<CommandSpec> {
        let mut shown: Vec<&str> = Vec::new();
        for panel in &self.panels {
            shown.extend(panel.commands.iter().copied());
        }
        self.commands().into_iter().filter(|command| !shown.contains(&command.id)).collect()
    }

    /// The **toolbar**: the tools the ecosystem contributed, in order.
    ///
    /// A toolbar is a row of **tools**, and a tool is a contribution that
    /// names the command it runs. The list is *derived*: it is the
    /// ecosystem's tools, checked against the registry the session holds,
    /// and the window keeps no list of its own. A tool whose command is
    /// not linked in is left out, the way a panel's hole is not drawn.
    ///
    /// The toolbar is read when it is drawn, and the value that changes
    /// between two draws — the tool in the hand — is the **session's**
    /// state: each row says whether it is the held tool.
    pub fn toolbar(&self) -> Vec<ToolRow> {
        let session = self.session();
        let held = session.tool().map(str::to_string);
        let mut tools: Vec<&craftkit_sdk::ToolSpec> = self.tools.iter().collect();
        tools.sort_by(|left, right| left.id.cmp(right.id));
        tools
            .into_iter()
            .filter(|tool| session.registry().get(tool.command).is_some())
            .map(|tool| ToolRow {
                id: tool.id.to_string(),
                label: tool.label.to_string(),
                icon: tool.icon.to_string(),
                shortcut: tool.shortcut.map(str::to_string),
                command: tool.command.to_string(),
                held: held.as_deref() == Some(tool.id),
            })
            .collect()
    }

    /// Put a **tool** in the hand, through the registry.
    ///
    /// The tool is named by its id, and a name that the toolbar does not
    /// show is refused: the window knows the tools the ecosystem
    /// contributed, and a name that is not one of them is not a tool this
    /// program has. The hand itself is the session's state and the
    /// command that sets it is `tool.hold`, like every other change.
    pub fn hold_tool(&mut self, id: &str) -> Result<Outcome, EngineError> {
        if !self.toolbar().iter().any(|tool| tool.id == id) {
            let error = EngineError::Failed {
                id: "tool.hold".to_string(),
                message: format!("there is no tool `{id}`"),
            };
            self.log.push(format!("tool.hold refused: {error}"));
            return Err(error);
        }
        self.run_id("tool.hold", json!({ "tool": id }))
    }

    /// Take the **tool** out of the hand, through the registry.
    pub fn release_tool(&mut self) -> Result<Outcome, EngineError> {
        self.run_id("tool.release", json!({}))
    }

    /// The tool **in the hand**, if there is one.
    ///
    /// It is the session's state and the window asks it: a toolbar that
    /// kept its own copy of which button is pressed would disagree with
    /// the command that reads the hand.
    pub fn held_tool(&self) -> Option<String> {
        self.session().tool().map(str::to_string)
    }

    /// The **areas** the commands belong to, in order.
    pub fn areas(&self) -> Vec<String> {
        let mut areas: Vec<String> = self.commands().iter().map(|command| command.area.to_string()).collect();
        areas.sort();
        areas.dedup();
        areas
    }

    /// The **document**, as a list of rows: one a node.
    pub fn tree(&self) -> Vec<NodeRow> {
        self.session()
            .document()
            .walk()
            .map(|node| NodeRow {
                id: node.id,
                name: node.name.clone(),
                kind: node.kind.clone(),
                hidden: node.hidden,
            })
            .collect()
    }

    /// The **plan**: what the document means, as the kinds say it.
    ///
    /// It is a **command**: the window asks `doc.plan` for it, the way
    /// the terminal door and the bridge do, so every door says the same
    /// thing about the same document. What comes back is **text** — one
    /// line per item — and the window keeps nothing: the plan is read
    /// when it is drawn.
    pub fn plan(&self) -> Vec<String> {
        let Ok(outcome) = self.session().execute("doc.plan", &json!({})) else {
            return vec!["the plan could not be made".to_string()];
        };
        let Some(items) = outcome.data.get("items").and_then(|items| items.as_array()) else {
            return vec![outcome.message];
        };
        items
            .iter()
            .map(|item| {
                let node = item.get("node").and_then(|node| node.as_u64()).unwrap_or_default();
                let kind = item.get("kind").and_then(|kind| kind.as_str()).unwrap_or("?");
                let value = item.get("value").map(|value| value.to_string()).unwrap_or_default();
                format!("{node}  {kind}  {value}")
            })
            .collect()
    }

    /// The **form** being filled in, if one is.
    pub fn form(&self) -> Option<&Form> {
        self.form.as_ref()
    }

    /// **Open** a command: the form of what it wants.
    ///
    /// A command that is not in the registry opens nothing.
    pub fn open(&mut self, id: &str) -> bool {
        let fields = {
            let session = self.session();
            let Some(spec) = session.registry().get(id) else { return false };
            spec.params
                .iter()
                .map(|param| Field {
                    name: param.name.to_string(),
                    kind: param.kind,
                    required: param.required,
                    help: param.help.to_string(),
                    value: zero_of(param.kind),
                    // An optional parameter that nobody has filled in is
                    // **not sent**: the zero of a node reference is zero,
                    // and zero is a node that is not there.
                    set: param.required,
                })
                .collect()
        };
        let (id, label) = {
            let session = self.session();
            let Some(spec) = session.registry().get(id) else { return false };
            (spec.id.to_string(), spec.label.to_string())
        };
        self.form = Some(Form { id, label, fields });
        true
    }

    /// **Set** one of the form's fields.
    ///
    /// A field that is not there is refused: the form is the command's
    /// own, and the command's parameters are what it is.
    pub fn set(&mut self, name: &str, value: Json) -> bool {
        let Some(form) = self.form.as_mut() else { return false };
        let Some(field) = form.fields.iter_mut().find(|field| field.name == name) else {
            return false;
        };
        field.value = value;
        field.set = true;
        true
    }

    /// **Run** the command the form is for.
    ///
    /// Everything goes through the session's one way in, and what the
    /// command said is what the window says.
    pub fn run(&mut self) -> Result<Outcome, EngineError> {
        let Some(form) = self.form.as_ref() else {
            self.log.push("there is no command to run".to_string());
            return Err(EngineError::Failed {
                id: "window".to_string(),
                message: "there is no command to run".to_string(),
            });
        };
        let id = form.id.clone();
        let params = form.params();
        let outcome = self.run_id(&id, params)?;
        self.form = None;
        self.runs += 1;
        Ok(outcome)
    }

    /// **Run** a command by its id, with the parameters given.
    ///
    /// It is the same way in as the form's: the session's own, and
    /// nothing else.
    pub fn run_id(&mut self, id: &str, params: Json) -> Result<Outcome, EngineError> {
        let outcome = self.session().execute(id, &params);
        match outcome {
            Ok(outcome) => {
                self.log.push(outcome.message.clone());
                Ok(outcome)
            }
            Err(error) => {
                self.log.push(format!("{id} refused: {error}"));
                Err(error)
            }
        }
    }

    /// The node **under** a point of the world, if there is one.
    ///
    /// Every node is offered to the kind that says what it is, and the
    /// **deepest** hit wins: a thing in a group is in front of the group
    /// that holds it.
    pub fn pick(&self, point: craftkit_sdk::Point) -> Option<u64> {
        pointer::pick(&self.session(), point)
    }

    /// **Select** a node, through the registry.
    ///
    /// The selection is the session's state, and the command that sets
    /// it is in the registry like every other: the window does not have
    /// a second way in.
    pub fn select_node(&mut self, node: u64) -> Result<Outcome, EngineError> {
        self.run_id("select.node", json!({ "node": node }))
    }

    /// **Move** a node, through the registry.
    ///
    /// The node keeps its size: a move is a move.
    pub fn move_node(&mut self, node: u64, x: f64, y: f64) -> Result<Outcome, EngineError> {
        self.run_id("node.move", json!({ "node": node, "x": x, "y": y }))
    }

    /// **Move** the selection, through the registry.
    ///
    /// The selection is the session's state, and a person who drags one
    /// of the nodes they picked means the whole of them.
    pub fn move_selection(&mut self, across: f64, up: f64) -> Result<Outcome, EngineError> {
        self.run_id("select.move", json!({ "x": across, "y": up }))
    }

    /// Whether a node is **selected**.
    ///
    /// It is the session's state and the window asks it.
    pub fn is_selected(&self, node: u64) -> bool {
        self.session().selected_ids().contains(&node)
    }

    /// **Resize** a node, through the registry.
    ///
    /// The node keeps its place: a resize changes the size and not
    /// where the node is.
    pub fn resize_node(&mut self, node: u64, w: f64, h: f64) -> Result<Outcome, EngineError> {
        self.run_id("node.resize", json!({ "node": node, "w": w, "h": h }))
    }

    /// The node whose **resize handle** is under a point, if there is
    /// one.
    ///
    /// The handle is the corner opposite the anchor — the kit's own
    /// [`craftkit_sdk::Rect::resize_handle`] — and the tolerance is in
    /// the **world's** units: the caller says how near is near, in the
    /// units it is working in.
    ///
    /// The **deepest** handle wins, as it does for a pick: a thing in a
    /// group is in front of the group that holds it.
    pub fn handle_at(&self, point: craftkit_sdk::Point, tolerance: f64) -> Option<u64> {
        pointer::handle_at(&self.session(), point, tolerance)
    }

    /// **Zoom** the camera.
    ///
    /// The camera is the session's state, and it has its own caps: a
    /// zoom outside them is clamped, because the wheel can send
    /// anything.
    pub fn zoom_by(&mut self, factor: f64) {
        self.session().camera_mut().zoom_by(factor);
    }

    /// **Move** the camera, in the world's units.
    pub fn pan(&mut self, across: f64, down: f64) {
        self.session().camera_mut().pan(across, down);
    }

    /// **Zoom about a point of the screen.**
    ///
    /// The point is measured from the **middle** of the picture, the
    /// way the camera measures it, so a front end that has a pointer
    /// can say where it is without working out the world's mapping a
    /// second time.
    pub fn zoom_at(&mut self, factor: f64, at: craftkit_sdk::Point) {
        self.session().camera_mut().zoom_at(factor, at);
    }

    /// **Begin** a drag at a point of the world.
    ///
    /// With no tool in the hand, what is under the pointer says what the
    /// drag is: a handle resizes, a node moves, and the background moves
    /// the camera. With a **tool in the hand**, the drag is the tool's
    /// gesture.
    pub fn pointer_down(&mut self, at: craftkit_sdk::Point) -> pointer::Drag {
        let drag = pointer::down(&self.session(), at);
        self.pointer = Some(Pointer { drag: drag.clone(), from: at, last: at });
        drag
    }

    /// **Continue** a drag, at a point of the world.
    ///
    /// The camera moves when the drag is the camera's, and the world
    /// slides under the hand with it.
    pub fn pointer_dragged(&mut self, at: craftkit_sdk::Point) {
        let Some(pointer) = self.pointer.as_ref() else { return };
        let (drag, last) = (pointer.drag.clone(), pointer.last);
        pointer::dragged(&mut self.session(), &drag, last, at);
        if let Some(pointer) = self.pointer.as_mut() {
            pointer.last = at;
        }
    }

    /// **End** a drag, at a point of the world.
    ///
    /// The node moves or resizes, through the registry, and what the
    /// command said is what the window says.
    ///
    /// A drag that is a **tool's gesture** opens the tool's command as a
    /// form: the drag's rectangle goes into the command's own parameters
    /// that name a rectangle — `x`, `y`, `width` and `height`, when the
    /// command declares them as numbers — and the person fills the rest.
    /// Nothing is guessed and nothing is run: a gesture is not a command.
    pub fn pointer_up(&mut self, at: craftkit_sdk::Point) -> Option<Outcome> {
        let pointer = self.pointer.take()?;
        if let pointer::Drag::Tool { tool } = &pointer.drag {
            self.gesture(tool, pointer.from, at);
            return None;
        }
        let outcome = pointer::up(&mut self.session(), &pointer.drag, pointer.from, at);
        match outcome {
            Ok(outcome) => {
                self.log.push(outcome.message.clone());
                self.runs += 1;
                Some(outcome)
            }
            Err(error) => {
                self.log.push(format!("the drag refused: {error}"));
                None
            }
        }
    }

    /// The **gesture** of a tool: the drag's rectangle into the tool's
    /// command form.
    ///
    /// The tool names the command it runs, and the form is the command's
    /// own: the four numbers a rectangle is named by in the tree's
    /// commands are written into the fields the command declares with
    /// those names and the kind a number takes. A command that names no
    /// rectangle — a clip on a track, say — opens its form as it is, and
    /// the person says the rest.
    fn gesture(&mut self, tool: &str, from: craftkit_sdk::Point, at: craftkit_sdk::Point) {
        let Some(row) = self.toolbar().into_iter().find(|row| row.id == tool) else {
            self.log.push(format!("the tool `{tool}` is not one the toolbar shows"));
            return;
        };
        let command = row.command;
        if !self.open(&command) {
            return;
        }
        let rect = craftkit_sdk::Rect::new(
            from.x.min(at.x),
            from.y.min(at.y),
            (at.x - from.x).abs(),
            (at.y - from.y).abs(),
        );
        if rect.w > 0.0 && rect.h > 0.0 {
            let numbers = [("x", rect.x), ("y", rect.y), ("width", rect.w), ("height", rect.h)];
            for (name, value) in numbers {
                let numeric = self
                    .form
                    .as_ref()
                    .and_then(|form| form.fields.iter().find(|field| field.name == name))
                    .map(|field| field.kind == Doc::Number)
                    .unwrap_or(false);
                if numeric {
                    self.set(name, json!(value));
                }
            }
        }
        self.log.push(format!("the `{tool}` gesture opened `{command}`"));
    }

    /// **Click** at a point of the world.
    ///
    /// The node under the pointer is picked through the kinds and
    /// selected through the registry: the same click a person makes.
    pub fn click_at(&mut self, at: craftkit_sdk::Point) -> Option<u64> {
        let node = pointer::pick(&self.session(), at)?;
        match self.run_id("select.node", json!({ "node": node })) {
            Ok(_) => Some(node),
            Err(_) => None,
        }
    }

    /// What the window has to say.
    pub fn log(&self) -> &[String] {
        &self.log
    }

    /// How many commands the window has run.
    pub fn runs(&self) -> u64 {
        self.runs
    }

    /// A **picture** of the document, as pixels.
    ///
    /// The document is drawn **through the kinds**: every node is
    /// offered to the kind that says what it is, and a node whose kind
    /// is not linked in is not drawn — the core does not know which
    /// kinds those are.
    ///
    /// The camera is the **session's**, so the picture is seen through
    /// the same controls every other front end uses.
    pub fn picture(&self, width: usize, height: usize) -> Result<Picture, String> {
        let session = self.session();
        let camera = *session.camera();
        let mut raster = craftkit_raster::Raster::new(width, height, camera)?;
        // The **kit** draws the document: every node that is not hidden
        // is offered to the kind that says what it is, and the handle of
        // the selected node is drawn on top. The window does not have a
        // rule of its own about what is seen.
        session.paint_view(&mut raster);
        let image = raster.image();
        let mut pixels = Vec::with_capacity(image.width().saturating_mul(image.height()).saturating_mul(4));
        for y in 0..image.height() {
            for x in 0..image.width() {
                match image.pixel(x, y) {
                    Some(pixel) => pixels.extend_from_slice(&pixel),
                    None => pixels.extend_from_slice(&[0, 0, 0, 0]),
                }
            }
        }
        Ok(Picture { width: image.width(), height: image.height(), pixels })
    }
}

/// The window's **picture** and its **clicks**, for the channel.
///
/// The channel knows the session and the window knows the screen, so
/// the channel asks the window for the picture and hands it over. The
/// picture is the **document** as the window draws it — the panels and
/// the form are chrome, and chrome is not what an agent is checking.
///
/// A **click** is the same: the point is in the world's units, the
/// node under it is picked through the kinds, and it is selected
/// through the registry — so a click over the channel is the same
/// click a person makes, and not a second way into the design.
pub struct WindowControl {
    /// The session the window draws and the channel drives.
    session: Arc<Mutex<Session>>,
}

impl WindowControl {
    /// The window's own session, shared.
    pub fn new(session: Arc<Mutex<Session>>) -> WindowControl {
        WindowControl { session }
    }
}

impl craftkit_control::Render for WindowControl {
    fn render(&mut self) -> Result<Vec<u8>, String> {
        let session = match self.session.lock() {
            Ok(session) => session,
            Err(poisoned) => poisoned.into_inner(),
        };
        let camera = *session.camera();
        let mut raster = craftkit_raster::Raster::new(WINDOW_PICTURE_WIDTH, WINDOW_PICTURE_HEIGHT, camera)?;
        session.paint_view(&mut raster);
        Ok(raster.image().to_png())
    }

    fn drag(
        &mut self,
        from: craftkit_sdk::Point,
        to: craftkit_sdk::Point,
    ) -> Result<craftkit_sdk::serde_json::Value, String> {
        let mut session = match self.session.lock() {
            Ok(session) => session,
            Err(poisoned) => poisoned.into_inner(),
        };
        // The same drag a person makes: what is under the pointer says
        // whether the node moves, resizes, or the camera slides.
        let drag = pointer::down(&session, from);
        pointer::dragged(&mut session, &drag, from, to);
        let outcome = pointer::up(&mut session, &drag, from, to).map_err(|error| error.to_string())?;
        Ok(craftkit_sdk::serde_json::json!({ "message": outcome.message }))
    }

    fn click(&mut self, at: craftkit_sdk::Point) -> Result<craftkit_sdk::serde_json::Value, String> {
        let mut session = match self.session.lock() {
            Ok(session) => session,
            Err(poisoned) => poisoned.into_inner(),
        };
        // The node under the pointer, through the kinds: the deepest
        // hit wins, as it does for a person.
        let document = session.document();
        let picked = document
            .walk_visible()
            .filter(|node| {
                session.kinds().get(&node.kind).map(|kind| (kind.hit)(node, document, at)).unwrap_or(false)
            })
            .last()
            .map(|node| node.id);
        let Some(node) = picked else {
            return Ok(craftkit_sdk::serde_json::json!({ "clicked": craftkit_sdk::serde_json::Value::Null }));
        };
        // And it is selected through the registry, like every other
        // change.
        session
            .execute("select.node", &craftkit_sdk::serde_json::json!({ "node": node }))
            .map_err(|error| error.to_string())?;
        Ok(craftkit_sdk::serde_json::json!({ "clicked": node }))
    }
}

/// How wide the picture the channel asks for is, in pixels.
///
/// The picture travels as **base64 in one line**, and a line is
/// bounded: a picture that is too big for the line is a picture that
/// cannot be sent. Three hundred and twenty by two hundred and forty
/// is a picture that fits in the line and is big enough to see what
/// changed.
pub const WINDOW_PICTURE_WIDTH: usize = 320;

/// How tall it is.
pub const WINDOW_PICTURE_HEIGHT: usize = 240;

/// A **picture** of the document: pixels, and nothing else.
///
/// It is the window's own shape, and not the rasteriser's: the window
/// shows a picture and does not know what drew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// How wide it is.
    pub width: usize,
    /// How tall it is.
    pub height: usize,
    /// The pixels: red, green, blue and alpha, four bytes each.
    pub pixels: Vec<u8>,
}

/// The **pointer**: the drag that is going on.
struct Pointer {
    /// What the drag is doing.
    drag: pointer::Drag,
    /// Where the drag began, in the world.
    from: craftkit_sdk::Point,
    /// Where the pointer was the last time it moved.
    last: craftkit_sdk::Point,
}

/// One **panel**, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelRow {
    /// Its id.
    pub id: String,
    /// What it is called.
    pub label: String,
    /// The commands it shows, in order.
    pub commands: Vec<String>,
}

/// One **tool**, as the toolbar shows it.
///
/// A tool is a gesture that runs a command: it has a label, an icon's
/// name, a chord it is advertised with and the command it runs. The icon
/// is a **name**; the drawing is the front end's business.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    /// Its id.
    pub id: String,
    /// What the button says.
    pub label: String,
    /// The icon's name.
    pub icon: String,
    /// The chord it is advertised with, if it has one.
    pub shortcut: Option<String>,
    /// The command the gesture runs.
    pub command: String,
    /// Whether it is the tool **in the hand**.
    ///
    /// It is the session's state, read when the toolbar is asked for; a
    /// row that is held is the one the hand holds.
    pub held: bool,
}

/// One **node** of the document, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeRow {
    /// Its id.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// Its kind.
    pub kind: String,
    /// Whether it is hidden.
    ///
    /// A hidden node is in the document and not on the screen, and the
    /// tree says so: a row that is not drawn says nothing about why.
    pub hidden: bool,
}

/// The **command** being filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    /// The command's id.
    pub id: String,
    /// What the button says.
    pub label: String,
    /// What it wants.
    pub fields: Vec<Field>,
}

impl Form {
    /// The parameters, as the command wants them.
    pub fn params(&self) -> Json {
        let mut params = craftkit_sdk::serde_json::Map::new();
        for field in &self.fields {
            // An optional parameter that was never filled in is left
            // out: the command's own default is the right answer, and
            // the zero of a node reference is not.
            if !field.required && !field.set {
                continue;
            }
            params.insert(field.name.clone(), field.value.clone());
        }
        Json::Object(params)
    }
}

/// One **field** of a form.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The parameter's name.
    pub name: String,
    /// What kind of value it takes.
    pub kind: Doc,
    /// Whether the caller has to give it.
    pub required: bool,
    /// One line about it.
    pub help: String,
    /// What it is set to.
    pub value: Json,
    /// Whether it has been filled in.
    ///
    /// An optional parameter starts as **not** filled in, and it is
    /// left out of the command's parameters until it is.
    pub set: bool,
}

/// The value a field of that kind starts at.
///
/// It is the **zero** of the kind and not a guess: a text is empty, a
/// number is zero, a flag is off, and a node reference is nothing —
/// which the command will refuse, because nothing is not a node.
fn zero_of(kind: Doc) -> Json {
    match kind {
        Doc::Number => json!(0.0),
        Doc::Text => json!(""),
        Doc::Bool => json!(false),
        Doc::NodeRef => json!(0),
        Doc::NodeKind => json!(""),
        Doc::Json => Json::Null,
    }
}
