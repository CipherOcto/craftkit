//! The **PackBits** decoder: the compression the format has by default.
//!
//! The data is a run of runs. A byte says how many bytes follow and
//! what they are: a byte from 0 to 127 is that many bytes copied as
//! they are, a byte from -1 to -127 is that many copies of the byte
//! that follows it, and -128 says nothing at all.

use crate::Error;

/// Decode a run of PackBits.
///
/// The **limit** is the most bytes the result may hold: the caller
/// knows how many bytes the picture wants, and a run of bytes that
/// would make it bigger is refused.
pub fn decode(bytes: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let mut out: Vec<u8> = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let header = bytes[at] as i8;
        at += 1;
        if header >= 0 {
            let count = header as usize + 1;
            let end = at + count;
            let Some(run) = bytes.get(at..end) else {
                return Err(Error::Invalid("the packed data ends in the middle of a run".to_string()));
            };
            if out.len() + run.len() > limit {
                return Err(Error::Limit("the size of a picture"));
            }
            out.extend_from_slice(run);
            at = end;
        } else if header == -128 {
            // Nothing at all: the run is empty.
            continue;
        } else {
            let count = 1 - header as isize;
            let Some(byte) = bytes.get(at) else {
                return Err(Error::Invalid("the packed data ends in the middle of a run".to_string()));
            };
            at += 1;
            if out.len() + count as usize > limit {
                return Err(Error::Limit("the size of a picture"));
            }
            out.extend(std::iter::repeat_n(*byte, count as usize));
        }
    }
    Ok(out)
}
