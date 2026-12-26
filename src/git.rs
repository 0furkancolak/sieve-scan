//! Reads repositories through the `git` program, with a time limit on every answer.

mod blobs;
mod changes;
mod process;
mod raw_diff;

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::error::ScanError;
use process::{GitProcess, git, receive};

pub use blobs::BlobReader;
pub use changes::{Changes, HistoryRange};
pub use raw_diff::{ChangedFile, Record};

const MAX_OUTPUT_BYTES: u64 = 64 * 1024 * 1024;

/// Fails with the reason git gives, for example outside a repository.
pub fn check_repository(directory: &Path, timeout: Duration) -> Result<(), ScanError> {
    let mut command = git(&["rev-parse", "--git-dir"]);
    let mut process = GitProcess::spawn(command.current_dir(directory).stderr(Stdio::piped()))?;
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

/// Turns a name such as `main~3` into the id of a commit.
pub fn resolve_commit(name: &str, timeout: Duration) -> Result<String, ScanError> {
    let unknown = || ScanError::Git(format!("unknown commit {name:?}"));
    let commit = format!("{name}^{{commit}}");
    let mut command = git(&["rev-parse", "--verify", "--quiet", "--end-of-options", &commit]);
    let output = run(command.stderr(Stdio::null()), timeout).map_err(|error| match error {
        ScanError::Git(_) => unknown(),
        other => other,
    })?;
    // Older versions of git repeat the option in the output.
    let id = String::from_utf8_lossy(&output).lines().last().unwrap_or_default().to_owned();
    if id.is_empty() || name.is_empty() { Err(unknown()) } else { Ok(id) }
}

/// A shallow clone lacks older commits. CI services often create one.
pub fn is_shallow(timeout: Duration) -> Result<bool, ScanError> {
    let output = run(&mut git(&["rev-parse", "--is-shallow-repository"]), timeout)?;
    Ok(output.trim_ascii() == b"true")
}

/// Files git tracks or would add, relative to the directory and in order.
pub fn files_not_ignored(directory: &Path, timeout: Duration) -> Result<Vec<PathBuf>, ScanError> {
    let mut command = git(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"]);
    let output = run(command.current_dir(directory), timeout)?;
    let names = output.split(|&byte| byte == 0).filter(|name| !name.is_empty());
    let mut files: Vec<PathBuf> = names.map(path_from_git).collect();
    files.sort();
    // A file with a merge conflict is listed once for each version.
    files.dedup();
    Ok(files)
}

#[cfg(unix)]
fn path_from_git(name: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    PathBuf::from(std::ffi::OsString::from_vec(name.to_vec()))
}

/// Git stores names as UTF-8 on Windows, whatever the language of the system is.
#[cfg(windows)]
fn path_from_git(name: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(name).into_owned())
}

fn run(command: &mut std::process::Command, timeout: Duration) -> Result<Vec<u8>, ScanError> {
    let mut process = GitProcess::spawn(command)?;
    let output = read_all(process.take_output()?, timeout)?;
    process.finish(timeout)?;
    Ok(output)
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

fn unexpected_answer() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unexpected answer from git")
}
