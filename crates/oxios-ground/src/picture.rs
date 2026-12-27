//! Pictures of a program's screen: read from the loader's lines, and written as files.

use std::path::{Path, PathBuf};

use crate::error::{Error, write};

/// What was on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Picture {
    /// The name the script gives it.
    pub name: String,
    /// Its size in pixels.
    pub size: (u32, u32),
    /// The colours, red, green and blue, each with how many pixels in a row have it.
    pub runs: Vec<(usize, [u8; 3])>,
}

impl Picture {
    /// Reads the loader's line `picture NAME WIDTH HEIGHT COUNT*RRGGBB ...`, or gives nothing if it is no such line.
    pub fn read(line: &str) -> Option<Picture> {
        let mut words = line.trim_end().strip_prefix("picture ")?.split(' ');
        let name = words.next()?.to_owned();
        let size = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        let run = |word: &str| {
            let (count, colour) = word.split_once('*')?;
            let [_, red, green, blue] = u32::from_str_radix(colour, 16).ok()?.to_be_bytes();
            Some((count.parse().ok()?, [red, green, blue]))
        };
        let runs = words.map(run).collect::<Option<Vec<_>>>()?;
        let all: usize = runs.iter().map(|(count, _)| count).sum();
        let whole = all as u64 == u64::from(size.0) * u64::from(size.1);
        whole.then_some(Picture { name, size, runs })
    }

    /// Writes it as a PNG file into `dir`, and gives its place.
    ///
    /// # Errors
    /// The file cannot be written.
    pub fn save(&self, dir: &Path) -> Result<PathBuf, Error> {
        let file = dir.join(format!("{}.png", self.name));
        write(&file, &self.png())?;
        Ok(file)
    }

    /// The file format as the W3C's "Portable Network Graphics" has it, the pixels not compressed (RFC 1950, 1951).
    fn png(&self) -> Vec<u8> {
        let (width, height) = self.size;
        let mut rows = Vec::with_capacity((width as usize * 3 + 1) * height as usize);
        let mut column = 0;
        for (count, colour) in &self.runs {
            for _ in 0..*count {
                if column == 0 {
                    // A row's bytes are as they are.
                    rows.push(0);
                }
                rows.extend(colour);
                column = (column + 1) % width;
            }
        }
        let mut data = vec![0x78, 1];
        let mut blocks = rows.chunks(0xffff).peekable();
        while let Some(block) = blocks.next() {
            data.push(u8::from(blocks.peek().is_none()));
            let size = block.len() as u16;
            data.extend(size.to_le_bytes());
            data.extend((!size).to_le_bytes());
            data.extend(block);
        }
        data.extend(adler(&rows).to_be_bytes());

        let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
        // Eight bits for each of red, green and blue.
        head.extend([8, 2, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in [(b"IHDR", &head), (b"IDAT", &data), (b"IEND", &Vec::new())] {
            png.extend((data.len() as u32).to_be_bytes());
            let start = png.len();
            png.extend(kind);
            png.extend(data);
            let sum = crc(&png[start..]);
            png.extend(sum.to_be_bytes());
        }
        png
    }
}

fn adler(bytes: &[u8]) -> u32 {
    let (mut one, mut two) = (1u32, 0u32);
    for byte in bytes {
        one = (one + u32::from(*byte)) % 65521;
        two = (two + one) % 65521;
    }
    two << 16 | one
}

fn crc(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|byte| {
        (0..8).fold(byte as u32, |sum, _| {
            if sum & 1 == 1 {
                0xedb8_8320 ^ sum >> 1
            } else {
                sum >> 1
            }
        })
    });
    let step = |sum: u32, byte: &u8| table[usize::from(sum as u8 ^ byte)] ^ sum >> 8;
    !bytes.iter().fold(!0, step)
}

#[cfg(test)]
mod tests {
    use super::{Picture, adler, crc};

    #[test]
    fn a_line_is_a_picture() {
        let picture = Picture::read("picture one 2 2 3*0a0b0c 1*ff0000\n").unwrap();
        assert_eq!((picture.name.as_str(), picture.size), ("one", (2, 2)));
        assert_eq!(picture.runs, [(3, [10, 11, 12]), (1, [255, 0, 0])]);
        for line in ["picture one 2 2 3*0a0b0c", "a picture", "picture one 2 2 x"] {
            assert_eq!(Picture::read(line), None);
        }
    }

    #[test]
    fn the_sums_are_the_formats() {
        // The check values of both, for the text "123456789".
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        assert_eq!(adler(b"123456789"), 0x091e_01de);
    }
}
