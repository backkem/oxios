//! A picture, as the processor makes it.

use std::fmt;

/// Pixels in rows from the top, each four bytes: red, green, blue, in sRGB, and one that is not looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

/// The pixels are not as many as the picture's size says, or it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongSize;

impl fmt::Display for WrongSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the pixels are not as many as the picture's size says")
    }
}

impl std::error::Error for WrongSize {}

impl Picture {
    /// A picture of `width` by `height` pixels.
    ///
    /// # Errors
    ///
    /// If `pixels` is not four bytes for each, or there is none.
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Result<Picture, WrongSize> {
        let size = width.checked_mul(height).and_then(|all| all.checked_mul(4));
        if size != Some(pixels.len()) || pixels.is_empty() {
            return Err(WrongSize);
        }
        Ok(Picture {
            width,
            height,
            pixels,
        })
    }

    /// Its width and height in pixels.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Its pixels.
    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::{Picture, WrongSize};

    #[test]
    fn a_picture_has_its_pixels() {
        assert!(Picture::new(2, 3, vec![0; 24]).is_ok());
        for (width, height, size) in [(2, 3, 23), (0, 3, 0), (usize::MAX, 2, 8)] {
            assert_eq!(Picture::new(width, height, vec![0; size]), Err(WrongSize));
        }
    }
}
