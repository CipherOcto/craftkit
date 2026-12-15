//! The **spaces**: what a colour is in, and how a colour moves from
//! one to another.

use crate::{Curve, Error};

/// The ICC **connection space** illuminant: the D50 white point.
pub const D50: [f64; 3] = [0.9642, 1.0, 0.8249];

/// The **D65** white point, as the chromaticity sRGB and its kin use.
pub const D65_XY: [f64; 2] = [0.3127, 0.3290];

/// A row-major three-by-three matrix.
pub type Matrix3 = [[f64; 3]; 3];

/// A colour in the **XYZ** space: the tristimulus values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xyz(pub [f64; 3]);

/// A colour in the **Lab** space: the lightness and the two chromatic
/// coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lab(pub [f64; 3]);

/// A colour in an **RGB** space: the three numbers of the space, each
/// from nothing to all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub [f64; 3]);

/// A **space**: the primaries, the white point and the curve.
///
/// The primaries are the **XYZ** of the red, the green and the blue of
/// the space; the white point is the **XYZ** of the light the space is
/// relative to; and the curve is how the numbers of the space map to
/// light.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    /// The name of the space.
    pub name: String,
    /// The XYZ of the red primary.
    pub red: Xyz,
    /// The XYZ of the green primary.
    pub green: Xyz,
    /// The XYZ of the blue primary.
    pub blue: Xyz,
    /// The XYZ of the white point.
    pub white: Xyz,
    /// The curve from the numbers of the space to the light.
    pub curve: Curve,
}

impl Space {
    /// The **sRGB** space: the one the tree draws in.
    pub fn srgb() -> Space {
        Space {
            name: "sRGB".to_string(),
            red: Xyz([0.4124, 0.2126, 0.0193]),
            green: Xyz([0.3576, 0.7152, 0.1192]),
            blue: Xyz([0.1805, 0.0722, 0.9505]),
            white: Xyz([0.95047, 1.0, 1.08883]),
            curve: Curve::Srgb,
        }
    }

    /// The **Adobe RGB** space.
    pub fn adobe_rgb() -> Space {
        Space {
            name: "Adobe RGB".to_string(),
            red: Xyz([0.6097, 0.3111, 0.0195]),
            green: Xyz([0.2053, 0.6257, 0.0607]),
            blue: Xyz([0.1492, 0.0632, 0.7447]),
            white: Xyz([0.95047, 1.0, 1.08883]),
            curve: Curve::Gamma(563.0 / 256.0),
        }
    }

    /// The **matrix** that takes the numbers of the space to **XYZ**.
    pub fn to_xyz_matrix(&self) -> Result<Matrix3, Error> {
        let matrix = [
            [self.red.0[0], self.green.0[0], self.blue.0[0]],
            [self.red.0[1], self.green.0[1], self.blue.0[1]],
            [self.red.0[2], self.green.0[2], self.blue.0[2]],
        ];
        if invert(&matrix).is_none() {
            return Err(Error::Malformed(format!("the primaries of {} are not a space", self.name)));
        }
        Ok(matrix)
    }

    /// A colour of the space into **XYZ**.
    pub fn to_xyz(&self, colour: Rgb) -> Result<Xyz, Error> {
        let matrix = self.to_xyz_matrix()?;
        let linear = [
            self.curve.to_linear(colour.0[0]),
            self.curve.to_linear(colour.0[1]),
            self.curve.to_linear(colour.0[2]),
        ];
        Ok(Xyz(apply(&matrix, linear)))
    }

    /// A colour of **XYZ** into the space.
    ///
    /// A colour that the space cannot make is **reported**: the answer
    /// is the error, and not a colour that was clamped into range.
    pub fn from_xyz(&self, colour: Xyz) -> Result<Rgb, Error> {
        let matrix = self.to_xyz_matrix()?;
        let Some(inverse) = invert(&matrix) else {
            return Err(Error::Malformed(format!("the primaries of {} are not a space", self.name)));
        };
        let linear = apply(&inverse, colour.0);
        if linear.iter().any(|value| *value < -1e-6 || *value > 1.0 + 1e-6) {
            return Err(Error::OutOfGamut { space: self.name.clone() });
        }
        Ok(Rgb([
            self.curve.to_encoded(linear[0]),
            self.curve.to_encoded(linear[1]),
            self.curve.to_encoded(linear[2]),
        ]))
    }

    /// Whether a colour is **inside** the space.
    pub fn contains(&self, colour: Xyz) -> bool {
        self.from_xyz(colour).is_ok()
    }
}

