//! The window itself: the drawing, and nothing else.
//!
//! Everything the window knows how to do is in [`craftkit_window`] —
//! the registry, the document, the plan, and the one way to run a
//! command. This file draws them and hands the values back.

use egui::Widget;

use craftkit_sdk::Doc;
use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_ui::{Mark, State, Theme};
use craftkit_window::Window;

/// The window's own state, and the values being edited.
struct App {
    /// The kit, as the window sees it.
    window: Window,
    /// The **control channel**, if one was opened.
    ///
    /// It is held so that it stays open: a channel that is dropped is a
    /// channel that is closed, and the window is the thing it serves.
    control: Option<craftkit_control::Server>,
    /// The command being filled in.
    open: Option<String>,
    /// The values of the form, by name.
    ///
    /// They are the window's own while they are being edited, and they
    /// are handed back the moment they change: the form in the window
    /// is the one the command is run with.
    values: Vec<(String, Json)>,
    /// The picture of the document, and the texture it is shown as.
    picture: Option<egui::TextureHandle>,
    /// What the picture was drawn from.
    ///
    /// The picture is drawn again when the document, the camera or the
    /// command count has changed — and not on every frame, because
    /// drawing a document is work and a window that draws it sixty
    /// times a second is a window that is always busy.
    drawn: Option<(usize, u64, f64, f64, f64)>,
}

impl App {
    /// A window over the kit.
    fn new() -> Result<App, Box<dyn std::error::Error + Send + Sync>> {
        let window =
            Window::new().map_err(|error| Box::new(error) as Box<dyn std::error::Error + Send + Sync>)?;
        Ok(App { window, control: None, open: None, values: Vec::new(), picture: None, drawn: None })
    }

    /// **Open** a command: the form of what it wants.
    fn open(&mut self, id: &str) {
        if !self.window.open(id) {
            return;
        }
        self.open = Some(id.to_string());
        self.values = self
            .window
            .form()
            .map(|form| form.fields.iter().map(|field| (field.name.clone(), field.value.clone())).collect())
            .unwrap_or_default();
    }

    /// The value of one field, as it is being edited.
    fn value(&self, name: &str) -> Json {
        self.values
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.clone())
            .unwrap_or(Json::Null)
    }

    /// **Set** one field, and tell the window.
    fn set(&mut self, name: &str, value: Json) {
        if let Some(entry) = self.values.iter_mut().find(|(field, _)| field == name) {
            entry.1 = value.clone();
        }
        self.window.set(name, value);
    }

    /// Take up a **form the window opened itself**.
    ///
    /// A tool's gesture opens its command form in the window; the values
    /// being edited are the window's own copy, and this hands them to the
    /// screen. A form that is already open is left alone.
    fn adopt_form(&mut self) {
        if self.open.is_some() {
            return;
        }
        let Some(form) = self.window.form() else { return };
        self.open = Some(form.id.clone());
        self.values = form.fields.iter().map(|field| (field.name.clone(), field.value.clone())).collect();
    }
}

fn main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 700.0]),
        ..Default::default()
    };
    let port = the_port();
    let _ = eframe::run_native(
        "craftkit",
        options,
        Box::new(move |_cc| {
            let mut app = App::new()?;
            if let Some(port) = port {
                app.control = open_the_channel(&mut app.window, port);
            }
            Ok(Box::new(app))
        }),
    );
}

/// The port the channel listens on, if one was asked for.
///
/// The port is asked for on the command line: `--control 4711`.
fn the_port() -> Option<u16> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--control" {
            return args.next().and_then(|port| port.parse().ok());
        }
    }
    None
}

/// Open the **control channel** over the window's own session.
///
/// The channel serves the window's session and not a session of its
/// own: the two are one document, and a command that an agent runs
/// over the channel changes what the window is drawing.
///
/// The **token** is asked for and not invented: a channel with a token
/// that a program can guess is a channel with no token, and the
/// program that opens it is the one that decides who may drive it.
fn open_the_channel(window: &mut Window, port: u16) -> Option<craftkit_control::Server> {
    let token = std::env::var("CRAFTKIT_CONTROL_TOKEN").ok()?;
    let render = std::sync::Arc::new(std::sync::Mutex::new(craftkit_window::WindowControl::new(
        window.shared_session(),
    )));
    let options = craftkit_control::Options {
        token,
        address: std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        announce: None,
        render: Some(render),
    };
    match craftkit_control::Server::serve_shared(window.shared_session(), options) {
        Ok(server) => {
            println!("the control channel is listening on {}", server.address());
            Some(server)
        }
        Err(error) => {
            eprintln!("the control channel could not be opened: {error}");
            None
        }
    }
}

