//! The **colour spaces** and the **ICC profiles**.
//!
//! The profiles the tests build are built **here**, in the test: the
//! tree carries no assets of any kind, and a test that brought its own
//! profile would break that rule.

use craftkit_cms::{
    ColorSpace, Curve, D50, Intent, MAX_CMS_CURVE_SAMPLES, MAX_CMS_PROFILE_BYTES, MAX_CMS_TAGS, Pcs,
    ProfileClass, Rgb, Space, Xyz, lab_to_xyz, read_profile, xyz_to_lab,
};

/// A **tag** of a profile: a signature and its bytes.
struct Tag {
    signature: [u8; 4],
    data: Vec<u8>,
}

/// An **XYZ tag**: the type, then three s15Fixed16 numbers.
fn xyz_tag(x: f64, y: f64, z: f64) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"XYZ ");
    out.extend_from_slice(&[0u8; 4]);
    for value in [x, y, z] {
        out.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
    }
    out
}

/// A **curve tag**: the type, then the samples.
fn curve_tag(samples: &[u16]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"curv");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&(samples.len() as u32).to_be_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// A **text tag**: the old `desc` kind.
fn desc_tag(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"desc");
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    out.extend_from_slice(&[0u8; 82]);
    out
}

/// An **ICC profile** with those tags.
fn a_profile(space: u32, pcs: u32, tags: &[Tag]) -> Vec<u8> {
    let table_at = 132usize;
    let payload_at = table_at + tags.len() * 12;
    let mut body: Vec<u8> = Vec::new();
    let mut table: Vec<u8> = Vec::new();
    for tag in tags {
        let at = payload_at + body.len();
        table.extend_from_slice(&tag.signature);
        table.extend_from_slice(&(at as u32).to_be_bytes());
        table.extend_from_slice(&(tag.data.len() as u32).to_be_bytes());
        body.extend_from_slice(&tag.data);
    }
    let mut out = Vec::new();
    let total = 132 + table.len() + body.len();
    out.extend_from_slice(&(total as u32).to_be_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&[4, 48, 0, 0]);
    out.extend_from_slice(b"mntr");
    out.extend_from_slice(&space.to_be_bytes());
    out.extend_from_slice(&pcs.to_be_bytes());
    out.extend_from_slice(&[0u8; 12]);
    out.extend_from_slice(b"acsp");
    // The bytes from the signature to the intent: the platform, the
    // flags, the maker and the model.
    out.extend_from_slice(&[0u8; 24]);
    // The **intent**: the rendering intent of the profile.
    out.extend_from_slice(&1u32.to_be_bytes());
    // The illuminant, and the rest of the header.
    out.extend_from_slice(&[0u8; 60]);
    assert_eq!(out.len(), 128);
    out.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&body);
    out
}

#[test]
fn a_profile_is_read_and_described() {
    let bytes = a_profile(
        u32::from_be_bytes(*b"RGB "),
        u32::from_be_bytes(*b"XYZ "),
        &[
            Tag { signature: *b"desc", data: desc_tag("A display") },
            Tag { signature: *b"wtpt", data: xyz_tag(0.9642, 1.0, 0.8249) },
            Tag { signature: *b"rXYZ", data: xyz_tag(0.4360, 0.2225, 0.0139) },
            Tag { signature: *b"gXYZ", data: xyz_tag(0.3851, 0.7169, 0.0971) },
            Tag { signature: *b"bXYZ", data: xyz_tag(0.1431, 0.0606, 0.7141) },
            Tag { signature: *b"rTRC", data: curve_tag(&[0, 65535]) },
            Tag { signature: *b"gTRC", data: curve_tag(&[0, 65535]) },
            Tag { signature: *b"bTRC", data: curve_tag(&[0, 65535]) },
        ],
    );
    let profile = read_profile(&bytes).expect("the profile is one this crate reads");
    assert_eq!(profile.version, (4, 48));
    assert_eq!(profile.class, ProfileClass::Display);
    assert_eq!(profile.color_space, ColorSpace::Rgb);
    assert_eq!(profile.pcs, Pcs::Xyz);
    assert_eq!(profile.intent, Intent::RelativeColorimetric);
    assert_eq!(profile.description, "A display");
    assert!(profile.matrix.is_some(), "the matrix");
    assert!(profile.curves.is_some(), "the curves: {:?}", profile.curves);
    let space = profile.space().expect("the profile makes a space");
    assert_eq!(space.name, "A display");
}

