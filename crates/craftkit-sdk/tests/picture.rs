//! The **picture's own bounds**: the numbers the kit keeps.
//!
//! A picture is **memory**: the pixels are read before anybody knows how
//! big the picture is, and a picture that says it is enormous is a
//! picture that takes the machine's memory first and says so afterwards.
//!
//! So the kit says how big a picture may be, and every reader in the
//! tree is given that number: the rasteriser refuses a picture larger
//! than the bound, and the readers refuse to read one. A bound that no
//! test names is a bound nothing proves holds.
//!
//! The assertions are about **pictures** and not about the constants:
//! what is proved is that a picture of a certain size is within the
//! bound, and that one pixel more is not.

use craftkit_sdk::picture::{
    MAX_PICTURE_BYTES, MAX_PICTURE_DECODE_BYTES, MAX_PICTURE_PIXELS, MAX_PICTURE_SIDE,
};

/// A picture of four thousand and ninety-six by four thousand and
/// ninety-six is **within** the bound, and one pixel more is not.
#[test]
fn a_picture_holds_at_most_the_pixel_bound() {
    let width = 4096u32;
    let height = 4096u32;
    let pixels = u64::from(width) * u64::from(height);
    assert!(pixels <= MAX_PICTURE_PIXELS, "a picture of that size is within the bound");
    assert!(pixels + 1 > MAX_PICTURE_PIXELS, "and one pixel more is not");
}

/// The bound is a **shape** as well as a size: a picture one pixel wide
/// and sixteen million tall is within the pixels and is not a picture
/// anybody wants.
#[test]
fn a_picture_is_at_most_the_side_bound_long() {
    let width = 8192u32;
    assert!(width <= MAX_PICTURE_SIDE, "a picture that wide is within the bound");
    assert!(width + 1 > MAX_PICTURE_SIDE, "and one pixel wider is not");
}

/// The **sample bytes** are four a pixel and a byte a row: the bytes the
/// picture's own samples take, and the bytes a PNG row carries in front
/// of them.
#[test]
fn the_sample_bytes_are_four_a_pixel_and_a_row() {
    let pixels = 4096u64 * 4096u64;
    let rows = 4096u64;
    assert!(MAX_PICTURE_BYTES >= pixels * 4 + rows, "the bound holds the samples of a picture that size");
}

/// A decoder holds **more** than the picture: its samples and the
/// working buffers it keeps while it makes them. So the ceiling it is
/// given is above the picture's own bytes.
#[test]
fn a_decoder_may_hold_more_than_the_picture() {
    let picture_bytes = 4096u64 * 4096u64 * 4u64;
    assert!(MAX_PICTURE_DECODE_BYTES > picture_bytes, "the decoder's ceiling is above the picture");
}
