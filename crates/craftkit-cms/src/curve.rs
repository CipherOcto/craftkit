//! The **curves**: how the numbers of a space map to light.

/// The most **samples** one curve may hold.
pub const MAX_CMS_CURVE_SAMPLES: usize = 16 * 1024 * 1024;

/// The **curve** of a space.
///
/// A curve is one of three things: the **identity**, a **gamma** — the
/// one number that says how the light falls — or a **table** of
/// samples, which is what a profile with a real tone curve carries.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// The numbers are the light.
    Identity,
    /// The numbers are the light raised to a power.
    Gamma(f64),
    /// The **sRGB** curve: the piecewise one, with its linear part.
    Srgb,
    /// The numbers are a table of samples, from nothing to all of it.
    Table(Vec<f32>),
}

impl Curve {
    /// A number of the space into the **light** it stands for.
    pub fn to_linear(&self, value: f64) -> f64 {
        match self {
            Curve::Identity => value,
            Curve::Gamma(gamma) => {
                if value <= 0.0 {
                    0.0
                } else {
                    value.powf(*gamma)
                }
            }
            Curve::Srgb => {
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            }
            Curve::Table(samples) => {
                if samples.is_empty() {
                    return value;
                }
                let last = samples.len() - 1;
                let scaled = value.clamp(0.0, 1.0) * last as f64;
                let index = scaled.floor() as usize;
                let fraction = scaled - index as f64;
                let low = f64::from(samples.get(index).copied().unwrap_or(0.0));
                let high = f64::from(samples.get(index + 1).copied().unwrap_or(0.0));
                low + (high - low) * fraction
            }
        }
    }

    /// The **light** into a number of the space.
    ///
    /// A light outside the range of the curve is **held at the end of
    /// it**: a curve of a space has no answer beyond its own range,
    /// and the caller is told by the number it gets.
    pub fn to_encoded(&self, value: f64) -> f64 {
        match self {
            Curve::Identity => value,
            Curve::Gamma(gamma) => {
                if *gamma <= 0.0 {
                    return value;
                }
                if value <= 0.0 { 0.0 } else { value.powf(1.0 / gamma) }
            }
            Curve::Srgb => {
                if value <= 0.003_130_8 {
                    value * 12.92
                } else {
                    1.055 * value.powf(1.0 / 2.4) - 0.055
                }
            }
            Curve::Table(samples) => {
                if samples.is_empty() {
                    return value;
                }
                if value <= 0.0 {
                    return f64::from(samples.first().copied().unwrap_or(0.0));
                }
                if value >= 1.0 {
                    return f64::from(samples.last().copied().unwrap_or(0.0));
                }
                // The table is the light a number of the space stands
                // for, so the number is found by walking the table.
                let last = samples.len() - 1;
                let mut index = 0usize;
                while index < last {
                    let low = f64::from(samples.get(index).copied().unwrap_or(0.0));
                    let high = f64::from(samples.get(index + 1).copied().unwrap_or(0.0));
                    if value <= high {
                        let span = high - low;
                        let fraction = if span.abs() < 1e-12 { 0.0 } else { (value - low) / span };
                        return (index as f64 + fraction) / last as f64;
                    }
                    index += 1;
                }
                1.0
            }
        }
    }

    /// Whether the curve is the **identity**.
    pub fn is_identity(&self) -> bool {
        matches!(self, Curve::Identity)
    }
}
