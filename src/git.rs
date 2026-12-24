//! Reads the index through the `git` program, with a time limit on every answer.

mod blobs;
mod process;

use std::io::{self, Read};
use std::process::Stdio;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::error::ScanError;
use process::{GitProcess, receive};

pub use blobs::BlobReader;

#[cfg(test)]
mod tests;

const MAX_OUTPUT_BYTES: u64 = 64 * 1024 * 1024;
const REGULAR_FILE_MODE: &str = "100";
const LIST_STAGED: &[&str] = &[
    "diff",
    "--cached",
    "--raw",
    "-z",
    "--no-abbrev",
    "--no-renames",
    "--no-relative",
    "--no-ext-diff",
    "--diff-filter=ACMT",
];

#[derive(Debug, PartialEq)]
pub struct StagedFile {
    pub path: String,
    pub object: String,
}

/// Fails with the reason git gives, for example outside a repository.
pub fn check_repository(timeout: Duration) -> Result<(), ScanError> {
    let mut process = GitProcess::spawn(&["rev-parse", "--git-dir"], Stdio::piped())?;
    let errors = read_all(process.take_errors()?, timeout)?;
    match (process.finish(timeout), first_error(&errors)) {
        (Err(ScanError::Git(_)), Some(reason)) => Err(ScanError::Git(reason)),
        (result, _) => result,
    }
}

fn first_error(errors: &[u8]) -> Option<String> {
    let errors = String::from_utf8_lossy(errors);
    let line = errors.lines().find(|line| !line.trim().is_empty())?;
    Some(line.strip_prefix("fatal: ").unwrap_or(line).to_owned())
}

/// Added, copied, modified and type-changed files, relative to the repository root.
pub fn staged_files(timeout: Duration) -> Result<Vec<StagedFile>, ScanError> {
    let mut process = GitProcess::spawn(LIST_STAGED, Stdio::inherit())?;
    let (_, stdout) = process.take_pipes()?;
    let output = read_all(stdout, timeout)?;
    process.finish(timeout)?;
    parse_raw_diff(&output).ok_or_else(|| ScanError::Git("unexpected output from git diff".to_owned()))
}

/// Reads in a thread, because pipes have no read timeout in the standard library.
fn read_all(source: impl Read + Send + 'static, timeout: Duration) -> Result<Vec<u8>, ScanError> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(read_bounded(source)));
    receive(&receiver, timeout)?.map_err(|error| ScanError::io("read from git", error))
}

fn read_bounded(source: impl Read) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    source.take(MAX_OUTPUT_BYTES + 1).read_to_end(&mut output)?;
    if output.len() as u64 > MAX_OUTPUT_BYTES {
        return Err(io::Error::other("the output is too large"));
    }
    Ok(output)
}

/// Each entry is `:<old mode> <new mode> <old id> <new id> <status>\0<path>\0`.
fn parse_raw_diff(output: &[u8]) -> Option<Vec<StagedFile>> {
    let mut files = Vec::new();
    let mut fields = output.split_inclusive(|&byte| byte == 0);
    while let Some(header) = fields.next() {
        let header = std::str::from_utf8(header.strip_suffix(b"\0")?).ok()?;
        let path = fields.next()?.strip_suffix(b"\0")?;
        let mut columns = header.strip_prefix(':')?.split(' ').skip(1);
        let mode = columns.next()?;
        let object = columns.nth(1)?;
        // Submodules and symlinks have no file content to scan.
        if mode.starts_with(REGULAR_FILE_MODE) {
            files.push(StagedFile {
                path: String::from_utf8_lossy(path).into_owned(),
                object: object.to_owned(),
            });
        }
    }
    Some(files)
}

fn unexpected_answer() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unexpected answer from git")
}
