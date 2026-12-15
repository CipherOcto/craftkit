//! The **MP4 container**: a movie of uncompressed frames, written and read
//! back.
//!
//! The writer packs the frames of a movie into a file, and the reader
//! reads the file back as the movie it holds: what the writer wrote is
//! what the reader reads.

use craftkit_video::{MAX_VIDEO_BYTES, MAX_VIDEO_FRAMES, MAX_VIDEO_SIDE, Movie, read, write};

/// A movie of two frames of two pixels, at twenty-five frames a second.
fn a_movie() -> Movie {
    Movie {
        width: 2,
        height: 2,
        fps: 25,
        frames: vec![
            vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255],
            vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
        ],
    }
}

/// A movie is **written as an MP4 file and read back** as the movie it is.
#[test]
fn a_movie_is_written_and_read_back() {
    let movie = a_movie();
    let bytes = write(&movie).expect("the movie is written");
    assert_eq!(&bytes[4..8], b"ftyp", "the file begins with its brand");
    assert_eq!(&bytes[8..12], b"isom", "and the brand is isom");
    let back = read(&bytes).expect("the movie is read back");
    assert_eq!(back, movie, "the movie read back is the movie written");
}

/// A movie of **one frame** is a movie.
#[test]
fn a_movie_of_one_frame_is_written_and_read_back() {
    let movie = Movie { width: 3, height: 1, fps: 30, frames: vec![vec![0u8; 3 * 4]] };
    let bytes = write(&movie).expect("the movie is written");
    let back = read(&bytes).expect("the movie is read back");
    assert_eq!(back, movie, "the movie of one frame is the movie written");
}

/// A frame that is **not the size of the others** is refused by name.
#[test]
fn a_frame_of_the_wrong_size_is_refused() {
    let mut movie = a_movie();
    movie.frames[1] = vec![0u8; 4];
    let error = write(&movie).expect_err("one frame is not the size of a frame");
    assert!(error.to_string().contains("bytes"), "the refusal says what is wrong: {error}");
}

/// A movie **of no frames** and a rate **of zero** are refused by name.
#[test]
fn a_movie_of_nothing_is_refused() {
    let mut movie = a_movie();
    movie.frames.clear();
    let error = write(&movie).expect_err("a movie has at least one frame");
    assert!(error.to_string().contains("at least one frame"), "the refusal says what is wrong: {error}");
    let mut movie = a_movie();
    movie.fps = 0;
    let error = write(&movie).expect_err("a movie has a rate above zero");
    assert!(error.to_string().contains("frame a second"), "the refusal says what is wrong: {error}");
}

/// A movie **of more frames than a movie may hold** is refused by name.
///
/// The frames are empty, so the test is one of the count and holds no
/// picture: the bound is named here as it is kept in the library.
#[test]
fn a_movie_of_too_many_frames_is_refused() {
    let movie = Movie { width: 1, height: 1, fps: 1, frames: vec![Vec::new(); MAX_VIDEO_FRAMES + 1] };
    let error = write(&movie).expect_err("a movie holds at most its bound of frames");
    assert!(error.to_string().contains("at most"), "the refusal says the bound: {error}");
}

/// A movie **of more bytes than a movie may hold** is refused by name.
///
/// The frame it names is the largest side the format allows, and one of
/// them is more bytes than the movie bound: the answer is the byte bound
/// and nothing is written.
#[test]
fn a_movie_of_too_many_bytes_is_refused() {
    let movie = Movie { width: MAX_VIDEO_SIDE, height: MAX_VIDEO_SIDE, fps: 1, frames: vec![Vec::new()] };
    let error = write(&movie).expect_err("a movie holds at most its bound of bytes");
    assert!(
        error.to_string().contains("at most"),
        "the refusal says the bound of {MAX_VIDEO_BYTES} bytes: {error}"
    );
}

/// A frame **wider than a movie may be** is refused by name.
#[test]
fn a_frame_too_wide_is_refused() {
    let movie = Movie { width: MAX_VIDEO_SIDE + 1, height: 1, fps: 1, frames: vec![Vec::new()] };
    let error = write(&movie).expect_err("a frame is at most the largest side");
    assert!(error.to_string().contains("pixels a side"), "the refusal says what is wrong: {error}");
}

/// Bytes that are **not an MP4** are refused by name.
#[test]
fn bytes_that_are_not_an_mp4_are_refused() {
    let error = read(b"\x1a\x45\xdf\xa3 not an mp4 at all").expect_err("those bytes are not an MP4");
    assert!(
        error.to_string().contains("box") || error.to_string().contains("MP4"),
        "the refusal says what is wrong: {error}"
    );
    let error = read(b"").expect_err("nothing is not an MP4");
    assert!(error.to_string().contains("no brand"), "the refusal says what is wrong: {error}");
    let error = read(b"\x00\x00\x00\x18ftypmp42").expect_err("a file of only a brand has no movie");
    assert!(
        error.to_string().contains("box") || error.to_string().contains("movie"),
        "the refusal says what is wrong: {error}"
    );
}
