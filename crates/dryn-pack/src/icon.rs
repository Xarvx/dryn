// SPDX-License-Identifier: Zlib

//! The icon of an app: one square PNG, and the sizes that a system asks for.

use std::io::Cursor;

/// Smallest side of the PNG of an app. Windows shows icons of up to this size.
pub const MIN_SIDE: u32 = 256;
/// Largest side, so that a small file cannot ask for a lot of memory.
pub const MAX_SIDE: u32 = 2048;

/// The sizes inside an `.exe`: small and large icons at the usual scales of the screen.
const SIDES: [u8; 7] = [16, 20, 24, 32, 40, 48, 64];

/// Why a file cannot be the icon of an app.
#[derive(Debug, thiserror::Error)]
pub enum IconError {
    /// It is not a PNG, or it is damaged.
    #[error("it is not a valid PNG: {0}")]
    Decode(#[from] png::DecodingError),
    /// It cannot be written in another size.
    #[error("cannot prepare the icon: {0}")]
    Encode(#[from] png::EncodingError),
    /// Its size does not serve.
    #[error(
        "it is {0} x {1} pixels; use a square PNG of {MIN_SIDE} to {MAX_SIDE} pixels on each side"
    )]
    Size(u32, u32),
}

/// A square image: red, green, blue and opacity of each pixel, from the top left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    side: u32,
    pixels: Vec<u8>,
}

impl Icon {
    /// Reads the PNG of an app.
    ///
    /// # Errors
    ///
    /// Returns an [`IconError`] if it is not a square PNG of a size that serves.
    pub fn read(file: &[u8]) -> Result<Self, IconError> {
        let mut decoder = png::Decoder::new(Cursor::new(file));
        decoder.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info()?;
        let (width, height) = reader.info().size();
        // Before asking for memory.
        if width != height || !(MIN_SIDE..=MAX_SIDE).contains(&width) {
            return Err(IconError::Size(width, height));
        }
        let size = reader
            .output_buffer_size()
            .ok_or(IconError::Size(width, height))?;
        let mut pixels = vec![0; size];
        let info = reader.next_frame(&mut pixels)?;
        pixels.truncate(info.buffer_size());
        if info.color_type == png::ColorType::GrayscaleAlpha {
            pixels = pixels
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|[gray, opacity]| [*gray, *gray, *gray, *opacity])
                .collect();
        }
        Ok(Self {
            side: width,
            pixels,
        })
    }

    /// The pixels in another size. Each new pixel is the average of the ones it covers.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // An average of bytes is a byte, and sides are small.
    pub fn resized(&self, side: u32) -> Vec<u8> {
        if side == self.side {
            return self.pixels.clone();
        }
        let (from, to) = (u64::from(self.side), u64::from(side));
        // Which old pixels a new one covers, and how much of each, in parts of `to`.
        let covered = |new: u64| {
            let (start, end) = (new * from, (new + 1) * from);
            (start / to..end.div_ceil(to))
                .map(move |old| (old, ((old + 1) * to).min(end) - (old * to).max(start)))
        };
        let mut out = Vec::with_capacity((to * to * 4) as usize);
        for y in 0..to {
            for x in 0..to {
                let mut color = [0; 3];
                let mut opacity = 0;
                for (old_y, height) in covered(y) {
                    for (old_x, width) in covered(x) {
                        let at = ((old_y * from + old_x) * 4) as usize;
                        let pixel = &self.pixels[at..at + 4];
                        // What cannot be seen does not give its color.
                        let weight = height * width * u64::from(pixel[3]);
                        opacity += weight;
                        for (sum, part) in color.iter_mut().zip(pixel) {
                            *sum += weight * u64::from(*part);
                        }
                    }
                }
                let half = opacity / 2;
                out.extend(color.map(|c| ((c + half) / opacity.max(1)) as u8));
                out.push(((opacity + from * from / 2) / (from * from)) as u8);
            }
        }
        out
    }

    /// A PNG of this size.
    pub(crate) fn png(&self, side: u32) -> Result<Vec<u8>, IconError> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, side, side);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.resized(side))?;
        writer.finish()?;
        Ok(out)
    }

    /// An `.ico` file with every size that Windows uses.
    #[allow(clippy::cast_possible_truncation)] // Eight images of 256 pixels at most.
    pub(crate) fn ico(&self) -> Result<Vec<u8>, IconError> {
        // 256 is written as 0.
        let images = SIDES
            .iter()
            .map(|side| Ok((*side, self.png(u32::from(*side))?)))
            .chain([self.png(256).map(|png| (0, png))])
            .collect::<Result<Vec<_>, IconError>>()?;
        let mut out = vec![0, 0, 1, 0, images.len() as u8, 0];
        let mut at = out.len() + 16 * images.len();
        for (side, png) in &images {
            // Side twice, no palette, one plane and 32 bits for each pixel.
            out.extend([*side, *side, 0, 0, 1, 0, 32, 0]);
            out.extend((png.len() as u32).to_le_bytes());
            out.extend((at as u32).to_le_bytes());
            at += png.len();
        }
        out.extend(images.into_iter().flat_map(|(_, png)| png));
        Ok(out)
    }
}

