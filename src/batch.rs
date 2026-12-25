//! Scans content that arrives one after another, a batch at a time on all threads.

use std::collections::HashSet;

use crate::content::Content;
use crate::detector::{Detector, Finding};
use crate::error::ScanError;
use crate::parallel;
use crate::progress::Progress;
use crate::report::Report;
use crate::secret::Secret;

#[cfg(test)]
mod tests;

/// Bounds the memory in use together with the size limit of a single file.
const MAX_BATCH_BYTES: usize = 16 * 1024 * 1024;
const MAX_BATCH_ITEMS: usize = 512;

pub struct Item {
    pub commit: Option<String>,
    pub path: String,
    pub content: Content,
    pub part: Part,
}

pub enum Part {
    Everything,
    /// Only what the older content does not have.
    AddedTo(Content),
    /// Text that is not a file, so it is not counted as one.
    Message,
}

pub struct BatchScanner {
    detector: Detector,
    report: Report,
    waiting: Vec<Item>,
    waiting_bytes: usize,
    /// Path, rule and secret of everything reported, if repetitions are left out.
    reported: Option<HashSet<(String, String, Secret)>>,
    progress: Progress,
}

impl BatchScanner {
    pub fn new(detector: Detector, report: Report) -> Self {
        let progress = Progress::new("files scanned", None);
        Self { detector, report, waiting: Vec::new(), waiting_bytes: 0, reported: None, progress }
    }

    /// Reports the same secret in the same file only the first time.
    pub fn without_repetitions(self) -> Self {
        Self { reported: Some(HashSet::new()), ..self }
    }

    pub fn allows_file(&self, path: &str) -> bool {
        self.detector.allows_file(path)
    }

    pub fn max_bytes(&self) -> u64 {
        self.report.max_bytes
    }

    pub fn add(&mut self, item: Item) {
        self.waiting_bytes += item.content.len();
        if let Part::AddedTo(older) = &item.part {
            self.waiting_bytes += older.len();
        }
        self.waiting.push(item);
        if self.waiting_bytes >= MAX_BATCH_BYTES || self.waiting.len() >= MAX_BATCH_ITEMS {
            self.scan_waiting();
        }
    }

    pub fn finish(mut self) -> Result<Report, ScanError> {
        self.scan_waiting();
        Ok(self.report)
    }

    fn scan_waiting(&mut self) {
        let items = std::mem::take(&mut self.waiting);
        self.waiting_bytes = 0;
        let max_bytes = self.report.max_bytes;
        let parts = parallel::map(&items, |item| {
            let part = scan_item(item, &self.detector, max_bytes);
            self.progress.advance();
            part
        });
        for mut part in parts {
            if let Some(reported) = &mut self.reported {
                part.findings.retain(|finding| reported.insert(key(finding)));
            }
            self.report.append(part);
        }
    }
}

fn key(finding: &Finding) -> (String, String, Secret) {
    (finding.path.clone(), finding.rule.clone(), finding.secret.clone())
}

fn scan_item(item: &Item, detector: &Detector, max_bytes: u64) -> Report {
    let mut report = Report::new(max_bytes);
    report.add_content(&item.path, &item.content, detector);
    match &item.part {
        Part::Everything => {}
        Part::AddedTo(older) => {
            let older = Older::new(older, &item.path, detector, max_bytes);
            let lines = lines(&item.content);
            report.findings.retain(|finding| {
                let line = lines.get(finding.line - 1).copied().unwrap_or_default();
                older.lacks(line, &finding.secret)
            });
        }
        Part::Message => report.scanned = 0,
    }
    for finding in &mut report.findings {
        finding.commit.clone_from(&item.commit);
    }
    report
}

struct Older<'a> {
    lines: HashSet<&'a [u8]>,
    secrets: HashSet<Secret>,
}

impl<'a> Older<'a> {
    fn new(content: &'a Content, path: &str, detector: &Detector, max_bytes: u64) -> Self {
        let mut report = Report::new(max_bytes);
        report.add_content(path, content, detector);
        Self {
            lines: lines(content).into_iter().collect(),
            secrets: report.findings.into_iter().map(|finding| finding.secret).collect(),
        }
    }

    /// The line decides, as in a diff. The secret matters as well, because replacing
    /// a private key does not change the header line where it is reported.
    fn lacks(&self, line: &[u8], secret: &Secret) -> bool {
        !self.lines.contains(line) || !self.secrets.contains(secret)
    }
}

fn lines(content: &Content) -> Vec<&[u8]> {
    match content {
        Content::Text(text) => text.split(|&byte| byte == b'\n').collect(),
        Content::Binary | Content::TooLarge => Vec::new(),
    }
}
