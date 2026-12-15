//! The **canvas**: the one drawing state both readers draw into.
//!
//! A metafile is a program, and a program has a state: the pen that is
//! down, the brush that fills, the colour of the text, the place the
//! path is being built at, and the stack of the states that were saved.
//! The enhanced container and the older one both keep that state, and
//! they keep it in different words — so this crate has **one** canvas,
//! and the two readers speak to it.
//!
//! The canvas holds the **picture** as it grows: the items, and the
//! counts of what was skipped.

use crate::{
    Align, Colour, Error, Font, Item, MAX_META_CLIP_RECTS, MAX_META_TEXT_CHARS, MAX_METAFILE_ITEMS,
    MAX_METAFILE_PATH_OPS, MAX_METAFILE_STACK, Picture, Seg, Stroke,
};

/// The state of the drawing: what is down, what fills, and where.
#[derive(Clone, Debug)]
pub(crate) struct State {
    /// The pen that strokes.
    pub pen: Stroke,
    /// The brush that fills, when there is one.
    pub brush: Option<Colour>,
    /// The colour of the text.
    pub text_colour: Colour,
    /// The **clip** of the drawing, when there is one.
    pub clip: Option<[f32; 4]>,
}

impl Default for State {
    fn default() -> State {
        State { pen: Stroke::default(), brush: Some(Colour::BLACK), text_colour: Colour::BLACK, clip: None }
    }
}

/// The canvas: the picture, and the state that draws it.
pub(crate) struct Canvas {
    /// The picture as it grows.
    pub picture: Picture,
    state: State,
    stack: Vec<State>,
    path: Vec<Seg>,
    path_open: bool,
    current: (f32, f32),
    ops: usize,
    clips: usize,
}

impl Canvas {
    /// A canvas with nothing on it.
    pub fn new() -> Canvas {
        Canvas {
            picture: Picture::default(),
            state: State::default(),
            stack: Vec::new(),
            path: Vec::new(),
            path_open: false,
            current: (0.0, 0.0),
            ops: 0,
            clips: 0,
        }
    }

    /// Where the pen **is**: the point of the last move or line.
    pub fn current(&self) -> (f32, f32) {
        self.current
    }

    /// **Save** the state, so that it can be put back.
    pub fn save(&mut self) -> Result<(), Error> {
        if self.stack.len() >= MAX_METAFILE_STACK {
            return Err(Error::TooLarge { what: "saved states", limit: MAX_METAFILE_STACK });
        }
        self.stack.push(self.state.clone());
        Ok(())
    }

    /// **Restore** the state that was saved last.
    pub fn restore(&mut self) {
        if let Some(state) = self.stack.pop() {
            self.state = state;
        }
    }

    /// The pen that strokes.
    pub fn set_pen(&mut self, pen: Stroke) {
        self.state.pen = pen;
    }

    /// The brush that fills.
    pub fn set_brush(&mut self, brush: Option<Colour>) {
        self.state.brush = brush;
    }

    /// The colour of the text.
    pub fn set_text_colour(&mut self, colour: Colour) {
        self.state.text_colour = colour;
    }

    /// The **clip** of the drawing.
    pub fn set_clip(&mut self, clip: Option<[f32; 4]>) -> Result<(), Error> {
        if clip.is_some() {
            self.clips += 1;
            if self.clips > MAX_META_CLIP_RECTS {
                return Err(Error::TooLarge { what: "clip rectangles", limit: MAX_META_CLIP_RECTS });
            }
        }
        self.state.clip = clip;
        Ok(())
    }

    /// **Begin** a path.
    pub fn begin_path(&mut self) {
        self.path.clear();
        self.path_open = true;
    }

    /// **End** a path, leaving it to be filled or stroked.
    pub fn end_path(&mut self) {
        self.path_open = false;
    }

    /// **Abort** a path: it is thrown away.
    pub fn abort_path(&mut self) {
        self.path.clear();
        self.path_open = false;
    }

    /// Whether a path is being built.
    pub fn path_is_open(&self) -> bool {
        self.path_open
    }

    /// The pen **moves** to a point.
    pub fn move_to(&mut self, point: (f32, f32)) -> Result<(), Error> {
        self.current = point;
        self.push(Seg::Move(point.0, point.1))
    }

