//! Parses the raw diff format, which ends every field with a NUL byte.

use std::io::{self, BufRead, Read};

use super::unexpected_answer;

#[cfg(test)]
mod tests;

const MAX_FIELD_BYTES: u64 = 64 * 1024;
const REGULAR_FILE_MODE: &str = "100";

#[derive(Debug, PartialEq)]
pub enum Record {
    /// The changes that follow belong to this commit.
    Commit(String),
    /// A regular file that exists after the change.
    File(ChangedFile),
    /// A deletion, a submodule or a symlink, which have no file content to scan.
    Other,
}

#[derive(Debug, PartialEq)]
pub struct ChangedFile {
    /// Relative to the repository root.
    pub path: String,
    pub object: String,
}

/// Returns `None` at the end of the output.
pub fn read_record(source: &mut impl BufRead) -> io::Result<Option<Record>> {
    let Some(header) = read_field(source)? else {
        return Ok(None);
    };
    let header = String::from_utf8(header).map_err(|_| unexpected_answer())?;
    if !header.starts_with(':') {
        let is_commit = !header.is_empty() && header.bytes().all(|byte| byte.is_ascii_hexdigit());
        return if is_commit { Ok(Some(Record::Commit(header))) } else { Err(unexpected_answer()) };
    }
    let path = read_field(source)?.ok_or_else(unexpected_answer)?;
    let (mode, object) = new_side(&header).ok_or_else(unexpected_answer)?;
    if !mode.starts_with(REGULAR_FILE_MODE) {
        return Ok(Some(Record::Other));
    }
    let path = String::from_utf8_lossy(&path).into_owned();
    Ok(Some(Record::File(ChangedFile { path, object: object.to_owned() })))
}

/// `:<old mode> <new mode> <old id> <new id> <status>`. A merge has one colon, one
/// old mode and one old id for each parent.
fn new_side(header: &str) -> Option<(&str, &str)> {
    let fields = header.trim_start_matches(':');
    let parents = header.len() - fields.len();
    let columns: Vec<&str> = fields.split(' ').collect();
    let expected_columns = 2 * (parents + 1) + 1;
    if columns.len() != expected_columns {
        return None;
    }
    Some((columns[parents], columns[2 * parents + 1]))
}

fn read_field(source: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut field = Vec::new();
    source.by_ref().take(MAX_FIELD_BYTES).read_until(0, &mut field)?;
    match field.pop() {
        None => Ok(None),
        Some(0) => Ok(Some(field)),
        Some(_) => Err(unexpected_answer()),
    }
}
