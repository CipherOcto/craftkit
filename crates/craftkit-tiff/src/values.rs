//! The **values** of a TIFF file: the types a value may have, and the
//! values themselves.
//!
//! An entry of a directory is a tag and a value, and the value keeps
//! the type it was read in: a rational is a pair of numbers and not a
//! number, and a text is a text and not a number.

use crate::ByteOrder;
use crate::Error;

/// The **type** of an entry's value.
///
/// The types are the ones the format has, and the number of each is
/// what the file writes: 1 is a byte and 3 is a short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// A byte: 1.
    Byte,
    /// A text: 2.
    Ascii,
    /// A short: 3.
    Short,
    /// A long: 4.
    Long,
    /// A fraction of two longs: 5.
    Rational,
    /// A signed byte: 6.
    SByte,
    /// Bytes of no meaning of their own: 7.
    Undefined,
    /// A signed short: 8.
    SShort,
    /// A signed long: 9.
    SLong,
    /// A fraction of two signed longs: 10.
    SRational,
    /// A float: 11.
    Float,
    /// A double: 12.
    Double,
    /// An offset: 13.
    Ifd,
    /// A long of eight bytes: 16.
    Long8,
    /// A signed long of eight bytes: 17.
    SLong8,
    /// An offset of eight bytes: 18.
    Ifd8,
}

impl FieldType {
    /// The type of that number, if the format has one.
    pub fn of(code: u16) -> Option<FieldType> {
        Some(match code {
            1 => FieldType::Byte,
            2 => FieldType::Ascii,
            3 => FieldType::Short,
            4 => FieldType::Long,
            5 => FieldType::Rational,
            6 => FieldType::SByte,
            7 => FieldType::Undefined,
            8 => FieldType::SShort,
            9 => FieldType::SLong,
            10 => FieldType::SRational,
            11 => FieldType::Float,
            12 => FieldType::Double,
            13 => FieldType::Ifd,
            16 => FieldType::Long8,
            17 => FieldType::SLong8,
            18 => FieldType::Ifd8,
            _ => return None,
        })
    }

    /// The number the file writes for that type.
    pub fn code(self) -> u16 {
        match self {
            FieldType::Byte => 1,
            FieldType::Ascii => 2,
            FieldType::Short => 3,
            FieldType::Long => 4,
            FieldType::Rational => 5,
            FieldType::SByte => 6,
            FieldType::Undefined => 7,
            FieldType::SShort => 8,
            FieldType::SLong => 9,
            FieldType::SRational => 10,
            FieldType::Float => 11,
            FieldType::Double => 12,
            FieldType::Ifd => 13,
            FieldType::Long8 => 16,
            FieldType::SLong8 => 17,
            FieldType::Ifd8 => 18,
        }
    }

    /// How wide one value of that type is.
    pub fn width(self) -> usize {
        match self {
            FieldType::Byte | FieldType::Ascii | FieldType::SByte | FieldType::Undefined => 1,
            FieldType::Short | FieldType::SShort => 2,
            FieldType::Long | FieldType::SLong | FieldType::Float | FieldType::Ifd => 4,
            FieldType::Rational
            | FieldType::SRational
            | FieldType::Double
            | FieldType::Long8
            | FieldType::SLong8
            | FieldType::Ifd8 => 8,
        }
    }
}

/// The **value** of an entry.
///
/// The value keeps the type it was read in: a rational is a pair of
/// numbers and not a number, and a text is a text and not a number.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Bytes.
    Byte(Vec<u8>),
    /// A text.
    Ascii(String),
    /// Shorts.
    Short(Vec<u16>),
    /// Longs.
    Long(Vec<u32>),
    /// Fractions of two longs.
    Rational(Vec<(u32, u32)>),
    /// Signed bytes.
    SByte(Vec<i8>),
    /// Bytes of no meaning of their own.
    Undefined(Vec<u8>),
    /// Signed shorts.
    SShort(Vec<i16>),
    /// Signed longs.
    SLong(Vec<i32>),
    /// Fractions of two signed longs.
    SRational(Vec<(i32, i32)>),
    /// Floats.
    Float(Vec<f32>),
    /// Doubles.
    Double(Vec<f64>),
    /// Offsets.
    Ifd(Vec<u64>),
    /// Longs of eight bytes.
    Long8(Vec<u64>),
    /// Signed longs of eight bytes.
    SLong8(Vec<i64>),
    /// Offsets of eight bytes.
    Ifd8(Vec<u64>),
}

