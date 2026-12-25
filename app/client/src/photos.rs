// SPDX-License-Identifier: MIT OR Apache-2.0
//! Photos made small before they go in a message (wishlist W3).
//!
//! A post office re-encodes a photo it carries to radio as JPEG at most 640 pixels on the long
//! side (RP-6 §2.4, step 5). The client does the same to a photo the user attaches, so a photo
//! looks the same whichever way it travels and costs a tenth of the air time or less: a phone's
//! 3 MB picture becomes about 50 kB.
//!
//! The rule is idempotent: a JPEG already within 640 pixels is left as it is, so a message edited
//! in the outbox, or a photo shrunk once by the composer and again as the message is made, is
//! never re-encoded twice. A result no smaller than the original is not used either.

use crate::compose::File;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, imageops::FilterType};
use std::io::Cursor;

/// The long side of a photo as it travels, in pixels (RP-6 §2.4 step 5).
pub const LONG_SIDE: u32 = 640;

/// The JPEG quality a photo is encoded at: what most cameras and mail programs call "medium",
/// where text on a sign still reads.
pub const QUALITY: u8 = 75;

/// What became of one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Not a photo: carried as it is.
    NotAPhoto,
    /// A photo already small enough: carried as it is.
    Kept,
    /// Made small.
    Shrunk {
        /// Its size before, in bytes.
        before: usize,
    },
    /// A photo this program cannot read (HEIC, or a damaged file): carried as it is.
    Unread(String),
}

/// Whether a media type is one RP-6 §2.4 calls a photo.
#[must_use]
pub fn is_photo(media_type: &str) -> bool {
    matches!(
        media_type.to_ascii_lowercase().as_str(),
        "image/jpeg" | "image/png" | "image/heic" | "image/webp"
    )
}

/// A file as it should travel: a photo re-encoded as JPEG within [`LONG_SIDE`], anything else as
/// it was.
#[must_use]
pub fn shrink(file: File) -> (File, Outcome) {
    if !is_photo(&file.media_type) {
        return (file, Outcome::NotAPhoto);
    }
    let format = match file.media_type.to_ascii_lowercase().as_str() {
        "image/jpeg" => ImageFormat::Jpeg,
        "image/png" => ImageFormat::Png,
        "image/webp" => ImageFormat::WebP,
        _ => {
            return (
                file,
                Outcome::Unread("HEIC photos cannot be read here".into()),
            );
        }
    };
    let image = match read(&file.data, format) {
        Ok(i) => i,
        Err(why) => return (file, Outcome::Unread(why)),
    };
    let long = image.width().max(image.height());
    if format == ImageFormat::Jpeg && long <= LONG_SIDE {
        return (file, Outcome::Kept);
    }
    let small = if long > LONG_SIDE {
        image.resize(LONG_SIDE, LONG_SIDE, FilterType::Lanczos3)
    } else {
        image
    };
    let Some(data) = jpeg(&small) else {
        return (
            file,
            Outcome::Unread("the photo could not be encoded".into()),
        );
    };
    if data.len() >= file.data.len() {
        return (file, Outcome::Kept);
    }
    let before = file.data.len();
    let shrunk = File {
        name: jpeg_name(&file.name),
        media_type: "image/jpeg".into(),
        data,
    };
    (shrunk, Outcome::Shrunk { before })
}

/// The photo decoded and turned the way the camera held it (its EXIF orientation), since the
/// JPEG written carries no EXIF: no orientation, no place, no camera.
fn read(data: &[u8], format: ImageFormat) -> Result<DynamicImage, String> {
    let mut decoder = ImageReader::with_format(Cursor::new(data), format)
        .into_decoder()
        .map_err(|e| format!("the photo cannot be read: {e}"))?;
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("the photo cannot be read: {e}"))?;
    if let Some(o) = orientation {
        image.apply_orientation(o);
    }
    Ok(image)
}

/// The image as a baseline JPEG at [`QUALITY`], transparency laid on white.
fn jpeg(image: &DynamicImage) -> Option<Vec<u8>> {
    let rgb = if image.color().has_alpha() {
        let rgba = image.to_rgba8();
        let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
        for (out, px) in rgb.pixels_mut().zip(rgba.pixels()) {
            let a = u16::from(px[3]);
            let over =
                |c: u8| u8::try_from((u16::from(c) * a + 255 * (255 - a)) / 255).unwrap_or(255);
            *out = image::Rgb([over(px[0]), over(px[1]), over(px[2])]);
        }
        rgb
    } else {
        image.to_rgb8()
    };
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY);
    rgb.write_with_encoder(encoder).ok()?;
    Some(out)
}

