//! The **tags** of a TIFF file: the numbers that say what a value
//! means.
//!
//! A tag is a number, and the number means something: 256 is the width
//! of the image and 257 is its height. The numbers are the ones the
//! format says, and the tree names the ones it uses.

/// The kind of the image: a full picture, a reduced one, a page.
pub const NEW_SUBFILE_TYPE: u16 = 254;
/// The width of the image, in pixels.
pub const IMAGE_WIDTH: u16 = 256;
/// The height of the image, in pixels.
pub const IMAGE_LENGTH: u16 = 257;
/// The bits of each sample.
pub const BITS_PER_SAMPLE: u16 = 258;
/// How the data is compressed.
pub const COMPRESSION: u16 = 259;
/// What the samples mean: black is zero, or the colours are red,
/// green and blue.
pub const PHOTOMETRIC: u16 = 262;
/// The order of the bits in a byte.
pub const FILL_ORDER: u16 = 266;
/// The name of the document.
pub const DOCUMENT_NAME: u16 = 269;
/// What the picture is of.
pub const IMAGE_DESCRIPTION: u16 = 270;
/// The maker of the camera.
pub const MAKE: u16 = 271;
/// The model of the camera.
pub const MODEL: u16 = 272;
/// Where the strips of the image are.
pub const STRIP_OFFSETS: u16 = 273;
/// Which way up the image is.
pub const ORIENTATION: u16 = 274;
/// How many samples a pixel has.
pub const SAMPLES_PER_PIXEL: u16 = 277;
/// How many rows a strip holds.
pub const ROWS_PER_STRIP: u16 = 278;
/// How long each strip is.
pub const STRIP_BYTE_COUNTS: u16 = 279;
/// The horizontal resolution.
pub const X_RESOLUTION: u16 = 282;
/// The vertical resolution.
pub const Y_RESOLUTION: u16 = 283;
/// Whether the samples are together or one after another.
pub const PLANAR_CONFIGURATION: u16 = 284;
/// The unit of the resolution.
pub const RESOLUTION_UNIT: u16 = 296;
/// The program that wrote the file.
pub const SOFTWARE: u16 = 305;
/// When the file was written.
pub const DATE_TIME: u16 = 306;
/// Who made the picture.
pub const ARTIST: u16 = 315;
/// How the data is predicted.
pub const PREDICTOR: u16 = 317;
/// The width of a tile.
pub const TILE_WIDTH: u16 = 322;
/// The height of a tile.
pub const TILE_LENGTH: u16 = 323;
/// Where the tiles of the image are.
pub const TILE_OFFSETS: u16 = 324;
/// How long each tile is.
pub const TILE_BYTE_COUNTS: u16 = 325;
/// The directories under this one.
pub const SUB_IFDS: u16 = 330;
/// The samples that are something else than colour.
pub const EXTRA_SAMPLES: u16 = 338;
/// The kind of the samples: unsigned, signed or floating point.
pub const SAMPLE_FORMAT: u16 = 339;
/// The colour profile of the picture.
pub const ICC_PROFILE: u16 = 34675;
/// How the colour is halved.
pub const YCBCR_SUBSAMPLING: u16 = 530;
/// The Exif directory.
pub const EXIF_IFD: u16 = 34665;
/// The GPS directory.
pub const GPS_IFD: u16 = 34853;
/// The directory that says how the file interoperates.
pub const INTEROP_IFD: u16 = 40965;

/// The compressions the tree reads.
pub mod compression {
    /// The data is not compressed.
    pub const NONE: u16 = 1;
    /// The data is packed: runs of one byte and runs of literals.
    pub const PACKBITS: u16 = 32773;
}

/// What the samples of an image mean.
pub mod photometric {
    /// Zero is white.
    pub const WHITE_IS_ZERO: u16 = 0;
    /// Zero is black.
    pub const BLACK_IS_ZERO: u16 = 1;
    /// The samples are red, green and blue.
    pub const RGB: u16 = 2;
    /// The samples are a brightness and two chromas.
    pub const YCBCR: u16 = 6;
}
