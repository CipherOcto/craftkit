//! The **WebP** container, read and written.
//!
//! The container is the shell of the format: the chunks, the canvas
//! they say the picture has, the alpha, and the frames of an animation.
//! The **codec** is not here — the bytes of a frame are carried, and
//! the tree has no codec for them yet.
//!
//! The files the tests build are built **here**, in the test: the tree
//! carries no artwork of any kind, and a test that brought its own
//! picture would break that rule.

use craftkit_webp::{
    AnimFrame, AnimOptions, Error, Extras, MAX_WEBP_CANVAS, MAX_WEBP_CHUNKS, MAX_WEBP_DIMENSION,
    MAX_WEBP_FILE_BYTES, MAX_WEBP_FRAMES, WebP, animation, still,
};

/// The bytes of an encoded **lossy frame** of that size.
///
/// The header of a key frame says the size of the picture, and it says
/// so after the start code every frame begins with.
fn a_lossy_frame(width: u32, height: u32) -> Vec<u8> {
    let mut frame = Vec::new();
    // The frame tag, the size of the first partition, and then the
    // start code every frame begins with.
    frame.push(0);
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(&[0x9d, 0x01, 0x2a]);
    frame.extend_from_slice(&(width as u16).to_le_bytes());
    frame.extend_from_slice(&(height as u16).to_le_bytes());
    frame.extend_from_slice(&[0, 0, 0, 0]);
    frame
}

/// A picture written out and read back is the picture that went in.
#[test]
fn a_picture_written_out_is_read_back() {
    let frame = a_lossy_frame(320, 240);
    let bytes = still(320, 240, &frame, &Extras::default()).expect("the picture is written");
    assert!(WebP::is_webp(&bytes), "the file is a WebP");
    let webp = WebP::read(&bytes).expect("the file is read");
    assert_eq!(webp.width, 320, "the canvas is the canvas");
    assert_eq!(webp.height, 240, "and the height of it");
    assert!(!webp.alpha, "and there is no alpha");
    assert!(webp.complete, "and the walk reached the end");
}

/// The **alpha** of a picture is in the flags of the extended chunk,
/// and the extended chunk is written when there is something beside
/// the frame.
#[test]
fn the_alpha_is_read_back() {
    let frame = a_lossy_frame(4, 3);
    let extras = Extras { alpha: Some(vec![128; 12]), ..Extras::default() };
    let bytes = still(4, 3, &frame, &extras).expect("the picture is written");
    let webp = WebP::read(&bytes).expect("the file is read");
    assert!(webp.alpha, "the picture has an alpha channel");
    assert_eq!(webp.width, 4, "and the canvas is the canvas");
}