#[test]
fn a_profile_that_is_not_one_is_refused() {
    let bytes = b"this is not an ICC profile at all, not even close";
    assert!(read_profile(bytes).is_err());
}

#[test]
fn a_profile_that_ends_early_is_refused() {
    let bytes = a_profile(u32::from_be_bytes(*b"RGB "), u32::from_be_bytes(*b"XYZ "), &[]);
    assert_eq!(read_profile(&bytes[..64]).expect_err("the file is refused"), craftkit_cms::Error::Truncated);
}

#[test]
fn the_bounds_of_the_crate_are_the_bounds_it_publishes() {
    assert_eq!(MAX_CMS_PROFILE_BYTES, 64 * 1024 * 1024);
    assert_eq!(MAX_CMS_TAGS, 4096);
    assert_eq!(MAX_CMS_CURVE_SAMPLES, 16 * 1024 * 1024);
}

#[test]
fn a_colour_in_a_space_converts_into_another_space_and_back() {
    let srgb = Space::srgb();
    let adobe = Space::adobe_rgb();
    let colour = Rgb([0.2, 0.4, 0.6]);
    let xyz = srgb.to_xyz(colour).expect("the colour is inside sRGB");
    let other = adobe.from_xyz(xyz).expect("the colour is inside Adobe RGB");
    let back = adobe.to_xyz(other).expect("the colour is inside Adobe RGB");
    for index in 0..3 {
        assert!(
            (back.0[index] - xyz.0[index]).abs() < 1e-9,
            "the round trip moved: {} and {}",
            back.0[index],
            xyz.0[index]
        );
    }
}

#[test]
fn a_colour_outside_the_gamut_is_reported_and_not_clamped() {
    let srgb = Space::srgb();
    // A green far outside sRGB: its Y is far above the white point.
    let outside = Xyz([0.0, 4.0, 0.0]);
    match srgb.from_xyz(outside) {
        Err(craftkit_cms::Error::OutOfGamut { space }) => assert_eq!(space, "sRGB"),
        other => panic!("the colour is reported, not clamped: {other:?}"),
    }
    assert!(!srgb.contains(outside));
    assert!(srgb.contains(Xyz([0.5, 0.5, 0.5])));
}

#[test]
fn a_colour_converts_into_lab_and_back() {
    let srgb = Space::srgb();
    let xyz = srgb.to_xyz(Rgb([0.3, 0.5, 0.7])).expect("the colour is inside sRGB");
    let lab = xyz_to_lab(xyz, Xyz(D50));
    let back = lab_to_xyz(lab, Xyz(D50));
    for index in 0..3 {
        assert!((back.0[index] - xyz.0[index]).abs() < 1e-9);
    }
    assert!(lab.0[0] >= 0.0 && lab.0[0] <= 100.0);
}

#[test]
fn the_curves_of_the_spaces_are_the_ones_the_formulas_say() {
    let srgb = Curve::Srgb;
    assert!((srgb.to_linear(0.0) - 0.0).abs() < 1e-12);
    assert!((srgb.to_linear(1.0) - 1.0).abs() < 1e-12);
    assert!((srgb.to_linear(0.5) - 0.2140).abs() < 1e-3);
    assert!((srgb.to_encoded(0.2140) - 0.5).abs() < 1e-3);
    assert!(Curve::Identity.is_identity());
    assert!((Curve::Gamma(2.0).to_linear(0.5) - 0.25).abs() < 1e-12);
}

#[test]
fn a_colour_space_is_named_by_its_signature() {
    assert_eq!(ColorSpace::of(u32::from_be_bytes(*b"RGB ")), ColorSpace::Rgb);
    assert_eq!(ColorSpace::of(u32::from_be_bytes(*b"CMYK")), ColorSpace::Cmyk);
    assert_eq!(ColorSpace::of(u32::from_be_bytes(*b"GRAY")), ColorSpace::Gray);
    assert_eq!(ColorSpace::of(u32::from_be_bytes(*b"3CLR")), ColorSpace::Color(3));
    assert_eq!(ColorSpace::Rgb.channels(), 3);
    assert_eq!(ColorSpace::Cmyk.channels(), 4);
}
