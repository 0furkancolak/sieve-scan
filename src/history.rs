use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use crate::detector::{Detector, Finding};
use crate::error::ScanError;
use crate::git::{self, BlobReader, ChangedFile, Changes, HistoryRange, Record};
use crate::report::Report;
use crate::secret::Secret;
use crate::staged::{load_settings, read_blob};

const SHALLOW_WARNING: &str = "this is a shallow clone, older commits are missing and were not scanned";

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
    let mut history = History { blobs, detector, report, scanned: HashSet::new(), reported: HashSet::new() };
    let mut changes = Changes::history(&range, timeout)?;
    let mut commit = String::new();
    while let Some(record) = changes.next()? {
        match record {
            Record::Commit(id) => commit = id,
            Record::File(file) => history.scan_file(&commit, &file)?,
            Record::Other => {}
        }
    }
    changes.finish()?;
    history.blobs.finish()?;
    Ok(history.report)
}

struct History {
    blobs: BlobReader,
    detector: Detector,
    report: Report,
    /// Ids of contents that need no second look.
    scanned: HashSet<Box<str>>,
    /// Path, rule and secret of everything in the report.
    reported: HashSet<(String, String, Secret)>,
}

impl History {
    fn scan_file(&mut self, commit: &str, file: &ChangedFile) -> Result<(), ScanError> {
        // Allowed files are not remembered: the same content may appear elsewhere.
        if self.detector.allows_file(&file.path) || !self.scanned.insert(file.object.as_str().into()) {
            return Ok(());
        }
        let content = read_blob(&mut self.blobs, file, self.report.max_bytes)?;
        if let Some(text) = self.report.count(&file.path, content) {
            for finding in self.detector.scan(&file.path, &text) {
                self.add(commit, finding);
            }
        }
        Ok(())
    }

    /// An edit elsewhere in a file repeats its secrets, but they are not news.
    fn add(&mut self, commit: &str, mut finding: Finding) {
        let key = (finding.path.clone(), finding.rule.clone(), finding.secret.clone());
        if self.reported.insert(key) {
            finding.commit = Some(commit.to_owned());
            self.report.findings.push(finding);
        }
    }
}