/// `beach.png` as `beach.jpg`; a name with no extension gains one.
fn jpeg_name(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    format!("{}.jpg", if stem.is_empty() { "photo" } else { stem })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
        // a gradient with some noise, so it compresses as a photo does, not as a flat colour
        let mut seed = 1u32;
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let n = u8::try_from((seed >> 16) & 0x1f).unwrap_or(0);
            let g = |v: u32, m: u32| u8::try_from(v * 200 / m.max(1)).unwrap_or(0);
            image::Rgb([
                g(x, w).wrapping_add(n),
                g(y, h).wrapping_add(n),
                90u8.wrapping_add(n),
            ])
        });
        let mut out = Cursor::new(Vec::new());
        if format == ImageFormat::Jpeg {
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
            img.write_with_encoder(enc).unwrap();
        } else {
            img.write_to(&mut out, format).unwrap();
        }
        out.into_inner()
    }

    fn file(name: &str, data: Vec<u8>) -> File {
        File {
            media_type: crate::compose::media_type(name).into(),
            name: name.into(),
            data,
        }
    }

    fn size_of(f: &File) -> (u32, u32) {
        let i = image::load_from_memory(&f.data).unwrap();
        (i.width(), i.height())
    }

    #[test]
    fn a_large_photo_becomes_a_jpeg_640_pixels_on_its_long_side() {
        let big = file("beach.jpg", picture(2000, 1500, ImageFormat::Jpeg));
        let before = big.data.len();
        let (small, outcome) = shrink(big);
        assert_eq!(outcome, Outcome::Shrunk { before });
        assert_eq!(size_of(&small), (640, 480));
        assert_eq!(
            (small.name.as_str(), small.media_type.as_str()),
            ("beach.jpg", "image/jpeg")
        );
        assert!(
            small.data.len() * 5 < before,
            "{} of {before}",
            small.data.len()
        );
    }

    #[test]
    fn a_png_photo_becomes_a_jpeg_and_a_tall_one_keeps_its_shape() {
        let (small, outcome) = shrink(file("map.png", picture(900, 1800, ImageFormat::Png)));
        assert!(matches!(outcome, Outcome::Shrunk { .. }), "{outcome:?}");
        assert_eq!(size_of(&small), (320, 640));
        assert_eq!(small.name, "map.jpg");
    }

    #[test]
    fn shrinking_twice_changes_nothing_the_second_time() {
        let (once, _) = shrink(file("a.webp", picture(1200, 800, ImageFormat::WebP)));
        let (twice, outcome) = shrink(once.clone());
        assert_eq!(outcome, Outcome::Kept);
        assert_eq!(twice, once);
    }

    #[test]
    fn a_small_jpeg_and_other_files_travel_as_they_are() {
        let small = file("thumb.jpg", picture(320, 240, ImageFormat::Jpeg));
        assert_eq!(shrink(small.clone()), (small, Outcome::Kept));
        let text = file("notes.txt", b"hello".to_vec());
        assert_eq!(shrink(text.clone()), (text, Outcome::NotAPhoto));
    }

    #[test]
    fn a_photo_that_cannot_be_read_travels_as_it_is_and_says_why() {
        let heic = file("phone.heic", vec![0; 100]);
        let (same, outcome) = shrink(heic.clone());
        assert_eq!(same, heic);
        assert!(
            matches!(outcome, Outcome::Unread(ref w) if w.contains("HEIC")),
            "{outcome:?}"
        );
        let broken = file("broken.jpg", vec![0xff, 0xd8, 1, 2, 3]);
        assert!(matches!(shrink(broken).1, Outcome::Unread(_)));
    }

    #[test]
    fn a_name_takes_the_jpeg_extension() {
        assert_eq!(jpeg_name("IMG_1.HEIC"), "IMG_1.jpg");
        assert_eq!(jpeg_name("scan"), "scan.jpg");
        assert_eq!(jpeg_name(".png"), "photo.jpg");
    }
}