/// The **canvas** of a lossless picture is in the header of the frame,
/// and the alpha is a bit of that header.
#[test]
fn a_lossless_picture_is_read() {
    let mut frame = Vec::new();
    frame.push(0x2f);
    // The width and the height are fourteen bits each, and the alpha
    // is a bit of its own.
    let bits = 4u32 | (2u32 << 14) | (1u32 << 28);
    frame.extend_from_slice(&bits.to_le_bytes());
    frame.extend_from_slice(&[0, 0, 0, 0]);
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(b"WEBP");
    bytes.extend_from_slice(b"VP8L");
    bytes.extend_from_slice(&(frame.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&frame);
    if frame.len() % 2 == 1 {
        bytes.push(0);
    }
    let size = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    let webp = WebP::read(&bytes).expect("the file is read");
    assert_eq!(webp.width, 5, "the canvas is the canvas: {}", webp.width);
    assert_eq!(webp.height, 3, "and the height of it");
    assert!(webp.alpha, "and the alpha is a bit of the header");
}

/// An **animation** is read back: the frames, their places, how long
/// they are shown and how they are put over the one before them.
#[test]
fn an_animation_is_read_back() {
    let frames = vec![
        AnimFrame {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
            duration_ms: 100,
            blend: true,
            dispose_to_background: false,
            frame: a_lossy_frame(4, 4),
            alpha: None,
        },
        AnimFrame {
            x: 2,
            y: 2,
            width: 4,
            height: 4,
            duration_ms: 250,
            blend: false,
            dispose_to_background: true,
            frame: a_lossy_frame(4, 4),
            alpha: Some(vec![255; 16]),
        },
    ];
    let options = AnimOptions { loop_count: 3, ..AnimOptions::default() };
    let bytes = animation(8, 8, &frames, &options).expect("the animation is written");
    let webp = WebP::read(&bytes).expect("the file is read");
    assert!(webp.animated, "the file is an animation");
    assert_eq!(webp.loop_count, Some(3), "and it goes round three times");
    assert_eq!(webp.frames.len(), 2, "and it has two frames: {:?}", webp.frames);
    let first = &webp.frames[0];
    assert_eq!(first.x, 0, "the first frame is at the corner");
    assert_eq!(first.duration_ms, 100, "and it is shown for a tenth of a second");
    assert!(first.blend, "and it is blended over the one before it");
    let second = &webp.frames[1];
    assert_eq!(second.x, 2, "the second frame is at its place");
    assert_eq!(second.duration_ms, 250, "and it is shown for a quarter of a second");
    assert!(!second.blend, "and it is not blended over the one before it");
    assert!(second.dispose_to_background, "and the canvas is cleared before it");
}

/// Bytes that are not a WebP file are refused by name.
#[test]
fn a_file_that_is_not_a_webp_is_refused() {
    let error = WebP::read(b"not a webp at all").expect_err("the file is refused");
    assert!(matches!(error, Error::NotWebp), "the refusal says what it is: {error}");
    assert!(!WebP::is_webp(b"not a webp at all"), "and it is not one");
}

/// A file that **ends** in the middle of the container says so.
#[test]
fn a_file_that_ends_early_is_not_complete() {
    let frame = a_lossy_frame(8, 8);
    let bytes = still(8, 8, &frame, &Extras::default()).expect("the picture is written");
    let cut = &bytes[..bytes.len() - 4];
    let webp = WebP::read(cut).expect("the file is read");
    assert!(!webp.complete, "the walk did not reach the end");
}

/// A file with **more chunks** than the bound allows is refused by
/// name.
#[test]
fn a_file_past_the_chunk_bound_is_refused() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(b"WEBP");
    for _ in 0..=MAX_WEBP_CHUNKS {
        bytes.extend_from_slice(b"XXXX");
        bytes.extend_from_slice(&0u32.to_le_bytes());
    }
    let size = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    let error = WebP::read(&bytes).expect_err("the file is refused");
    assert!(matches!(error, Error::Limit(_)), "the refusal names the bound: {error}");
}

/// A picture whose **canvas** is past the bound is refused by name.
#[test]
fn a_picture_past_the_canvas_bound_is_refused() {
    let frame = a_lossy_frame(4, 4);
    let error =
        still(MAX_WEBP_CANVAS + 1, 4, &frame, &Extras::default()).expect_err("the picture is refused");
    assert!(error.to_string().contains("canvas"), "the refusal says why: {error}");
}

/// A **lossy** picture whose side is past the bound is refused by
/// name.
#[test]
fn a_picture_past_the_dimension_bound_is_refused() {
    let frame = a_lossy_frame(4, 4);
    let error =
        still(MAX_WEBP_DIMENSION + 1, 4, &frame, &Extras::default()).expect_err("the picture is refused");
    assert!(error.to_string().contains("16383"), "the refusal says why: {error}");
}

/// An **animation** with no frames is refused: it is nothing at all.
#[test]
fn an_animation_without_frames_is_refused() {
    let error = animation(4, 4, &[], &AnimOptions::default()).expect_err("the animation is refused");
    assert!(error.to_string().contains("needs a frame"), "the refusal says why: {error}");
}

/// The **bounds** of the crate are the bounds it says they are.
#[test]
fn the_bounds_are_the_bounds() {
    let frames = vec![AnimFrame {
        x: 0,
        y: 0,
        width: 2,
        height: 2,
        duration_ms: 10,
        blend: true,
        dispose_to_background: false,
        frame: a_lossy_frame(2, 2),
        alpha: None,
    }];
    let bytes = animation(4, 4, &frames, &AnimOptions::default()).expect("the animation is written");
    assert!(
        frames.len() < MAX_WEBP_FRAMES,
        "an animation of that many frames is under the bound: {}",
        frames.len()
    );
    assert!(bytes.len() as u64 <= MAX_WEBP_FILE_BYTES, "and the file is under the bound: {}", bytes.len());
}
