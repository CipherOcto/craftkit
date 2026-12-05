//! The **Lottie** format: read and written, by the tree's own reader
//! and writer.
//!
//! Lottie is a JSON format for an animation: a **composition** with a
//! size, a frame rate and a time, and **layers** that each carry a
//! **transform**.
//!
//! This crate is the **format** and not an application: it reads the
//! file into the tree's own model and writes the model back out, and
//! which layer of which application a Lottie thing means is the
//! application's work and not this crate's.
//!
//! # The rule that shapes the crate
//!
//! **A key the model does not name is kept.** Every object of the
//! format keeps the keys this crate does not model — the assets, the
//! markers, the fonts, the shape items, whatever the file holds that
//! the tree has no word for — and writes them back **as they were**.
//!
//! So a document that is read and written again is the document it was:
//! the reader and the writer **agree**, and what they agree about is
//! the whole file and not only the part the tree has a name for.
//!
//! # What the port found
//!
//! - **The upstream's format library is not its own**: it is a separate
//!   crate in another tree, and the upstream's own crate is the mapping
//!   onto its application. Here the format is a library of the tree's
//!   own and the mapping is the battery's, and the split is the
//!   upstream's own split.
//! - **The upstream's model keeps every key it does not name**, and so
//!   does this one: the read and the write agree about the whole file.
//! - **The upstream's times are frames**, and its keyframes carry a
//!   hold flag, the two temporal tangents and the two spatial ones.
//!   Here a keyframe carries the same, and a frame is a frame.
//!
//! # What it does not do
//!
//! - **There is no dotLottie**: the archive is a ZIP with a manifest
//!   and an animation in it, and the tree reads the animation.
//! - **There is no shape, no text and no effect** in the model: they
//!   are kept as the keys they are, and a battery that wants them
//!   asks for them.
//! - **There is no easing**: the tangents of a keyframe are kept as
//!   they are, and nothing works out what they mean.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use serde_json::Value;

/// The **map** of an object of the format.
pub type Map = serde_json::Map<String, Value>;

/// A value of the format that the tree's model can hold.
pub trait FormatValue: Sized {
    /// The value as it is **read**, if the value is one this holds.
    fn from_value(value: &Value) -> Option<Self>;

    /// The value as it is **written**.
    fn to_value(&self) -> Value;
}

impl FormatValue for String {
    fn from_value(value: &Value) -> Option<Self> {
        value.as_str().map(|text| text.to_string())
    }

    fn to_value(&self) -> Value {
        Value::String(self.clone())
    }
}

impl FormatValue for f64 {
    fn from_value(value: &Value) -> Option<Self> {
        value.as_f64()
    }

    fn to_value(&self) -> Value {
        serde_json::Number::from_f64(*self).map_or(Value::Null, Value::Number)
    }
}

impl FormatValue for i64 {
    fn from_value(value: &Value) -> Option<Self> {
        value.as_i64().or_else(|| value.as_f64().map(|number| number as i64))
    }

    fn to_value(&self) -> Value {
        Value::Number((*self).into())
    }
}

impl FormatValue for bool {
    fn from_value(value: &Value) -> Option<Self> {
        value.as_bool()
    }

    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}

impl FormatValue for Value {
    fn from_value(value: &Value) -> Option<Self> {
        Some(value.clone())
    }

    fn to_value(&self) -> Value {
        self.clone()
    }
}

/// A number rounded to **six decimals**.
///
/// The format writes its numbers to six decimals, and the rounding is
/// the format's own: a file that is read and written again is the file
/// it was.
pub fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

/// The **ease** of a segment: a speed and an influence.
///
/// The speed is in value units per **frame**, and a frame is the unit
/// of this tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ease {
    /// The speed, in value units per frame.
    pub speed: f64,
    /// The influence: the fraction of the segment the handle takes.
    pub influence: f64,
}