/// The **theme** the window draws with.
///
/// It is the tree's own: the colours and the sizes of every widget the
/// window draws are written down once, in [`craftkit_ui`], and the window
/// draws what they say.
fn theme() -> Theme {
    Theme::dark()
}

/// The **size** of a widget, in the toolkit's own units.
fn size_of(widget: &craftkit_ui::Widget) -> egui::Vec2 {
    egui::vec2(widget.size.w as f32, widget.size.h as f32)
}

/// A **button** of the tree's own.
///
/// The widget is the shared crate's — the face, the line around it and
/// the size of it — and the painting is the window's, because the window
/// is the one that knows the toolkit.
fn a_button(ui: &mut egui::Ui, label: &str) -> bool {
    a_widget_button(ui, None, label, false)
}

/// A **button with a drawn icon**, and one that may be held down.
///
/// A held tool is drawn pressed: the tool in the hand is the session's
/// state, and a toolbar that drew every tool idle would say nothing
/// about which one is in the hand.
///
/// The icon is the widgets crate's own drawing by **name**. A name the
/// tree does not draw is not a blank square: the button falls back to its
/// label, so a plugin's tool with a new icon name is still a button.
fn a_icon_button(ui: &mut egui::Ui, icon_name: &str, label: &str, held: bool) -> bool {
    a_widget_button(ui, Some(icon_name), label, held)
}

/// A **widget button**: the face of a button, with an icon when one is
/// named, painted in the state the pointer and the hand give it.
fn a_widget_button(ui: &mut egui::Ui, icon_name: Option<&str>, label: &str, held: bool) -> bool {
    let theme = theme();
    let Some(idle) = button_widget(&theme, icon_name, label, State::Idle) else {
        return false;
    };
    let (rect, response) = ui.allocate_exact_size(size_of(&idle), egui::Sense::click());
    let state = if response.is_pointer_button_down_on() || held {
        State::Pressed
    } else if response.hovered() {
        State::Hover
    } else {
        State::Idle
    };
    let Some(widget) = button_widget(&theme, icon_name, label, state) else {
        return false;
    };
    paint(ui, &widget, rect);
    response.clicked()
}

/// The button's widget: with the icon when the name is one the tree
/// draws, and with its label alone when it is not.
fn button_widget(
    theme: &Theme,
    icon_name: Option<&str>,
    label: &str,
    state: State,
) -> Option<craftkit_ui::Widget> {
    match icon_name {
        Some(name) => craftkit_ui::button_with_icon(theme, name, label, state)
            .or_else(|_| craftkit_ui::button(theme, label, state))
            .ok(),
        None => craftkit_ui::button(theme, label, state).ok(),
    }
}

/// A **heading** of the tree's own.
fn a_heading(ui: &mut egui::Ui, text: &str) {
    let theme = theme();
    let Ok(widget) = craftkit_ui::heading(&theme, text) else {
        return;
    };
    let (rect, _) = ui.allocate_exact_size(size_of(&widget), egui::Sense::hover());
    paint(ui, &widget, rect);
}

