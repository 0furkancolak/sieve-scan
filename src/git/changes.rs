use std::io::BufReader;
use std::process::{ChildStdout, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use super::process::{GitProcess, git, receive};
use super::raw_diff::{Record, read_record};
use crate::error::ScanError;

/// Records waiting to be scanned. When it is full git has to wait, so the memory in
/// use does not grow with the length of the history.
const QUEUE_LENGTH: usize = 256;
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
/// `-c` shows a merge only where the result differs from every parent. Everything
/// else in it was already shown by the commits that were merged.
const LIST_CHANGES: &[&str] = &[
    "diff-tree",
    "--stdin",
    "-r",
    "-c",
    "--root",
    "--raw",
    "-z",
    "--no-abbrev",
    "--no-renames",
    "--no-relative",
];

pub enum HistoryRange {
    /// Everything reachable from any branch, tag or other reference.
    Everything,
    /// Commits of the current branch that this commit does not contain.
    Since(String),
}

/// Changed files, received one by one while git is still producing them.
pub struct Changes {
    processes: Vec<GitProcess>,
    records: Receiver<Result<Option<Record>, ScanError>>,
    timeout: Duration,
}

impl Changes {
    pub fn staged(timeout: Duration) -> Result<Self, ScanError> {
        let mut diff = GitProcess::spawn(&mut git(LIST_STAGED))?;
        let output = diff.take_output()?;
        Ok(Self { processes: vec![diff], records: read_in_background(output), timeout })
    }

    /// Oldest commits first, so that a value is reported where it first appeared.
    pub fn history(range: &HistoryRange, timeout: Duration) -> Result<Self, ScanError> {
        let excluded;
        let mut arguments = vec!["rev-list", "--reverse", "--topo-order"];
        match range {
            HistoryRange::Everything => arguments.push("--all"),
            HistoryRange::Since(commit) => {
                excluded = format!("^{commit}");
                arguments.extend(["HEAD", &excluded]);
            }
        }
        let mut commits = GitProcess::spawn(&mut git(&arguments))?;
        let list = Stdio::from(commits.take_output()?);
        let mut diff = GitProcess::spawn(git(LIST_CHANGES).stdin(list))?;
        let output = diff.take_output()?;
        Ok(Self { processes: vec![commits, diff], records: read_in_background(output), timeout })
    }

    /// Returns `None` at the end.
    pub fn next(&mut self) -> Result<Option<Record>, ScanError> {
        receive(&self.records, self.timeout)?
    }

    /// Without this, a git that failed halfway would look like a short list.
    pub fn finish(self) -> Result<(), ScanError> {
        for process in self.processes {
            process.finish(self.timeout)?;
        }
        Ok(())
    }
}

fn read_in_background(output: ChildStdout) -> Receiver<Result<Option<Record>, ScanError>> {
    let (sender, receiver) = mpsc::sync_channel(QUEUE_LENGTH);
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        loop {
            let record = read_record(&mut output).map_err(|error| ScanError::io("read from git", error));
            let is_last = !matches!(record, Ok(Some(_)));
            if sender.send(record).is_err() || is_last {
                return;
            }
        }
    });
    receiver
}
