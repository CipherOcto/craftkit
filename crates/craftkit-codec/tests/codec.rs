//! The **audio codecs**: the QOA codec and the ADPCM family.
//!
//! Every stream the tests build is built **here**, in the test: the
//! tree carries no artwork of any kind, and a test that brought its
//! own sound would break that rule.

use craftkit_codec::{
    Error, MAX_ADPCM_CHANNELS, MAX_QOA_CHANNELS, MAX_QOA_FRAME_SAMPLES,
    adpcm::{ima, ms, yamaha},
    decode_qoa, encode_qoa,
};

#[test]
fn a_qoa_file_is_written_and_read_back() {
    let channels = vec![vec![10i16, 20, 30, 40], vec![-10, -20, -30, -40]];
    let bytes = encode_qoa(44100, &channels).expect("the samples are ones this crate writes");
    assert_eq!(&bytes[0..4], b"qoaf");
    let qoa = decode_qoa(&bytes).expect("the file is one this crate reads");
    assert_eq!(qoa.sample_rate, 44100);
    assert_eq!(qoa.channels.len(), 2);
    // QOA is a **lossy** codec: the codes are three bits a sample, and
    // the round trip is close and not exact.
    for (back, wanted) in qoa.channels.iter().zip(channels.iter()) {
        assert_eq!(back.len(), wanted.len());
        let worst = back
            .iter()
            .zip(wanted.iter())
            .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
            .max()
            .unwrap_or(0);
        assert!(worst < 100, "the codes are three bits a sample: {worst}");
    }
}

#[test]
fn a_qoa_file_of_one_channel_is_written_and_read_back() {
    let channels = vec![vec![0i16, 1, 2, 3, 4, 5]];
    let bytes = encode_qoa(8000, &channels).expect("the samples are ones this crate writes");
    let qoa = decode_qoa(&bytes).expect("the file is one this crate reads");
    assert_eq!(qoa.channels.len(), 1);
    let back = &qoa.channels[0];
    assert_eq!(back.len(), channels[0].len());
    let worst = back
        .iter()
        .zip(channels[0].iter())
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap_or(0);
    assert!(worst < 100, "the codes are three bits a sample: {worst}");
}

#[test]
fn a_qoa_file_that_is_not_one_is_refused() {
    let bytes = b"this is not a QOA file at all";
    assert!(matches!(decode_qoa(bytes), Err(Error::Malformed(_))));
}

#[test]
fn a_qoa_streaming_file_is_refused() {
    let mut bytes = b"qoaf".to_vec();
    bytes.extend_from_slice(&0u32.to_be_bytes());
    bytes.extend_from_slice(&[0u8; 16]);
    assert!(matches!(decode_qoa(&bytes), Err(Error::Unsupported(_))));
}

#[test]
fn a_qoa_file_with_too_many_channels_is_refused() {
    let channels = vec![vec![0i16]; MAX_QOA_CHANNELS + 1];
    assert!(matches!(encode_qoa(44100, &channels), Err(Error::InvalidInput(_))));
}

#[test]
fn a_qoa_file_with_channels_of_different_lengths_is_refused() {
    let channels = vec![vec![0i16; 4], vec![0i16; 3]];
    assert!(matches!(encode_qoa(44100, &channels), Err(Error::InvalidInput(_))));
}

#[test]
fn the_bounds_of_the_codec_are_the_bounds_it_publishes() {
    assert_eq!(MAX_QOA_CHANNELS, 8);
    assert_eq!(MAX_QOA_FRAME_SAMPLES, 5120);
    assert_eq!(MAX_ADPCM_CHANNELS, 8);
}

