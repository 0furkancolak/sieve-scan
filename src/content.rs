use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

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
}

impl Content {
    /// Bytes held in memory.
    pub fn len(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Binary | Self::TooLarge => 0,
        }
    }
}

/// Opening a pipe would block forever, so anything but a regular file is refused.
pub fn read_file(path: &Path, max_bytes: u64) -> io::Result<Content> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"));
    }
    read(&mut File::open(path)?, max_bytes)
}

/// Reads at most one byte past the limit. The size is judged by the bytes received,
/// because a file can grow after its size is checked.
pub fn read(source: &mut impl Read, max_bytes: u64) -> io::Result<Content> {
    let mut bytes = Vec::new();
    source.take(max_bytes + 1).read_to_end(&mut bytes)?;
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