/// The **marks** of a widget, painted with the window's toolkit.
///
/// A box is a filled rectangle, a path is a line, and the text is drawn
/// in the toolkit's own typeface — the widget says how big the letters
/// are, and the toolkit says what they look like.
fn paint(ui: &egui::Ui, widget: &craftkit_ui::Widget, at: egui::Rect) {
    let x = at.min.x;
    let y = at.min.y;
    for mark in &widget.marks {
        match mark {
            Mark::Box { at, colour, radius } => {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(x + at.x as f32, y + at.y as f32),
                    egui::vec2(at.w as f32, at.h as f32),
                );
                ui.painter().rect_filled(rect, *radius as f32, colour_of(*colour));
            }
            Mark::Path { points, colour, width, closed } => {
                let points: Vec<egui::Pos2> =
                    points.iter().map(|point| egui::pos2(x + point.x as f32, y + point.y as f32)).collect();
                let stroke = egui::Stroke::new(*width as f32, colour_of(*colour));
                let shape = if *closed {
                    egui::Shape::closed_line(points, stroke)
                } else {
                    egui::Shape::line(points, stroke)
                };
                ui.painter().add(shape);
            }
            Mark::Text { at, text, colour, size } => {
                // The widget says how tall a capital letter is; the
                // toolkit wants the size of the letter itself.
                let font = egui::FontId::proportional((*size * 1.4) as f32);
                ui.painter().text(
                    egui::pos2(x + at.x as f32, y + at.y as f32),
                    egui::Align2::LEFT_TOP,
                    text.clone(),
                    font,
                    colour_of(*colour),
                );
            }
        }
    }
}

/// A colour of the tree, as the toolkit wants it.
///
/// The toolkit's colour is four bytes and the tree's is four fractions:
/// a fraction outside zero and one is not a byte, and the toolkit has no
/// other way to say it.
fn colour_of(colour: craftkit_sdk::document::Colour) -> egui::Color32 {
    let [r, g, b, a] = colour.0;
    egui::Color32::from_rgba_unmultiplied(
        (r.clamp(0.0, 1.0) * 255.0) as u8,
        (g.clamp(0.0, 1.0) * 255.0) as u8,
        (b.clamp(0.0, 1.0) * 255.0) as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

/// The **commands**, by area, on the left.
///
/// Every command that was linked in is here, and every one of them is
/// a button: the window has no list of its own.
fn commands(app: &mut App, ui: &mut egui::Ui) {
    // The commands are **copied** out of the registry before they are
    // drawn: the window draws them and then runs one, and the two
    // cannot borrow the same registry at once.
    let commands: Vec<(String, String, String, String, String)> = app
        .window
        .commands_outside_panels()
        .iter()
        .map(|command| {
            (
                command.area.to_string(),
                command.id.to_string(),
                command.label.to_string(),
                command.doc.to_string(),
                command.icon.to_string(),
            )
        })
        .collect();
    egui::ScrollArea::vertical().show(ui, |ui| {
        // The **panels** first: a panel is a battery's own window of
        // commands, and the commands it names are shown together.
        let panels = app.window.panels();
        for panel in &panels {
            egui::CollapsingHeader::new(&panel.label).default_open(true).show(ui, |ui| {
                for id in &panel.commands {
                    let Some(command) = app.window.command(id) else { continue };
                    let label = format!("{} — {}", command.label, command.id);
                    if a_icon_button(ui, command.icon, &label, false) {
                        app.open(command.id);
                    }
                }
            });
        }
        // And then the commands that no panel shows, by area.
        let mut areas: Vec<String> = Vec::new();
        for command in &commands {
            if !areas.contains(&command.0) {
                areas.push(command.0.clone());
            }
        }
        areas.sort();
        for area in &areas {
            let mut commands: Vec<&(String, String, String, String, String)> =
                commands.iter().filter(|command| command.0 == *area).collect();
            commands.sort_by(|left, right| left.1.cmp(&right.1));
            egui::CollapsingHeader::new(area).default_open(false).show(ui, |ui| {
                for command in commands {
                    let label = format!("{} — {}", command.2, command.1);
                    if a_icon_button(ui, &command.4, &label, false) {
                        app.open(&command.1);
                    }
                    if !command.3.is_empty() {
                        ui.label(&command.3).on_hover_text(&command.3);
                    }
                }
            });
        }
    });
}

/// The **document**, in the middle: the tree of nodes, and the picture
/// of it.
fn tree(app: &App, ui: &mut egui::Ui) {
    a_heading(ui, "the document");
    let rows = app.window.tree();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for row in rows {
            ui.label(format!("{}  {}  [{}]", row.id, row.name, row.kind));
        }
    });
}

