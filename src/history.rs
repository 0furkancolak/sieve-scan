use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use crate::batch::{BatchScanner, Item, Part};
use crate::content::{Content, DEFAULT_MAX_BYTES};
use crate::detector::Detector;
use crate::error::ScanError;
use crate::git::{self, BlobReader, ChangedFile, Changes, HistoryRange, Record};
use crate::report::Report;
use crate::staged::{load_settings, read_blob};

const SHALLOW_WARNING: &str = "this is a shallow clone, older commits are missing and were not scanned";
/// Stands in for a path. No file name in a repository contains `<` by accident.
pub const MESSAGE_NAME: &str = "<commit message>";

pub fn scan(since: Option<&str>, timeout: Duration, mut report: Report) -> Result<Report, ScanError> {
    git::check_repository(Path::new("."), timeout)?;
    if git::is_shallow(timeout)? {
        report.warnings.push(SHALLOW_WARNING.to_owned());
    }
    let range = match since {
        Some(name) => HistoryRange::Since(git::resolve_commit(name, timeout)?),
        None => HistoryRange::Everything,
    };
    let mut blobs = BlobReader::start(timeout)?;
    let detector = Detector::new(load_settings(&mut blobs)?)?;
    // An edit elsewhere in a file repeats its secrets, but they are not news.
    let scanner = BatchScanner::new(detector, report).without_repetitions();
    let mut history = History { blobs, scanner, scanned: HashSet::new() };
    let mut changes = Changes::history(&range, timeout)?;
    let mut commit = String::new();
    while let Some(record) = changes.next()? {
        match record {
            Record::Commit(id) => {
                history.add_message(&id)?;
                commit = id;
            }
            Record::File(file) => history.add_file(&commit, file)?,
            Record::Other => {}
        }
    }
    changes.finish()?;
    history.blobs.finish()?;
    history.scanner.finish()
}

struct History {
    blobs: BlobReader,
    scanner: BatchScanner,
    /// Ids of contents that need no second look.
    scanned: HashSet<Box<str>>,
}

impl History {
    fn add_file(&mut self, commit: &str, file: ChangedFile) -> Result<(), ScanError> {
        // Allowed files are not remembered: the same content may appear elsewhere.
        if self.scanner.allows_file(&file.path) || !self.scanned.insert(file.object.as_str().into()) {
            return Ok(());
        }
        let content = read_blob(&mut self.blobs, &file, self.scanner.max_bytes())?;
        self.add(commit, file.path, content, Part::Everything);
        Ok(())
    }

    fn add_message(&mut self, commit: &str) -> Result<(), ScanError> {
        if self.scanner.allows_file(MESSAGE_NAME) {
            return Ok(());
        }
        let missing = || ScanError::Git(format!("the commit {commit} is missing"));
        let content = self.blobs.read(commit, DEFAULT_MAX_BYTES)?.ok_or_else(missing)?;
        self.add(commit, MESSAGE_NAME.to_owned(), message_of(content), Part::Message);
        Ok(())
    }

    fn add(&mut self, commit: &str, path: String, content: Content, part: Part) {
        self.scanner.add(Item { commit: Some(commit.to_owned()), path, content, part });
    }
}

/// An empty line separates the headers of a commit from its message.
fn message_of(commit: Content) -> Content {
    let Content::Text(text) = commit else {
        return commit;
    };
    let headers = text.windows(2).position(|pair| pair == b"\n\n");
    Content::Text(headers.map_or(Vec::new(), |end| text[end + 2..].to_vec()))
}