impl Value {
    /// The type of that value.
    pub fn field_type(&self) -> FieldType {
        match self {
            Value::Byte(_) => FieldType::Byte,
            Value::Ascii(_) => FieldType::Ascii,
            Value::Short(_) => FieldType::Short,
            Value::Long(_) => FieldType::Long,
            Value::Rational(_) => FieldType::Rational,
            Value::SByte(_) => FieldType::SByte,
            Value::Undefined(_) => FieldType::Undefined,
            Value::SShort(_) => FieldType::SShort,
            Value::SLong(_) => FieldType::SLong,
            Value::SRational(_) => FieldType::SRational,
            Value::Float(_) => FieldType::Float,
            Value::Double(_) => FieldType::Double,
            Value::Ifd(_) => FieldType::Ifd,
            Value::Long8(_) => FieldType::Long8,
            Value::SLong8(_) => FieldType::SLong8,
            Value::Ifd8(_) => FieldType::Ifd8,
        }
    }

    /// How many values it holds.
    ///
    /// A text is counted in its **bytes**, and the byte that ends it is
    /// one of them: the count the file writes is the count of the text
    /// with its end.
    pub fn count(&self) -> usize {
        match self {
            Value::Byte(bytes) => bytes.len(),
            Value::Ascii(text) => text.len() + 1,
            Value::Undefined(bytes) => bytes.len(),
            Value::Short(values) => values.len(),
            Value::Long(values) => values.len(),
            Value::Rational(values) => values.len(),
            Value::SByte(values) => values.len(),
            Value::SShort(values) => values.len(),
            Value::SLong(values) => values.len(),
            Value::SRational(values) => values.len(),
            Value::Float(values) => values.len(),
            Value::Double(values) => values.len(),
            Value::Ifd(values) => values.len(),
            Value::Long8(values) => values.len(),
            Value::SLong8(values) => values.len(),
            Value::Ifd8(values) => values.len(),
        }
    }

    /// The first value, as a number.
    ///
    /// A fraction is the number it is: the numerator over the
    /// denominator. A text is not a number, and neither is a byte of no
    /// meaning of its own.
    pub fn number(&self) -> Option<f64> {
        self.numbers().first().copied()
    }

    /// Every value, as a number.
    pub fn numbers(&self) -> Vec<f64> {
        match self {
            Value::Byte(bytes) => bytes.iter().map(|byte| f64::from(*byte)).collect(),
            Value::Ascii(_) => Vec::new(),
            Value::Short(values) => values.iter().map(|value| f64::from(*value)).collect(),
            Value::Long(values) => values.iter().map(|value| f64::from(*value)).collect(),
            Value::Rational(values) => values
                .iter()
                .map(|(numerator, denominator)| {
                    if *denominator == 0 { f64::NAN } else { f64::from(*numerator) / f64::from(*denominator) }
                })
                .collect(),
            Value::SByte(values) => values.iter().map(|value| f64::from(*value)).collect(),
            Value::Undefined(_) => Vec::new(),
            Value::SShort(values) => values.iter().map(|value| f64::from(*value)).collect(),
            Value::SLong(values) => values.iter().map(|value| f64::from(*value)).collect(),
            Value::SRational(values) => values
                .iter()
                .map(|(numerator, denominator)| {
                    if *denominator == 0 { f64::NAN } else { f64::from(*numerator) / f64::from(*denominator) }
                })
                .collect(),
            Value::Float(values) => values.iter().map(|value| f64::from(*value)).collect(),
            Value::Double(values) => values.to_vec(),
            Value::Ifd(values) => values.iter().map(|value| *value as f64).collect(),
            Value::Long8(values) => values.iter().map(|value| *value as f64).collect(),
            Value::SLong8(values) => values.iter().map(|value| *value as f64).collect(),
            Value::Ifd8(values) => values.iter().map(|value| *value as f64).collect(),
        }
    }

    /// The first value, as an **offset**.
    ///
    /// An offset is a number that says where something else is, and
    /// only the types that hold one may be read as one.
    pub fn offset(&self) -> Option<u64> {
        match self {
            Value::Ifd(values) => values.first().copied(),
            Value::Ifd8(values) => values.first().copied(),
            Value::Long(values) => values.first().map(|value| u64::from(*value)),
            Value::Long8(values) => values.first().copied(),
            _ => None,
        }
    }

    /// Every value, as an **offset**.
    pub fn offsets(&self) -> Vec<u64> {
        match self {
            Value::Ifd(values) => values.to_vec(),
            Value::Ifd8(values) => values.to_vec(),
            Value::Long(values) => values.iter().map(|value| u64::from(*value)).collect(),
            Value::Long8(values) => values.to_vec(),
            _ => Vec::new(),
        }
    }

