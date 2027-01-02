//! The **convolution** of a sound with a response: the sound heard
//! through the thing that answered it.

use craftkit_audio::{Error, MAX_CONVOLVE_FRAMES, convolve};

/// `len` samples of silence with a click of `level` at `at`.
fn click(len: usize, at: usize, level: f32) -> Vec<f32> {
    let mut out = vec![0.0_f32; len];
    if let Some(slot) = out.get_mut(at) {
        *slot = level;
    }
    out
}

/// A click through a response that answers once, later, is a click at
/// the sum of the two places, at the product of the two levels.
#[test]
fn a_click_through_a_later_click_is_a_click_later() {
    let sound = click(100, 10, 0.5);
    let impulse = click(50, 20, 0.8);
    let answer = convolve(&sound, 1, &impulse, 1).expect("the convolution is made");
    assert_eq!(answer.len(), 149, "the response answers past the end of the sound");
    let loudest = answer
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .map(|(at, _)| at)
        .expect("there is a loudest sample");
    assert_eq!(loudest, 30);
    assert!((answer[30] - 0.4).abs() < 1e-5, "{}", answer[30]);
    assert!(answer[..30].iter().all(|value| value.abs() < 1e-5));
    assert!(answer[31..].iter().all(|value| value.abs() < 1e-5));
}

/// A response of an impulse is the sound itself, one frame longer of
/// nothing to answer.
#[test]
fn a_response_of_an_impulse_is_the_sound_itself() {
    let sound: Vec<f32> = (0..64).map(|i| (i as f32 * 0.1).sin()).collect();
    let impulse = vec![1.0_f32];
    let answer = convolve(&sound, 1, &impulse, 1).expect("the convolution is made");
    assert_eq!(answer.len(), 64);
    for (one, two) in sound.iter().zip(&answer) {
        assert!((one - two).abs() < 1e-5, "{one} against {two}");
    }
}

/// Each channel is convolved with its own channel of the response, and
/// a mono response answers on every channel of the sound.
#[test]
fn a_stereo_sound_keeps_its_channels() {
    let sound = vec![1.0, 0.0, 0.0, 1.0];
    let impulse = vec![2.0, 3.0];
    let answer = convolve(&sound, 2, &impulse, 1).expect("the convolution is made");
    assert_eq!(answer.len(), 6);
    // Channel 0: 2 3 0. Channel 1: 0 2 3.
    assert!((answer[0] - 2.0).abs() < 1e-5);
    assert!(answer[1].abs() < 1e-5);
    assert!((answer[2] - 3.0).abs() < 1e-5);
    assert!((answer[3] - 2.0).abs() < 1e-5);
    assert!(answer[4].abs() < 1e-5);
    assert!((answer[5] - 3.0).abs() < 1e-5);
}

/// A sound or a response with no frames has no answer, and a
/// convolution past its bound is refused by name.
#[test]
fn what_is_not_a_convolution_is_empty_or_refused() {
    assert!(convolve(&[], 1, &[1.0], 1).expect("the empty sound is empty").is_empty());
    assert!(convolve(&[1.0], 1, &[], 1).expect("the empty response is empty").is_empty());
    let long = vec![0.0_f32; MAX_CONVOLVE_FRAMES];
    let refused = convolve(&long, 1, &[1.0, 1.0], 1).expect_err("the convolution is too long");
    assert_eq!(refused, Error::ConvolveTooLong { frames: MAX_CONVOLVE_FRAMES + 1 });
}