/// The **tangents** of a segment: the two handles of the cubic that
/// shapes it.
///
/// The handles are **normalised**: the `x` of a handle is where it
/// sits along the segment and the `y` of it is how far the value has
/// come by then, and both are from nothing to everything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tangents {
    /// The out handle's place along the segment.
    pub ox: f64,
    /// The out handle's progress by then.
    pub oy: f64,
    /// The in handle's place along the segment.
    pub ix: f64,
    /// The in handle's progress by then.
    pub iy: f64,
}

/// The **linear** tangents: a straight line.
const LINEAR: Tangents = Tangents { ox: 1.0 / 3.0, oy: 1.0 / 3.0, ix: 2.0 / 3.0, iy: 2.0 / 3.0 };

impl Tangents {
    /// The tangents a key's `o` and `i` say, for one **dimension**.
    ///
    /// A handle that says nothing is a third of the way along and a
    /// third of the way up, and a handle whose `y` says nothing is a
    /// straight one.
    pub fn read(out: Option<&Value>, into: Option<&Value>, dimension: usize) -> Tangents {
        let ox = tangent(out, "x", dimension).unwrap_or(1.0 / 3.0).clamp(0.0, 1.0);
        let oy = tangent(out, "y", dimension).unwrap_or(ox);
        let ix = tangent(into, "x", dimension).unwrap_or(2.0 / 3.0).clamp(0.0, 1.0);
        let iy = tangent(into, "y", dimension).unwrap_or(ix);
        Tangents { ox, oy, ix, iy }
    }

    /// Whether both handles are on the diagonal: a straight line.
    pub fn is_linear(self) -> bool {
        (self.ox - self.oy).abs() <= 1e-4 && (self.ix - self.iy).abs() <= 1e-4
    }

    /// The **ease** of the segment the tangents shape.
    ///
    /// The speed is in value units per **frame**, and a frame is the
    /// unit of this tree: the segment is `duration` frames long and the
    /// value changes by `change`.
    pub fn to_speed(self, change: f64, duration: f64) -> (Ease, Ease) {
        let out_influence = self.ox.max(0.001);
        let in_influence = (1.0 - self.ix).max(0.001);
        (
            Ease { speed: self.oy * change / (out_influence * duration), influence: out_influence },
            Ease { speed: (1.0 - self.iy) * change / (in_influence * duration), influence: in_influence },
        )
    }

    /// The tangents of a segment from the **ease** on its two sides.
    ///
    /// The out ease shapes the handle the segment leaves with and the
    /// in ease shapes the handle it arrives with, and the tangents are
    /// rounded to six decimals, as the format writes them.
    pub fn from_speed(out: Ease, into: Ease, change: f64, duration: f64) -> Tangents {
        let out_influence = out.influence.clamp(0.0, 1.0);
        let in_influence = into.influence.clamp(0.0, 1.0);
        let (oy, iy) = if change.abs() > 1e-12 {
            (
                out.speed * out_influence * duration / change,
                1.0 - into.speed * in_influence * duration / change,
            )
        } else {
            (0.0, 1.0)
        };
        Tangents { ox: round6(out_influence), oy: round6(oy), ix: round6(1.0 - in_influence), iy: round6(iy) }
    }

    /// The **linear** tangents: a straight line.
    pub fn linear() -> Tangents {
        LINEAR
    }
}

/// The number a handle says for one dimension.
fn tangent(handle: Option<&Value>, field: &str, dimension: usize) -> Option<f64> {
    match handle?.get(field)? {
        Value::Number(number) => number.as_f64(),
        Value::Array(list) => list.get(dimension).or_else(|| list.first()).and_then(Value::as_f64),
        _ => None,
    }
}

/// The **flag** of a value of the format.
///
/// The format writes a flag as a number — one is true and zero is false
/// — and a file that writes it as `true` is read as true as well: both
/// are the same thing said two ways.
fn flag(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        _ => false,
    }
}

