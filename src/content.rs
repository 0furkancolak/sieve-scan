use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

#[cfg(test)]
mod tests;

pub const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// Same window git uses when it decides whether a file is binary.
const BINARY_CHECK_BYTES: usize = 8000;

#[derive(Debug, PartialEq)]
pub enum Content {
    Text(Vec<u8>),
    Binary,
    TooLarge,
}

/// Opening a pipe would block forever, so anything but a regular file is refused.
pub fn read_file(path: &Path) -> io::Result<Content> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"));
    }
    read(&mut File::open(path)?)
}

/// Reads at most one byte past the limit. The size is judged by the bytes received,
/// because a file can grow after its size is checked.
pub fn read(source: &mut impl Read) -> io::Result<Content> {
    let mut bytes = Vec::new();
    source.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    Ok(classify(bytes))
}

fn classify(bytes: Vec<u8>) -> Content {
    if bytes.iter().take(BINARY_CHECK_BYTES).any(|&byte| byte == 0) {
        Content::Binary
    } else if bytes.len() as u64 > MAX_FILE_BYTES {
        Content::TooLarge
    } else {
        Content::Text(bytes)
    }
}