/// The **picture** of the document, drawn through the kinds.
fn picture(app: &mut App, ctx: &egui::Context, ui: &mut egui::Ui) {
    let (offset, zoom) = {
        let session = app.window.session();
        let camera = session.camera();
        (camera.offset(), camera.zoom())
    };
    let drawn = (app.window.tree().len(), app.window.runs(), zoom, offset.x, offset.y);
    if app.drawn != Some(drawn) {
        let size = ui.available_size();
        let width = size.x.max(1.0) as usize;
        let height = size.y.max(1.0) as usize;
        app.picture = match app.window.picture(width, height) {
            Ok(picture) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [picture.width, picture.height],
                    &picture.pixels,
                );
                Some(ctx.load_texture("the document", image, egui::TextureOptions::LINEAR))
            }
            Err(_) => None,
        };
        app.drawn = Some(drawn);
    }
    let Some(texture) = app.picture.clone() else {
        ui.label("the document cannot be drawn");
        return;
    };
    let size = egui::vec2(texture.size()[0] as f32, texture.size()[1] as f32);
    let response = ui.image((texture.id(), size));
    interact(app, ui, &response);
}

/// The **mouse** on the picture: drag to move it, the wheel to zoom it,
/// and a click to pick what is under it.
///
/// The camera is the **session's**, and the mapping from a point of the
/// screen to a point of the world is the **camera's** too — so what is
/// drawn and what is clicked are the same thing.
fn interact(app: &mut App, ui: &egui::Ui, response: &egui::Response) {
    let camera = *app.window.session().camera();
    // The **pointer** is the window's own: the toolkit says where the
    // pointer is on the screen, and the window says what that means in
    // the world.
    let world_of = |position: egui::Pos2| {
        let centre = response.rect.center();
        camera.to_world(craftkit_sdk::Point::new(
            (position.x - centre.x) as f64,
            (centre.y - position.y) as f64,
        ))
    };
    let pointer_of =
        || response.interact_pointer_pos().map(world_of).unwrap_or_else(|| world_of(response.rect.center()));
    // A drag that starts on a handle resizes the node, a drag that
    // starts on a node moves the node, and a drag that starts on the
    // background moves the camera.
    if response.drag_started() {
        app.window.pointer_down(pointer_of());
    }
    if response.dragged() {
        app.window.pointer_dragged(pointer_of());
    }
    // The node moves or resizes when the mouse is let go: every change
    // is a command, and every command is an undo step.
    if response.drag_stopped() {
        app.window.pointer_up(pointer_of());
        // A tool's gesture opens its command form in the window; the form
        // is shown with the values the gesture wrote.
        app.adopt_form();
    }
    // The wheel zooms **about the pointer**, and the camera clamps it.
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta);
        if scroll.y != 0.0 {
            let pointer = response.interact_pointer_pos().unwrap_or(response.rect.center());
            let centre = response.rect.center();
            let at = craftkit_sdk::Point::new((pointer.x - centre.x) as f64, (centre.y - pointer.y) as f64);
            app.window.zoom_at(1.0 + scroll.y as f64 * 0.1, at);
        }
    }
    // A click picks the node under it, and selects it through the
    // registry.
    if response.clicked()
        && let Some(position) = response.interact_pointer_pos()
    {
        app.window.click_at(world_of(position));
    }
}

/// The **plan**, on the right: what the document means.
fn plan(app: &App, ui: &mut egui::Ui) {
    a_heading(ui, "the plan");
    // The plan is a **command** (`doc.plan`), and it is read when it is
    // drawn: the window has no rows of its own, and it keeps nothing.
    let rows = app.window.plan();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for row in rows {
            ui.label(row);
        }
    });
}

