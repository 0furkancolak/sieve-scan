use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use super::process::{GitProcess, receive};
use super::unexpected_answer;
use crate::content::{self, Content};
use crate::error::ScanError;

#[cfg(test)]
mod tests;

const MAX_HEADER_BYTES: u64 = 4096;

type Answer = io::Result<Option<Content>>;

/// One `git cat-file --batch` process that answers a request at a time.
///
/// Pipes have no read timeout in the standard library, so a thread does the
/// blocking work and this side waits on a channel instead.
pub struct BlobReader {
    process: GitProcess,
    requests: Sender<String>,
    answers: Receiver<Answer>,
    timeout: Duration,
}

impl BlobReader {
    pub fn start(timeout: Duration, max_bytes: u64) -> Result<Self, ScanError> {
        let mut process = GitProcess::spawn(&["cat-file", "--batch"], Stdio::inherit())?;
        let (stdin, stdout) = process.take_pipes()?;
        let (requests, incoming) = mpsc::channel();
        let (outgoing, answers) = mpsc::channel();
        thread::spawn(move || serve(stdin, BufReader::new(stdout), &incoming, &outgoing, max_bytes));
        Ok(Self { process, requests, answers, timeout })
    }

    /// Returns `None` if the index or the object database has no such object.
    pub fn read(&mut self, object: &str) -> Result<Option<Content>, ScanError> {
        // If the thread is gone, `receive` reports it.
        let _ = self.requests.send(object.to_owned());
        receive(&self.answers, self.timeout)?.map_err(describe_failure)
    }

    pub fn finish(self) -> Result<(), ScanError> {
        // Ends the thread, which closes git's input and lets it exit.
        drop(self.requests);
        self.process.finish(self.timeout)
    }
}

/// If git ends early, chance decides whether writing or reading fails first.
fn describe_failure(error: io::Error) -> ScanError {
    match error.kind() {
        io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof => {
            ScanError::Git("stopped unexpectedly".to_owned())
        }
        _ => ScanError::io("read content from git", error),
    }
}

fn serve(
    mut stdin: impl Write,
    mut stdout: impl BufRead,
    requests: &Receiver<String>,
    answers: &Sender<Answer>,
    max_bytes: u64,
) {
    for object in requests {
        let answer = writeln!(stdin, "{object}")
            .and_then(|()| stdin.flush())
            .and_then(|()| read_answer(&mut stdout, max_bytes));
        let failed = answer.is_err();
        if answers.send(answer).is_err() || failed {
            return;
        }
    }
}

/// An answer is `<id> blob <size>\n<content>\n` or `<name> missing\n`.
fn read_answer(stdout: &mut impl BufRead, max_bytes: u64) -> Answer {
    let mut header = String::new();
    stdout.by_ref().take(MAX_HEADER_BYTES).read_line(&mut header)?;
    if header.is_empty() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let header = header.strip_suffix('\n').ok_or_else(unexpected_answer)?;
    if header.ends_with(" missing") {
        return Ok(None);
    }
    let size =
        header.split_once(" blob ").and_then(|(_, size)| size.parse().ok()).ok_or_else(unexpected_answer)?;
    let content = read_content(stdout, size, max_bytes)?;
    expect_newline(stdout)?;
    Ok(Some(content))
}

fn read_content(stdout: &mut impl BufRead, size: u64, max_bytes: u64) -> io::Result<Content> {
    let mut blob = stdout.take(size);
    let content = content::read(&mut blob, max_bytes)?;
    // The rest of a large blob must be consumed to reach the next answer.
    io::copy(&mut blob, &mut io::sink())?;
    if blob.limit() > 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(content)
}

fn expect_newline(stdout: &mut impl BufRead) -> io::Result<()> {
    let mut end = [0];
    stdout.read_exact(&mut end)?;
    if end != *b"\n" {
        return Err(unexpected_answer());
    }
    Ok(())
}
