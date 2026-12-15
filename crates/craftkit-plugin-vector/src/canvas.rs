//! The **drawing canvas**: a front end over the vector commands.
//!
//! The drawing canvas is not a command of its own. It is a page a front
//! end builds out of gestures, and every gesture it offers is one of the
//! vector battery's existing commands: the pen draws a path through
//! `vector.path.create`, the freehand tool through `vector.path.freehand`,
//! and the handles, points and fills through the path commands that
//! already exist beside them.
//!
//! # What the port found
//!
//! - **The canvas drives commands that are already there.** The upstream's
//!   drawing page is a thin surface over its pen, freehand and point tools;
//!   the tree's equivalents are the vector battery's commands, so the page
//!   adds no command of its own.
//! - **A gesture is a command's parameters.** What the canvas passes is the
//!   path data or the list of points and the node it acts on — nothing the
//!   commands do not already take.
//!
//! # What it does not do
//!
//! - **There is no page record in the document.** A canvas is the front
//!   end's arrangement of the commands; the document holds the paths.

// The page itself is the front end's business; the commands it drives are
// checked by `crates/craftkit-plugin-vector/tests/canvas.rs`.
