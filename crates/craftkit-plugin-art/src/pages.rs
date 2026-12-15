//! The **application pages** of the art battery: front ends over commands.
//!
//! The upstream's art application names three pages beside its timeline —
//! an image-to-3D mesh page, a storyboard page and a moodboard page. Each
//! is a page a front end builds, and each drives commands that already
//! exist in the art battery: the image-to-3D mesh page starts a generation
//! through `art.generate`, and the storyboard and moodboard pages arrange
//! scenes through `art.scene.add` and the element commands beside it.
//!
//! # What the port found
//!
//! - **The pages add no command of their own.** They are front ends over
//!   the art battery's existing surface; the commands they drive are the
//!   battery's own.
//! - **The mesh page is a generation task.** The kit makes no outbound call,
//!   so the page opens the generation through `art.generate` and nothing
//!   else.
//! - **The storyboard and the moodboard are scenes.** Each panel of either
//!   is a scene added through `art.scene.add`.
//!
//! # What it does not do
//!
//! - **There is no page record in the document.** A page is the front
//!   end's layout; the document holds the scenes and the generations.

// The pages themselves are the front end's business; the commands they
// drive are checked by `crates/craftkit-plugin-art/tests/pages.rs`.