    /// A **line** to a point.
    pub fn line_to(&mut self, point: (f32, f32)) -> Result<(), Error> {
        self.current = point;
        self.push(Seg::Line(point.0, point.1))
    }

    /// A **cubic** curve: two control points and the point it ends at.
    pub fn cubic_to(&mut self, points: [(f32, f32); 3]) -> Result<(), Error> {
        self.push(Seg::Cubic(points[0].0, points[0].1, points[1].0, points[1].1, points[2].0, points[2].1))
    }

    /// The shape is **closed**.
    pub fn close_figure(&mut self) -> Result<(), Error> {
        self.push(Seg::Close)
    }

    /// One **segment** more of the path.
    fn push(&mut self, seg: Seg) -> Result<(), Error> {
        if !self.path_open {
            self.path.clear();
            self.path_open = true;
        }
        self.ops += 1;
        if self.ops > MAX_METAFILE_PATH_OPS {
            return Err(Error::TooLarge { what: "segments", limit: MAX_METAFILE_PATH_OPS });
        }
        self.path.push(seg);
        Ok(())
    }

    /// **Fill** the path that was built.
    pub fn fill_path(&mut self, even_odd: bool) -> Result<(), Error> {
        let segs = std::mem::take(&mut self.path);
        self.path_open = false;
        if segs.is_empty() {
            return Ok(());
        }
        let fill = self.state.brush;
        self.add(Item::Path { segs, fill, stroke: None, even_odd })
    }

    /// **Stroke** the path that was built.
    pub fn stroke_path(&mut self) -> Result<(), Error> {
        let segs = std::mem::take(&mut self.path);
        self.path_open = false;
        if segs.is_empty() {
            return Ok(());
        }
        let stroke = self.state.pen.clone();
        self.add(Item::Path { segs, fill: None, stroke: Some(stroke), even_odd: false })
    }

    /// **Fill and stroke** the path that was built.
    pub fn fill_and_stroke_path(&mut self, even_odd: bool) -> Result<(), Error> {
        let segs = std::mem::take(&mut self.path);
        self.path_open = false;
        if segs.is_empty() {
            return Ok(());
        }
        let fill = self.state.brush;
        let stroke = self.state.pen.clone();
        self.add(Item::Path { segs, fill, stroke: Some(stroke), even_odd })
    }

    /// **Append** segments to the path that is being built.
    ///
    /// A record that gives a whole shape may be played inside a path,
    /// and then it adds to the path rather than drawing.
    pub fn append(&mut self, segs: Vec<Seg>) -> Result<(), Error> {
        for seg in segs {
            self.push(seg)?;
        }
        Ok(())
    }

    /// Draw a **shape** that the file gave whole: a polyline, a polygon,
    /// a set of curves.
    pub fn draw_shape(
        &mut self,
        segs: Vec<Seg>,
        filled: bool,
        stroked: bool,
        even_odd: bool,
    ) -> Result<(), Error> {
        if segs.is_empty() {
            return Ok(());
        }
        let fill = if filled { self.state.brush } else { None };
        let stroke = if stroked { Some(self.state.pen.clone()) } else { None };
        self.add(Item::Path { segs, fill, stroke, even_odd })
    }

    /// Draw **text**.
    pub fn draw_text(&mut self, text: String, x: f32, y: f32, font: Font, align: Align) -> Result<(), Error> {
        if text.chars().count() > MAX_META_TEXT_CHARS {
            return Err(Error::TooLarge { what: "characters of text", limit: MAX_META_TEXT_CHARS });
        }
        let colour = self.state.text_colour;
        self.add(Item::Text { text, x, y, font, colour, align })
    }

    /// One **item** more of the picture.
    fn add(&mut self, item: Item) -> Result<(), Error> {
        if self.picture.items.len() >= MAX_METAFILE_ITEMS {
            return Err(Error::TooLarge { what: "items", limit: MAX_METAFILE_ITEMS });
        }
        self.picture.items.push(item);
        Ok(())
    }

    /// A record the reader did not play.
    pub fn skip(&mut self) {
        self.picture.skipped_records += 1;
    }

    /// A picture the reader could not keep whole.
    pub fn drop_image(&mut self) {
        self.picture.dropped_images += 1;
    }

    /// The file ended early.
    pub fn truncate(&mut self) {
        self.picture.truncated = true;
    }
}
