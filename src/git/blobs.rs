use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use super::process::{GitProcess, git, receive};
use super::unexpected_answer;
use crate::content::{self, Content, Limits};
use crate::error::ScanError;

#[cfg(test)]
mod tests;

const MAX_HEADER_BYTES: u64 = 4096;

struct Request {
    object: String,
    limits: Limits,
}

type Answer = io::Result<Option<Content>>;

/// One `git cat-file --batch` process that answers a request at a time.
///
/// Pipes have no read timeout in the standard library, so a thread does the
/// blocking work and this side waits on a channel instead.
pub struct BlobReader {
    process: GitProcess,
    requests: Sender<Request>,
    answers: Receiver<Answer>,
    timeout: Duration,
}

impl BlobReader {
    pub fn start(timeout: Duration) -> Result<Self, ScanError> {
        let mut process = GitProcess::spawn(git(&["cat-file", "--batch"]).stdin(Stdio::piped()))?;
        let (stdin, stdout) = (process.take_input()?, process.take_output()?);
        let (requests, incoming) = mpsc::channel();
        let (outgoing, answers) = mpsc::channel();
        thread::spawn(move || serve(stdin, BufReader::new(stdout), &incoming, &outgoing));
        Ok(Self { process, requests, answers, timeout })
    }

    /// Returns `None` if the index or the object database has no such object.
    pub fn read(&mut self, object: &str, limits: impl Into<Limits>) -> Result<Option<Content>, ScanError> {
        // If the thread is gone, `receive` reports it.
        let _ = self.requests.send(Request { object: object.to_owned(), limits: limits.into() });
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
    requests: &Receiver<Request>,
    answers: &Sender<Answer>,
) {
    for Request { object, limits } in requests {
        let answer = writeln!(stdin, "{object}")
            .and_then(|()| stdin.flush())
            .and_then(|()| read_answer(&mut stdout, limits));
        let failed = answer.is_err();
        if answers.send(answer).is_err() || failed {
            return;
        }
    }
}

/// An answer is `<id> <kind> <size>\n<content>\n` or `<name> missing\n`.
fn read_answer(stdout: &mut impl BufRead, limits: impl Into<Limits>) -> Answer {
    let mut header = String::new();
    stdout.by_ref().take(MAX_HEADER_BYTES).read_line(&mut header)?;
    if header.is_empty() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let header = header.strip_suffix('\n').ok_or_else(unexpected_answer)?;
    if header.ends_with(" missing") {
        return Ok(None);
    }
    let size = size_in(header).ok_or_else(unexpected_answer)?;
    let content = read_content(stdout, size, limits.into())?;
    expect_newline(stdout)?;
    Ok(Some(content))
}

fn size_in(header: &str) -> Option<u64> {
    let (_, size) = header.split_once(" blob ").or_else(|| header.split_once(" commit "))?;
    size.parse().ok()
}

fn read_content(stdout: &mut impl BufRead, size: u64, limits: Limits) -> io::Result<Content> {
    let mut blob = stdout.take(size);
    let content = content::read(&mut blob, limits)?;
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