/// A colour of **XYZ** into **Lab**, relative to a white point.
pub fn xyz_to_lab(colour: Xyz, white: Xyz) -> Lab {
    let fx = lab_f(colour.0[0] / white.0[0]);
    let fy = lab_f(colour.0[1] / white.0[1]);
    let fz = lab_f(colour.0[2] / white.0[2]);
    Lab([116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)])
}

/// A colour of **Lab** into **XYZ**, relative to a white point.
pub fn lab_to_xyz(colour: Lab, white: Xyz) -> Xyz {
    let fy = (colour.0[0] + 16.0) / 116.0;
    let fx = fy + colour.0[1] / 500.0;
    let fz = fy - colour.0[2] / 200.0;
    Xyz([lab_finv(fx) * white.0[0], lab_finv(fy) * white.0[1], lab_finv(fz) * white.0[2]])
}

/// The `f` of the Lab standard.
fn lab_f(value: f64) -> f64 {
    const EPSILON: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    if value > EPSILON { value.cbrt() } else { (KAPPA * value + 16.0) / 116.0 }
}

/// The `f` of the Lab standard, put back.
fn lab_finv(value: f64) -> f64 {
    const EPSILON: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    let cube = value * value * value;
    if cube > EPSILON { cube } else { (116.0 * value - 16.0) / KAPPA }
}

/// A matrix times a vector.
pub fn apply(matrix: &Matrix3, vector: [f64; 3]) -> [f64; 3] {
    [
        matrix[0][0] * vector[0] + matrix[0][1] * vector[1] + matrix[0][2] * vector[2],
        matrix[1][0] * vector[0] + matrix[1][1] * vector[1] + matrix[1][2] * vector[2],
        matrix[2][0] * vector[0] + matrix[2][1] * vector[1] + matrix[2][2] * vector[2],
    ]
}

/// The **inverse** of a matrix, when it has one.
pub fn invert(matrix: &Matrix3) -> Option<Matrix3> {
    let determinant = matrix[0][0] * (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1])
        - matrix[0][1] * (matrix[1][0] * matrix[2][2] - matrix[1][2] * matrix[2][0])
        + matrix[0][2] * (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]);
    if !determinant.is_finite() || determinant.abs() < 1e-12 {
        return None;
    }
    let inverse = 1.0 / determinant;
    Some([
        [
            (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1]) * inverse,
            (matrix[0][2] * matrix[2][1] - matrix[0][1] * matrix[2][2]) * inverse,
            (matrix[0][1] * matrix[1][2] - matrix[0][2] * matrix[1][1]) * inverse,
        ],
        [
            (matrix[1][2] * matrix[2][0] - matrix[1][0] * matrix[2][2]) * inverse,
            (matrix[0][0] * matrix[2][2] - matrix[0][2] * matrix[2][0]) * inverse,
            (matrix[0][2] * matrix[1][0] - matrix[0][0] * matrix[1][2]) * inverse,
        ],
        [
            (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]) * inverse,
            (matrix[0][1] * matrix[2][0] - matrix[0][0] * matrix[2][1]) * inverse,
            (matrix[0][0] * matrix[1][1] - matrix[0][1] * matrix[1][0]) * inverse,
        ],
    ])
}

/// The **matrix** that adapts a colour from one white point to another.
///
/// The Bradford cone response matrix, published by Lam (1985), is the
/// one the ICC specification names: the colour is taken into the cone
/// response, the cone response of the white point it is in is taken
/// along with it, and the two are scaled into each other.
pub fn bradford(from: Xyz, to: Xyz) -> Option<Matrix3> {
    const BRADFORD: Matrix3 =
        [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];
    let inverse = invert(&BRADFORD)?;
    let source = apply(&BRADFORD, from.0);
    let target = apply(&BRADFORD, to.0);
    let scale = [target[0] / source[0], target[1] / source[1], target[2] / source[2]];
    let mut diagonal = [[0.0; 3]; 3];
    for index in 0..3 {
        diagonal[index][index] = scale[index];
    }
    Some(multiply(&multiply(&inverse, &diagonal), &BRADFORD))
}

/// A matrix times a matrix.
fn multiply(a: &Matrix3, b: &Matrix3) -> Matrix3 {
    let mut out = [[0.0; 3]; 3];
    for (row, values) in out.iter_mut().enumerate() {
        for (column, value) in values.iter_mut().enumerate() {
            *value = a[row][0] * b[0][column] + a[row][1] * b[1][column] + a[row][2] * b[2][column];
        }
    }
    out
}