#[test]
fn the_ima_blocks_are_written_and_read_back() {
    // A block of 256 bytes holds 505 samples a channel.
    let samples: Vec<i16> = (0..505).map(|index| (index as i16) * 3 - 700).collect();
    let bytes = ima::encode(&samples, 1, 256).expect("the samples are ones this crate writes");
    assert_eq!(bytes.len(), 256);
    let back = ima::decode(&bytes, 1, 256).expect("the block is one this crate reads");
    assert_eq!(back.len(), 505);
    assert_eq!(back[0], samples[0]);
    // The codes are four bits a sample, so the round trip is close and
    // not exact.
    let worst = back
        .iter()
        .zip(samples.iter())
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap_or(0);
    assert!(worst < 400, "the codes are four bits a sample: {worst}");
}

#[test]
fn the_ima_layout_is_the_one_the_format_says() {
    assert_eq!(ima::samples_per_block(256, 1), Some(505));
    assert_eq!(ima::samples_per_block(512, 2), Some(505));
    assert_eq!(ima::samples_per_block(4, 1), None);
    assert_eq!(ima::samples_per_block(100, 0), None);
    assert_eq!(ima::samples_per_block(258, 2), None);
}

#[test]
fn silence_stays_silent_in_the_ima_codec() {
    let samples = vec![0i16; 505];
    let bytes = ima::encode(&samples, 1, 256).expect("the samples are ones this crate writes");
    let back = ima::decode(&bytes, 1, 256).expect("the block is one this crate reads");
    assert!(back.iter().all(|sample| *sample == 0));
}

#[test]
fn the_microsoft_blocks_are_written_and_read_back() {
    // A block of 256 bytes holds 500 samples a channel.
    let samples: Vec<i16> = (0..500).map(|index| (index as i16) * 2 - 400).collect();
    let bytes = ms::encode(&samples, 1, 256).expect("the samples are ones this crate writes");
    assert_eq!(bytes.len(), 256);
    let back = ms::decode(&bytes, 1, 256).expect("the block is one this crate reads");
    assert_eq!(back.len(), 500);
    assert_eq!(back[0], samples[0]);
    assert_eq!(back[1], samples[1]);
}

#[test]
fn the_microsoft_layout_is_the_one_the_format_says() {
    assert_eq!(ms::samples_per_block(256, 1), Some(500));
    assert_eq!(ms::samples_per_block(512, 2), Some(500));
    assert_eq!(ms::samples_per_block(7, 1), None);
    assert_eq!(ms::samples_per_block(100, 3), None);
}

#[test]
fn the_microsoft_coefficients_are_the_seven_of_the_format() {
    assert_eq!(ms::COEFFICIENTS.len(), 7);
    assert_eq!(ms::COEFFICIENTS[0], (256, 0));
    assert_eq!(ms::COEFFICIENTS[6], (392, -232));
}

#[test]
fn a_microsoft_block_with_a_bad_predictor_is_refused() {
    let mut block = vec![0u8; 64];
    block[0] = 7;
    assert!(ms::decode_block(&block, 1, &mut Vec::new()).is_err());
}

#[test]
fn the_yamaha_stream_is_written_and_read_back() {
    let samples: Vec<i16> = (0..64).map(|index| (index as i16) * 4 - 100).collect();
    let bytes = yamaha::encode(&samples, 1).expect("the samples are ones this crate writes");
    assert_eq!(bytes.len(), 32);
    let back = yamaha::decode(&bytes, 1).expect("the stream is one this crate reads");
    assert_eq!(back.len(), 64);
    let worst = back
        .iter()
        .zip(samples.iter())
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap_or(0);
    assert!(worst < 400, "the codes are four bits a sample: {worst}");
}

#[test]
fn the_yamaha_channel_count_is_checked() {
    assert!(yamaha::decode(&[0], 0).is_err());
    assert!(yamaha::decode(&[0], 3).is_err());
    assert!(yamaha::encode(&[0], 3).is_err());
    assert!(yamaha::encode(&[0, 0, 0], 2).is_err());
}

#[test]
fn the_ima_channel_count_is_checked() {
    assert!(ima::samples_per_block(256, 0).is_none());
    assert!(ima::samples_per_block(256, 9).is_none());
}