    /// The value, as **text**.
    ///
    /// A text is a text; the bytes of a value of no meaning are read as
    /// text, and the text ends at its first end.
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Ascii(text) => Some(text),
            Value::Byte(bytes) | Value::Undefined(bytes) => {
                let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
                Some(std::str::from_utf8(&bytes[..end]).unwrap_or(""))
            }
            _ => None,
        }
    }

    /// The value, as **bytes**.
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Value::Byte(bytes) | Value::Undefined(bytes) => bytes.clone(),
            Value::Ascii(text) => text.as_bytes().to_vec(),
            _ => Vec::new(),
        }
    }

    /// Read a value of that type out of the bytes.
    ///
    /// The count is the count of the file, and the bytes are exactly
    /// that many: the caller has checked the length before it got here.
    pub fn read(order: ByteOrder, kind: FieldType, count: usize, bytes: &[u8]) -> Result<Value, Error> {
        let short = |at: usize| order.u16([bytes[at], bytes[at + 1]]);
        let long = |at: usize| order.u32([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let long8 = |at: usize| {
            let mut eight = [0u8; 8];
            eight.copy_from_slice(&bytes[at..at + 8]);
            order.u64(eight)
        };
        Ok(match kind {
            FieldType::Byte => Value::Byte(bytes[..count].to_vec()),
            FieldType::Undefined => Value::Undefined(bytes[..count].to_vec()),
            FieldType::SByte => Value::SByte(bytes[..count].iter().map(|byte| *byte as i8).collect()),
            FieldType::Ascii => {
                let end = bytes[..count].iter().position(|byte| *byte == 0).unwrap_or(count);
                Value::Ascii(String::from_utf8_lossy(&bytes[..end]).into_owned())
            }
            FieldType::Short => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(short(index * 2));
                }
                Value::Short(values)
            }
            FieldType::SShort => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(short(index * 2) as i16);
                }
                Value::SShort(values)
            }
            FieldType::Long | FieldType::Ifd => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(long(index * 4));
                }
                if kind == FieldType::Ifd {
                    Value::Ifd(values.into_iter().map(u64::from).collect())
                } else {
                    Value::Long(values)
                }
            }
            FieldType::SLong => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(long(index * 4) as i32);
                }
                Value::SLong(values)
            }
            FieldType::Long8 | FieldType::Ifd8 => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(long8(index * 8));
                }
                if kind == FieldType::Ifd8 { Value::Ifd8(values) } else { Value::Long8(values) }
            }
            FieldType::SLong8 => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(long8(index * 8) as i64);
                }
                Value::SLong8(values)
            }
            FieldType::Rational => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push((long(index * 8), long(index * 8 + 4)));
                }
                Value::Rational(values)
            }
            FieldType::SRational => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push((long(index * 8) as i32, long(index * 8 + 4) as i32));
                }
                Value::SRational(values)
            }
            FieldType::Float => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(f32::from_bits(long(index * 4)));
                }
                Value::Float(values)
            }
            FieldType::Double => {
                let mut values = Vec::with_capacity(count);
                for index in 0..count {
                    values.push(f64::from_bits(long8(index * 8)));
                }
                Value::Double(values)
            }
        })
    }

    /// Write the value into the bytes.
    ///
    /// The bytes are written in the order of the file, and a text is
    /// written with the end that ends it.
    pub fn encode(&self, order: ByteOrder, out: &mut Vec<u8>) {
        match self {
            Value::Byte(bytes) | Value::Undefined(bytes) => out.extend_from_slice(bytes),
            Value::Ascii(text) => {
                out.extend_from_slice(text.as_bytes());
                out.push(0);
            }
            Value::SByte(values) => out.extend(values.iter().map(|value| *value as u8)),
            Value::Short(values) => {
                for value in values {
                    order.put_u16(out, *value);
                }
            }
            Value::SShort(values) => {
                for value in values {
                    order.put_u16(out, *value as u16);
                }
            }
            Value::Long(values) => {
                for value in values {
                    order.put_u32(out, *value);
                }
            }
            Value::Ifd(values) => {
                for value in values {
                    order.put_u32(out, *value as u32);
                }
            }
            Value::SLong(values) => {
                for value in values {
                    order.put_u32(out, *value as u32);
                }
            }
            Value::Long8(values) | Value::Ifd8(values) => {
                for value in values {
                    order.put_u64(out, *value);
                }
            }
            Value::SLong8(values) => {
                for value in values {
                    order.put_u64(out, *value as u64);
                }
            }
            Value::Rational(values) => {
                for (numerator, denominator) in values {
                    order.put_u32(out, *numerator);
                    order.put_u32(out, *denominator);
                }
            }
            Value::SRational(values) => {
                for (numerator, denominator) in values {
                    order.put_u32(out, *numerator as u32);
                    order.put_u32(out, *denominator as u32);
                }
            }
            Value::Float(values) => {
                for value in values {
                    order.put_u32(out, value.to_bits());
                }
            }
            Value::Double(values) => {
                for value in values {
                    order.put_u64(out, value.to_bits());
                }
            }
        }
    }
}
