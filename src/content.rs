use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use crate::archive;

#[cfg(test)]
mod tests;

pub const DEFAULT_MAX_BYTES: u64 = 5 * 1024 * 1024;
/// Same window git uses when it decides whether a file is binary.
const BINARY_CHECK_BYTES: usize = 8000;
const UTF16_LITTLE_ENDIAN_MARK: &[u8] = b"\xff\xfe";
const UTF16_BIG_ENDIAN_MARK: &[u8] = b"\xfe\xff";

#[derive(Debug, PartialEq)]
pub enum Content {
    /// Any encoding that extends ASCII. UTF-16 has been converted to UTF-8.
    Text(Vec<u8>),
    Binary,
    TooLarge,
    /// Not opened yet.
    Archive(Vec<u8>),
    LargeArchive,
}

impl Content {
    /// Bytes held in memory.
    pub fn len(&self) -> usize {
        match self {
            Self::Text(bytes) | Self::Archive(bytes) => bytes.len(),
            Self::Binary | Self::TooLarge | Self::LargeArchive => 0,
        }
    }
}

/// What is read of a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub max_bytes: u64,
    pub archives: Archives,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Archives {
    /// Treat them as any other binary file.
    Skip,
    Open,
}

impl From<u64> for Limits {
    fn from(max_bytes: u64) -> Self {
        Self { max_bytes, archives: Archives::Skip }
    }
}

/// Opening a pipe would block forever, so anything but a regular file is refused.
pub fn read_file(path: &Path, limits: impl Into<Limits>) -> io::Result<Content> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"));
    }
    read(&mut File::open(path)?, limits)
}

/// Reads little more than the limit. The size is judged by the bytes received,
/// because a file can grow after its size is checked.
pub fn read(source: &mut impl Read, limits: impl Into<Limits>) -> io::Result<Content> {
    let Limits { max_bytes, archives } = limits.into();
    let mut bytes = Vec::new();
    source.by_ref().take((max_bytes + 1).max(archive::HEAD_BYTES)).read_to_end(&mut bytes)?;
    if archives == Archives::Open && archive::is_archive(&bytes) {
        return read_archive(bytes, source);
    }
    let is_too_large = bytes.len() as u64 > max_bytes;
    let text = decode_utf16(&bytes).unwrap_or(bytes);
    Ok(if text.iter().take(BINARY_CHECK_BYTES).any(|&byte| byte == 0) {
        Content::Binary
    } else if is_too_large {
        Content::TooLarge
    } else {
        Content::Text(text)
    })
}

/// Archives have their own limit, because they are compressed and hold many files.
fn read_archive(mut bytes: Vec<u8>, source: &mut impl Read) -> io::Result<Content> {
    let left = (archive::MAX_ARCHIVE_BYTES + 1).saturating_sub(bytes.len() as u64);
    source.take(left).read_to_end(&mut bytes)?;
    let is_too_large = bytes.len() as u64 > archive::MAX_ARCHIVE_BYTES;
    Ok(if is_too_large { Content::LargeArchive } else { Content::Archive(bytes) })
}

/// Returns `None` without a byte order mark. Broken characters are replaced.
fn decode_utf16(bytes: &[u8]) -> Option<Vec<u8>> {
    if let Some(units) = bytes.strip_prefix(UTF16_LITTLE_ENDIAN_MARK) {
        Some(utf16_to_utf8(units, u16::from_le_bytes))
    } else {
        let units = bytes.strip_prefix(UTF16_BIG_ENDIAN_MARK)?;
        Some(utf16_to_utf8(units, u16::from_be_bytes))
    }
}

fn utf16_to_utf8(units: &[u8], to_unit: fn([u8; 2]) -> u16) -> Vec<u8> {
    let units = units.as_chunks::<2>().0.iter().map(|&unit| to_unit(unit));
    let text: String =
        char::decode_utf16(units).map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    text.into_bytes()
}