impl Default for Icon {
    /// The icon of an app that does not name one.
    fn default() -> Self {
        // A test reads it, so it is always there.
        Self::read(include_bytes!("../assets/app.png")).unwrap_or(Self {
            side: 1,
            pixels: vec![0; 4],
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn file(width: u32, height: u32, color: png::ColorType, pixel: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        let mut writer = encoder.write_header().unwrap();
        let pixels = pixel.repeat((width * height) as usize);
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn every_kind_of_png_becomes_the_same() {
        use png::ColorType::{Grayscale, GrayscaleAlpha, Rgb, Rgba};
        for (color, pixel, expected) in [
            (Rgba, &[1, 2, 3, 4][..], [1, 2, 3, 4]),
            (Rgb, &[1, 2, 3], [1, 2, 3, 255]),
            (Grayscale, &[7], [7, 7, 7, 255]),
            (GrayscaleAlpha, &[7, 8], [7, 7, 7, 8]),
        ] {
            let icon = Icon::read(&file(256, 256, color, pixel)).unwrap();
            for side in [16, 40, 256] {
                assert_eq!(icon.resized(side), expected.repeat((side * side) as usize));
            }
        }
    }

    #[test]
    fn a_wrong_icon_is_explained() {
        let size = |w, h| Icon::read(&file(w, h, png::ColorType::Grayscale, &[0]));
        assert!(matches!(size(256, 300), Err(IconError::Size(256, 300))));
        assert!(matches!(size(64, 64), Err(IconError::Size(..))));
        assert!(matches!(size(2049, 2049), Err(IconError::Size(..))));
        assert!(matches!(Icon::read(b"GIF"), Err(IconError::Decode(_))));
        let mut cut = file(256, 256, png::ColorType::Rgb, &[9, 9, 9]);
        cut.truncate(cut.len() / 2);
        assert!(Icon::read(&cut).is_err());
    }

    #[test]
    fn what_cannot_be_seen_gives_no_color() {
        let icon = Icon {
            side: 2,
            pixels: [[200, 0, 0, 255], [0, 255, 0, 0]].concat().repeat(2),
        };
        assert_eq!(icon.resized(1), [200, 0, 0, 128]);
    }

    #[test]
    fn the_icon_of_dryn_is_valid() {
        let icon = Icon::default();
        assert_eq!(icon.side, 1024);
        let ico = icon.ico().unwrap();
        assert_eq!(ico[..6], [0, 0, 1, 0, 8, 0]);
        // The last image ends where the file does.
        let last = &ico[6 + 16 * 7..][..16];
        let number = |at: usize| u32::from_le_bytes(last[at..at + 4].try_into().unwrap());
        assert_eq!((number(8) + number(12)) as usize, ico.len());
    }
}