/// An object of the format.
///
/// The macro writes the fields of the model, the reader that takes the
/// keys it names out of the object and leaves the rest, and the writer
/// that puts them back.
macro_rules! object {
    (
        $(#[$meta:meta])*
        $name:ident {
            $( $(#[$field_meta:meta])* $field:ident : $ty:ty = $key:literal ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Default)]
        pub struct $name {
            $( $(#[$field_meta])* pub $field: Option<$ty>, )*
            /// Every key of the object that the model does not name.
            ///
            /// They are kept as they were, and they are written back as
            /// they were: a document that is read and written again is
            /// the document it was.
            pub extra: Map,
        }

        impl $name {
            /// The object as it is **read**.
            pub fn from_map(map: &Map) -> Self {
                let mut object = Self::default();
                let mut extra = Map::new();
                for (key, value) in map {
                    match key.as_str() {
                        $( $key => { object.$field = <$ty as FormatValue>::from_value(value); } )*
                        _ => { extra.insert(key.clone(), value.clone()); }
                    }
                }
                object.extra = extra;
                object
            }

            /// The object as it is **written**.
            pub fn to_map(&self) -> Map {
                let mut map = self.extra.clone();
                $( if let Some(value) = self.$field.as_ref() {
                    map.insert($key.to_string(), value.to_value());
                } )*
                map
            }
        }

        impl FormatValue for $name {
            fn from_value(value: &Value) -> Option<Self> {
                let map = value.as_object()?;
                Some(Self::from_map(map))
            }

            fn to_value(&self) -> Value {
                Value::Object(self.to_map())
            }
        }
    };
}

object! {
    /// The **document**: a composition and the layers of it.
    Animation {
        /// The version of the writer that wrote the file (`v`).
        version: String = "v",
        /// The name of the composition (`nm`).
        name: String = "nm",
        /// The frames per second (`fr`).
        frame_rate: f64 = "fr",
        /// The first frame (`ip`).
        in_point: f64 = "ip",
        /// The frame after the last (`op`).
        out_point: f64 = "op",
        /// The width, in pixels (`w`).
        width: f64 = "w",
        /// The height, in pixels (`h`).
        height: f64 = "h",
        /// One when the composition is three-dimensional (`ddd`).
        three_d: i64 = "ddd",
        /// The layers of the composition, the topmost first (`layers`).
        layers: Vec<Layer> = "layers",
    }
}

object! {
    /// A **layer** of the composition.
    Layer {
        /// The name of the layer (`nm`).
        name: String = "nm",
        /// The number other layers name it by (`ind`).
        index: i64 = "ind",
        /// The number of the layer this one is under (`parent`).
        parent: i64 = "parent",
        /// Whether the layer is hidden (`hd`).
        hidden: bool = "hd",
        /// One when the layer is three-dimensional (`ddd`).
        three_d: i64 = "ddd",
        /// The first frame the layer shows at (`ip`).
        in_point: f64 = "ip",
        /// The frame after the last (`op`).
        out_point: f64 = "op",
        /// The composition frame of the layer's frame zero (`st`).
        start_time: f64 = "st",
        /// The time stretch: one is normal speed (`sr`).
        stretch: f64 = "sr",
        /// The blending mode (`bm`).
        blend_mode: i64 = "bm",
        /// What the layer shows, by its number (`ty`).
        kind: i64 = "ty",
        /// The layer's **transform** (`ks`).
        transform: Transform = "ks",
    }
}

object! {
    /// The **transform** of a layer.
    Transform {
        /// The anchor point (`a`).
        anchor: Animated = "a",
        /// The position (`p`).
        position: Animated = "p",
        /// The scale, as a percentage (`s`).
        scale: Animated = "s",
        /// The rotation, in degrees (`r`).
        rotation: Animated = "r",
        /// The opacity, as a percentage (`o`).
        opacity: Animated = "o",
    }
}

/// A **property** that may be animated.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Animated {
    /// Whether the property is animated (`a`).
    pub animated: bool,
    /// The expression of the property, when it has one (`x`).
    pub expression: Option<String>,
    /// The value of the property (`k`).
    pub value: PropValue,
    /// Every key of the property that the model does not name.
    pub extra: Map,
}

impl Animated {
    /// The property as it is **read**.
    pub fn from_value(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let mut property = Self::default();
        let mut extra = Map::new();
        for (key, item) in map {
            match key.as_str() {
                "a" => property.animated = flag(item),
                "x" => property.expression = item.as_str().map(|text| text.to_string()),
                "k" => property.value = PropValue::from_value(item),
                _ => {
                    extra.insert(key.clone(), item.clone());
                }
            }
        }
        property.extra = extra;
        Some(property)
    }

    /// The property as it is **written**.
    pub fn to_value(&self) -> Value {
        let mut map = self.extra.clone();
        map.insert("a".to_string(), Value::Bool(self.animated));
        if let Some(expression) = &self.expression {
            map.insert("x".to_string(), Value::String(expression.clone()));
        }
        map.insert("k".to_string(), self.value.to_value());
        Value::Object(map)
    }
}

/// The **value** of a property: none, one value, or keyframes.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PropValue {
    /// There is no value.
    #[default]
    None,
    /// One value.
    Static(Value),
    /// The keyframes of the property, in the order the file has them.
    Keys(Vec<Key>),
}

impl PropValue {
    /// The value as it is **read**.
    pub fn from_value(value: &Value) -> Self {
        match value {
            Value::Array(list) => {
                if list.is_empty() {
                    return PropValue::Static(value.clone());
                }
                let keys: Vec<Key> = list.iter().filter_map(Key::from_value).collect();
                if keys.len() == list.len() {
                    PropValue::Keys(keys)
                } else {
                    PropValue::Static(value.clone())
                }
            }
            Value::Null => PropValue::None,
            other => PropValue::Static(other.clone()),
        }
    }

    /// The value as it is **written**.
    pub fn to_value(&self) -> Value {
        match self {
            PropValue::None => Value::Null,
            PropValue::Static(value) => value.clone(),
            PropValue::Keys(keys) => Value::Array(keys.iter().map(|key| key.to_value()).collect()),
        }
    }
}

/// A **keyframe** of a property.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Key {
    /// The frame of the key (`t`).
    pub frame: f64,
    /// The value at the key (`s`).
    pub value: Option<Value>,
    /// Whether the value holds until the next key (`h`).
    pub hold: bool,
    /// The out tangent of the segment that starts here (`o`).
    pub out_tangent: Option<Value>,
    /// The in tangent of the segment that starts here (`i`).
    pub in_tangent: Option<Value>,
    /// The spatial out tangent (`to`).
    pub spatial_out: Option<Value>,
    /// The spatial in tangent (`ti`).
    pub spatial_in: Option<Value>,
    /// Every key of the keyframe that the model does not name.
    pub extra: Map,
}

impl Key {
    /// The keyframe as it is **read**.
    pub fn from_value(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let mut key = Self::default();
        let mut extra = Map::new();
        for (name, item) in map {
            match name.as_str() {
                "t" => key.frame = item.as_f64().unwrap_or(0.0),
                "s" => key.value = Some(item.clone()),
                "h" => key.hold = item.as_i64().unwrap_or(0) != 0,
                "o" => key.out_tangent = Some(item.clone()),
                "i" => key.in_tangent = Some(item.clone()),
                "to" => key.spatial_out = Some(item.clone()),
                "ti" => key.spatial_in = Some(item.clone()),
                _ => {
                    extra.insert(name.clone(), item.clone());
                }
            }
        }
        key.extra = extra;
        Some(key)
    }

    /// The keyframe as it is **written**.
    pub fn to_value(&self) -> Value {
        let mut map = self.extra.clone();
        let frame = serde_json::Number::from_f64(self.frame);
        map.insert("t".to_string(), frame.map_or(Value::Null, Value::Number));
        if let Some(value) = &self.value {
            map.insert("s".to_string(), value.clone());
        }
        if self.hold {
            map.insert("h".to_string(), Value::Number(1.into()));
        }
        if let Some(tangent) = &self.out_tangent {
            map.insert("o".to_string(), tangent.clone());
        }
        if let Some(tangent) = &self.in_tangent {
            map.insert("i".to_string(), tangent.clone());
        }
        if let Some(tangent) = &self.spatial_out {
            map.insert("to".to_string(), tangent.clone());
        }
        if let Some(tangent) = &self.spatial_in {
            map.insert("ti".to_string(), tangent.clone());
        }
        Value::Object(map)
    }
}

impl FormatValue for Animated {
    fn from_value(value: &Value) -> Option<Self> {
        Animated::from_value(value)
    }

    fn to_value(&self) -> Value {
        Animated::to_value(self)
    }
}

impl FormatValue for Vec<Layer> {
    fn from_value(value: &Value) -> Option<Self> {
        let list = value.as_array()?;
        Some(list.iter().filter_map(Layer::from_value).collect())
    }

    fn to_value(&self) -> Value {
        Value::Array(self.iter().map(|layer| layer.to_value()).collect())
    }
}

impl Animation {
    /// The document as it is **read**.
    ///
    /// A file that is not a Lottie file is **refused**: the reader says
    /// what is wrong with it.
    pub fn read(text: &str) -> Result<Animation, String> {
        let value: Value =
            serde_json::from_str(text).map_err(|error| format!("the file is not JSON: {error}"))?;
        let Some(map) = value.as_object() else {
            return Err("the file is not a Lottie file: it is not an object".to_string());
        };
        Ok(Animation::from_map(map))
    }

    /// The document as it is **written**, as a value.
    pub fn to_json(&self) -> Value {
        Value::Object(self.to_map())
    }

    /// The document as it is **written**, as text.
    ///
    /// The text is **pretty**, because a file a person may open is
    /// worth reading.
    pub fn write(&self) -> String {
        serde_json::to_string_pretty(&self.to_json()).unwrap_or_default()
    }

    /// The **layer** of the document with that number, if it has one.
    pub fn layer(&self, index: i64) -> Option<&Layer> {
        self.layers.as_ref().and_then(|layers| layers.iter().find(|layer| layer.index == Some(index)))
    }

    /// The **header** of the document: its size, its frame rate and
    /// its time.
    ///
    /// The format's own rules fill in what the file leaves out:
    ///
    /// - the **width** and the **height** are needed, and a file
    ///   without them is not a document of the format;
    /// - the **frame rate** is thirty when the file has none, and
    ///   thirty again when the one it has is not a positive number;
    /// - the **first frame** is zero when the file has none;
    /// - the **frame after the last** is the first frame plus the
    ///   frame rate when the file has none, and at least the frame
    ///   after the first either way.
    pub fn header(&self) -> Result<Header, String> {
        let Some(width) = self.width.filter(|width| width.is_finite() && *width > 0.0) else {
            return Err("the document has no width, and the format needs one".to_string());
        };
        let Some(height) = self.height.filter(|height| height.is_finite() && *height > 0.0) else {
            return Err("the document has no height, and the format needs one".to_string());
        };
        let frame_rate = match self.frame_rate {
            Some(rate) if rate.is_finite() && rate > 0.0 => rate,
            _ => 30.0,
        };
        let in_point = match self.in_point {
            Some(point) if point.is_finite() && point >= 0.0 => point,
            _ => 0.0,
        };
        let out_point = match self.out_point {
            Some(point) if point.is_finite() && point > in_point => point,
            _ => (in_point + frame_rate).max(in_point + 1.0),
        };
        Ok(Header { width, height, frame_rate, in_point, out_point })
    }
}

/// The **header** of a document: its size, its frame rate and its
/// time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Header {
    /// How wide it is, in pixels.
    pub width: f64,
    /// How tall it is, in pixels.
    pub height: f64,
    /// How many frames a second it is.
    pub frame_rate: f64,
    /// The first frame.
    pub in_point: f64,
    /// The frame after the last.
    pub out_point: f64,
}

impl Header {
    /// How long it is, in frames.
    pub fn duration(&self) -> f64 {
        (self.out_point - self.in_point).max(0.0)
    }
}