/// The **form**, at the bottom: what the command wants.
fn form(app: &mut App, ui: &mut egui::Ui) {
    let Some(id) = app.open.clone() else { return };
    let Some(form) = app.window.form().cloned() else { return };
    ui.horizontal(|ui| {
        ui.heading(format!("{} — {}", form.label, id));
        let nodes: Vec<(u64, String)> = app.window.tree().into_iter().map(|row| (row.id, row.name)).collect();
        let kinds: Vec<String> = {
            let session = app.window.session();
            session.kinds().ids().iter().map(|kind| kind.to_string()).collect()
        };
        for field in &form.fields {
            ui.label(format!("{}:", field.name));
            match field.kind {
                Doc::Number => {
                    let mut value = app.value(&field.name).as_f64().unwrap_or(0.0);
                    let edit = egui::DragValue::new(&mut value).speed(0.1).ui(ui);
                    if edit.changed() {
                        app.set(&field.name, json!(value));
                    }
                }
                Doc::Text => {
                    let mut value = app.value(&field.name).as_str().unwrap_or("").to_string();
                    let edit = ui.text_edit_singleline(&mut value);
                    if edit.changed() {
                        app.set(&field.name, json!(value));
                    }
                }
                Doc::Bool => {
                    let mut value = app.value(&field.name).as_bool().unwrap_or(false);
                    if ui.checkbox(&mut value, "").changed() {
                        app.set(&field.name, json!(value));
                    }
                }
                Doc::NodeRef => {
                    let current = app.value(&field.name).as_u64().unwrap_or(0);
                    let names: Vec<String> =
                        nodes.iter().map(|(id, name)| format!("{id} — {name}")).collect();
                    let selected = nodes.iter().position(|(id, _)| *id == current);
                    egui::ComboBox::from_label("")
                        .selected_text(
                            selected
                                .map(|index| names[index].clone())
                                .unwrap_or_else(|| "nothing".to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (index, name) in names.iter().enumerate() {
                                if ui.selectable_label(Some(index) == selected, name).clicked() {
                                    app.set(&field.name, json!(nodes[index].0));
                                }
                            }
                        });
                }
                Doc::NodeKind => {
                    let current = app.value(&field.name).as_str().unwrap_or("").to_string();
                    let selected = kinds.iter().position(|kind| *kind == current);
                    egui::ComboBox::from_label("")
                        .selected_text(
                            selected
                                .map(|index| kinds[index].clone())
                                .unwrap_or_else(|| "nothing".to_string()),
                        )
                        .show_ui(ui, |ui| {
                            for (index, kind) in kinds.iter().enumerate() {
                                if ui.selectable_label(Some(index) == selected, kind).clicked() {
                                    app.set(&field.name, json!(kind));
                                }
                            }
                        });
                }
                Doc::Json => {
                    ui.label(app.value(&field.name).to_string());
                }
            }
            if !field.help.is_empty() {
                ui.label(&field.help).on_hover_text(&field.help);
            }
        }
        if a_button(ui, "run") {
            let _ = app.window.run();
            app.open = None;
            app.values.clear();
        }
    });
}

/// The **log**: what the window has to say.
fn log(app: &App, ui: &mut egui::Ui) {
    for line in app.window.log() {
        ui.label(line);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            a_heading(ui, "craftkit");
            ui.label("the registry, the document and the plan — and nothing else");
            // The history is reached the way everything else is: by
            // running a command.
            ui.horizontal(|ui| {
                if a_button(ui, "undo") {
                    let _ = self.window.run_id("doc.undo", json!({}));
                }
                if a_button(ui, "redo") {
                    let _ = self.window.run_id("doc.redo", json!({}));
                }
            });
            // The **toolbar**: the tools the ecosystem contributed, read
            // from the registry when it is drawn. A press puts the tool
            // in the hand through `tool.hold`, and a press on the tool
            // that is already in the hand takes it out again.
            ui.horizontal(|ui| {
                for tool in self.window.toolbar() {
                    if a_icon_button(ui, &tool.icon, &tool.label, tool.held) {
                        if tool.held {
                            let _ = self.window.release_tool();
                        } else {
                            let _ = self.window.hold_tool(&tool.id);
                        }
                    }
                }
            });
        });
        egui::SidePanel::left("commands").default_width(320.0).show(ctx, |ui| {
            a_heading(ui, "the commands");
            commands(self, ui);
        });
        egui::SidePanel::right("plan").default_width(360.0).show(ctx, |ui| {
            plan(self, ui);
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            form(self, ui);
            log(self, ui);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            picture(self, ctx, ui);
            tree(self, ui);
        });
    }
}
