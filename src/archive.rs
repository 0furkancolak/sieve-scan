//! Looks into zip, tar and gzip files. Archives can be built to exhaust memory or
//! time, so size, number of entries and nesting are all limited.

use std::borrow::Cow;
use std::cell::Cell;
use std::io::{self, Cursor, Read};

use flate2::read::MultiGzDecoder;

use crate::content::{self, Content};
use crate::detector::Detector;
use crate::report::Report;

#[cfg(test)]
mod tests;

/// Of the archive file itself, which has to be in memory.
pub const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
/// Of everything unpacked from one archive, including the archives in it.
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 3;
/// Enough to recognize every kind of archive.
pub const HEAD_BYTES: u64 = 512;
const ZIP_MARK: &[u8] = b"PK\x03\x04";
const GZIP_MARK: &[u8] = b"\x1f\x8b\x08";
const TAR_MARK: &[u8] = b"ustar";
const TAR_MARK_POSITION: usize = 257;
/// Between the name of an archive and the name of a file in it, as Java writes it.
const SEPARATOR: &str = "!/";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Zip,
    Gzip,
    Tar,
}

impl Kind {
    fn of(bytes: &[u8]) -> Option<Self> {
        let tar_mark = bytes.get(TAR_MARK_POSITION..TAR_MARK_POSITION + TAR_MARK.len());
        if bytes.starts_with(ZIP_MARK) {
            Some(Self::Zip)
        } else if bytes.starts_with(GZIP_MARK) {
            Some(Self::Gzip)
        } else {
            (tar_mark == Some(TAR_MARK)).then_some(Self::Tar)
        }
    }
}

pub fn is_archive(bytes: &[u8]) -> bool {
    Kind::of(bytes).is_some()
}

/// Adds every file in the archive to the report.
pub fn scan(name: &str, bytes: &[u8], detector: &Detector, report: &mut Report) {
    let budget = Budget { bytes: Cell::new(MAX_UNPACKED_BYTES), entries: Cell::new(MAX_ENTRIES) };
    Unpacker { detector, report, budget: &budget }.open(name, bytes, 1);
}

struct Budget {
    bytes: Cell<u64>,
    entries: Cell<usize>,
}

impl Budget {
    fn use_entry(&self) -> io::Result<()> {
        let left = self.entries.get().checked_sub(1).ok_or_else(|| io::Error::other("too many entries"))?;
        self.entries.set(left);
        Ok(())
    }
}

/// Counts what is unpacked and fails when it becomes too much.
struct Metered<'a, R> {
    source: R,
    budget: &'a Budget,
}

impl<R: Read> Read for Metered<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let length = self.source.read(buffer)?;
        let left = self.budget.bytes.get().checked_sub(length as u64);
        self.budget.bytes.set(left.ok_or_else(|| io::Error::other("too much unpacked data"))?);
        Ok(length)
    }
}

struct Unpacker<'a> {
    detector: &'a Detector,
    report: &'a mut Report,
    budget: &'a Budget,
}

impl Unpacker<'_> {
    fn open(&mut self, name: &str, bytes: &[u8], depth: usize) {
        let result = match Kind::of(bytes) {
            _ if depth > MAX_DEPTH => Err(io::Error::other("too many archives inside each other")),
            Some(Kind::Zip) => self.open_zip(name, bytes, depth),
            Some(Kind::Gzip) => self.open_gzip(name, bytes, depth),
            Some(Kind::Tar) => self.open_tar(name, bytes, depth),
            None => Ok(()),
        };
        if let Err(error) = result {
            self.report.add_unreadable(name, &error);
        }
    }

    fn open_zip(&mut self, name: &str, bytes: &[u8], depth: usize) -> io::Result<()> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        for index in 0..archive.len() {
            self.budget.use_entry()?;
            let entry_name = archive.name_for_index(index).and_then(Result::ok);
            let entry_name = entry_name.map_or_else(|| format!("entry {index}"), Cow::into_owned);
            let path = format!("{name}{SEPARATOR}{entry_name}");
            // One entry can be encrypted or damaged while the others are fine.
            match archive.by_index(index) {
                Ok(entry) if entry.is_file() => self.add_entry(path, entry, depth),
                Ok(_directory_or_link) => {}
                Err(error) => self.report.add_unreadable(&path, &error.into()),
            }
        }
        Ok(())
    }

    /// Usually a compressed tar file, otherwise a single compressed file.
    fn open_gzip(&mut self, name: &str, bytes: &[u8], depth: usize) -> io::Result<()> {
        let mut unpacked = Metered { source: MultiGzDecoder::new(bytes), budget: self.budget };
        let mut head = Vec::new();
        unpacked.by_ref().take(HEAD_BYTES).read_to_end(&mut head)?;
        let is_tar = Kind::of(&head) == Some(Kind::Tar);
        let whole = Cursor::new(head).chain(unpacked);
        if is_tar {
            return self.open_tar(name, whole, depth);
        }
        self.budget.use_entry()?;
        let inner = name.rsplit('/').next().unwrap_or(name).trim_end_matches(".gz");
        self.add(format!("{name}{SEPARATOR}{inner}"), whole, depth);
        Ok(())
    }

    fn open_tar(&mut self, name: &str, source: impl Read, depth: usize) -> io::Result<()> {
        for entry in tar::Archive::new(source).entries()? {
            self.budget.use_entry()?;
            let entry = entry?;
            if entry.header().entry_type().is_file() {
                let path = format!("{name}{SEPARATOR}{}", String::from_utf8_lossy(&entry.path_bytes()));
                self.add(path, entry, depth);
            }
        }
        Ok(())
    }

    fn add_entry(&mut self, path: String, source: impl Read, depth: usize) {
        let budget = self.budget;
        self.add(path, Metered { source, budget }, depth);
    }

    fn add(&mut self, path: String, mut source: impl Read, depth: usize) {
        if self.detector.allows_file(&path) {
            return;
        }
        match content::read(&mut source, self.report.limits) {
            Ok(Content::Archive(bytes)) => self.open(&path, &bytes, depth + 1),
            Ok(content) => self.report.add_content(&path, &content, self.detector),
            Err(error) => self.report.add_unreadable(&path, &error),
        }
    }
}
