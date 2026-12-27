//! Packs what a run sees as its file system: the loader, the program and the files beside it, in one tar.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::Ground;
use crate::error::{Error, read, write};

/// Where the loader is in it.
pub(crate) const LOADER: &str = "/bin/oxios-loader";

/// What the loader needs of a Linux to draw by Vulkan: where it looks for a file, and where the packages have it.
const LINUX: [(&str, &str); 3] = [
    ("lib/ld-musl-aarch64.so.1", "lib/ld-musl-aarch64.so.1"),
    ("usr/lib/libgcc_s.so.1", "usr/lib/libgcc_s.so.1"),
    (
        "usr/lib/libvulkan.so.1",
        "usr/lib/chromium/libvk_swiftshader.so",
    ),
];

/// The one font of the test ground, where the loader says that it is, and where it lies here.
const FONT: [&str; 2] = [
    "System/Library/Fonts/Roboto-Regular.ttf",
    concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Roboto-Regular.ttf"),
];

/// A packed image.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Image {
    /// The tar.
    pub file: PathBuf,
    /// The seconds it took, the loader's build among them.
    pub took: f64,
}

impl Ground {
    /// Builds the loader and packs it with a font and `files`: the name of each in the image, without a `/` before it, and where it is
    /// here. `title` names the image, and one of the same name is written over.
    ///
    /// # Errors
    /// The loader does not build, or a file is not there or has too long a name.
    pub fn pack(&self, title: &str, files: &[(String, PathBuf)]) -> Result<Image, Error> {
        let start = Instant::now();
        let [font, from] = FONT;
        let mut all = vec![
            (LOADER[1..].to_owned(), self.loader()?),
            (font.to_owned(), from.into()),
        ];
        if let Some(linux) = &self.linux {
            all.extend(LINUX.map(|(name, from)| (name.to_owned(), linux.join(from))));
        }
        all.extend_from_slice(files);
        let mut tar = Vec::new();
        for directory in directories(&all) {
            member(&mut tar, &directory, None)?;
        }
        for (name, from) in &all {
            member(&mut tar, name, Some(&read(from)?))?;
        }
        // Two empty blocks end it.
        tar.resize(tar.len() + 1024, 0);
        let file = self.target.join("images").join(format!("{title}.tar"));
        write(&file, &tar)?;
        Ok(Image {
            file,
            took: start.elapsed().as_secs_f64(),
        })
    }
}

/// The files of the directory `from` and of those in it, for [`Ground::pack`]: as they lie, in a directory `to` of the image.
///
/// # Errors
/// A directory cannot be read.
pub fn folder(from: &Path, to: &str) -> Result<Vec<(String, PathBuf)>, Error> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(from).map_err(|e| Error::at(from, e))? {
        let path = entry.map_err(|e| Error::at(from, e))?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{to}/{name}");
        match path.is_dir() {
            true => all.extend(folder(&path, &name)?),
            false => all.push((name, path)),
        }
    }
    all.sort();
    Ok(all)
}

/// Every directory that `files` lie in, and one for what a program writes, each after the one it is in.
fn directories(files: &[(String, PathBuf)]) -> BTreeSet<String> {
    let slashes =
        |name: &str| -> Vec<usize> { name.match_indices('/').map(|(at, _)| at).collect() };
    let of = |(name, _): &(String, PathBuf)| -> Vec<String> {
        let ends = slashes(name).into_iter();
        ends.map(|end| name[..=end].to_owned()).collect()
    };
    let all = files.iter().flat_map(of);
    all.chain(["tmp/".to_owned()]).collect()
}

/// Adds a file, or with no bytes a directory, in the form POSIX calls `ustar`.
fn member(tar: &mut Vec<u8>, name: &str, bytes: Option<&[u8]>) -> Result<(), Error> {
    if name.len() > 100 {
        return Err(Error::new(format!(
            "{name} is too long a name for an image"
        )));
    }
    let size = bytes.map_or(0, <[u8]>::len);
    let kind = if bytes.is_some() { '0' } else { '5' };
    let mode = 0o755;
    let header = |sum: &str| {
        format!(
            "{name:\0<100}{mode:07o}\0{:07o}\0{:07o}\0{size:011o}\0{:011o}\0{sum}{kind}{:\0<100}ustar\x0000{:\0<247}",
            0, 0, 0, "", ""
        )
    };
    // The header's own sum is taken with spaces in its place.
    let sum: u32 = header(&" ".repeat(8)).bytes().map(u32::from).sum();
    tar.extend(header(&format!("{sum:06o}\0 ")).bytes());
    tar.extend(bytes.unwrap_or_default());
    tar.resize(tar.len().next_multiple_of(512), 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{directories, member};

    #[test]
    fn a_member_is_a_header_and_whole_blocks() {
        let mut tar = Vec::new();
        member(&mut tar, "app/", None).unwrap();
        member(&mut tar, "app/x", Some(&[7; 513])).unwrap();
        assert_eq!(tar.len(), 512 + 512 + 1024);
        assert_eq!(&tar[257..265], b"ustar\x0000");
        assert_eq!((tar[156], tar[512 + 156]), (b'5', b'0'));
        assert_eq!(&tar[512 + 124..512 + 136], b"00000001001\0");
        let sum: u32 = tar[..512].iter().map(|b| u32::from(*b)).sum();
        let own: u32 = tar[148..156].iter().map(|b| u32::from(*b)).sum();
        assert_eq!(
            &tar[148..154],
            format!("{:06o}", sum - own + 8 * 32).as_bytes()
        );
        assert!(member(&mut tar, &"x".repeat(101), None).is_err());
    }

    #[test]
    fn a_directory_is_after_the_one_it_is_in() {
        let files = ["app/a/b", "app/x", "day.txt"].map(|name| (name.to_owned(), "".into()));
        let all: Vec<String> = directories(&files).into_iter().collect();
        assert_eq!(all, ["app/", "app/a/", "tmp/"]);
    }
}
