//! The **price table**: what a generation costs, as data.
//!
//! An artist's IDE asks a provider what a generation will cost **before**
//! it is asked for. The upstream asks a service over the network; the tree
//! makes no outbound call and holds no credential, so the price is a
//! **table the kit carries** — rows of data — and the estimate is a
//! multiplication over a row.
//!
//! # The table
//!
//! One row is a [`ModelPrice`]: the model's name, what it makes (`image`,
//! `video`, `audio` or `splat`), what one **unit** of it is (`image`,
//! `second` or `generation`), what that unit costs in cents of a dollar,
//! and the most units one generation may ask for.
//!
//! # The rules
//!
//! - **A model the table has no price for is refused by name.** There is
//!   no default price and no zero: a generation whose cost nobody knows is
//!   a generation nobody should start.
//! - **A number of units outside the row's bounds is refused rather than
//!   clamped.** A caller that asked for a hundred images of a model that
//!   is charged for sixteen has said something wrong, and it should hear
//!   about it.
//! - **The table is data somebody keeps current.** This crate does not
//!   fetch it and does not guess it; the rows below are the tree's own,
//!   and a row is changed by changing this file.

/// One row of the **price table**: a model, what it makes, and what one
/// unit of it costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelPrice {
    /// The model's name.
    pub model: &'static str,
    /// What it makes: `image`, `video`, `audio` or `splat`.
    pub kind: &'static str,
    /// What one unit is: `image`, `second` or `generation`.
    pub unit: &'static str,
    /// What one unit costs, in hundredths of a dollar (cents).
    pub cents: u64,
    /// The most units one generation of this model may ask for.
    pub max_units: u64,
}

/// The **price table** the kit carries.
///
/// The rows are the tree's own: the models are named after what they make
/// and how fast they are, and the prices are the table's to keep current.
pub const PRICES: &[ModelPrice] = &[
    ModelPrice { model: "image.fast", kind: "image", unit: "image", cents: 2, max_units: 16 },
    ModelPrice { model: "image.standard", kind: "image", unit: "image", cents: 4, max_units: 16 },
    ModelPrice { model: "image.high", kind: "image", unit: "image", cents: 8, max_units: 8 },
    ModelPrice { model: "video.fast", kind: "video", unit: "second", cents: 3, max_units: 60 },
    ModelPrice { model: "video.standard", kind: "video", unit: "second", cents: 6, max_units: 60 },
    ModelPrice { model: "audio.standard", kind: "audio", unit: "second", cents: 1, max_units: 120 },
    ModelPrice { model: "splat.standard", kind: "splat", unit: "generation", cents: 40, max_units: 1 },
];

impl ModelPrice {
    /// The row for a model, and `None` when the table has no price for it.
    pub fn lookup(model: &str) -> Option<&'static ModelPrice> {
        PRICES.iter().find(|row| row.model == model)
    }

    /// Whether this model is counted in **seconds** rather than in
    /// generations.
    pub fn counted_in_seconds(&self) -> bool {
        self.unit == "second"
    }

    /// What a generation of that many units costs, in cents.
    ///
    /// A number of units outside the row's bounds is refused by name and
    /// not clamped: there is no generation of zero units and none longer
    /// than the row says.
    pub fn estimate(&self, units: u64) -> Result<u64, String> {
        if units == 0 || units > self.max_units {
            return Err(format!(
                "a `{}` generation is 1 to {} {} long, and this one is {units}",
                self.model, self.max_units, self.unit
            ));
        }
        self.cents.checked_mul(units).ok_or_else(|| {
            format!(
                "the price of `{}` for {units} {}s is larger than the table can say",
                self.model, self.unit
            )
        })
    }
}
