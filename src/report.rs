use std::io;

use crate::archive;
use crate::content::{Content, Limits};
use crate::detector::{Detector, Finding};
use crate::severity::Severity;

#[cfg(test)]
mod tests;

const LARGE_ARCHIVE: &str = "archives larger than 64 MiB are not opened";
const EXIT_CLEAN: u8 = 0;
const EXIT_FOUND: u8 = 1;
pub const EXIT_ERROR: u8 = 2;

pub struct Report {
    pub findings: Vec<Finding>,
    /// Findings left out because a baseline lists them.
    pub accepted: usize,
    pub scanned: usize,
    pub binary: usize,
    pub too_large: Vec<String>,
    pub unreadable: Vec<String>,
    /// Reasons why the result may be incomplete.
    pub warnings: Vec<String>,
    pub limits: Limits,
}

impl Report {
    pub fn new(limits: impl Into<Limits>) -> Self {
        Self {
            findings: Vec::new(),
            accepted: 0,
            scanned: 0,
            binary: 0,
            too_large: Vec::new(),
            unreadable: Vec::new(),
            warnings: Vec::new(),
            limits: limits.into(),
        }
    }

    pub fn add_content(&mut self, path: &str, content: &Content, detector: &Detector) {
        match content {
            Content::TooLarge => self.too_large.push(path.to_owned()),
            Content::Binary => self.binary += 1,
            Content::Text(text) => {
                self.scanned += 1;
                self.findings.extend(detector.scan(path, text));
            }
            Content::Archive(bytes) => archive::scan(path, bytes, detector, self),
            Content::LargeArchive => self.warnings.push(format!("skipped {path}: {LARGE_ARCHIVE}")),
        }
    }

    /// For input named by the user, where skipping would hide that nothing was scanned.
    pub fn add_requested(&mut self, path: &str, content: &Content, detector: &Detector) {
        match content {
            Content::TooLarge => {
                self.unreadable.push(format!("{path}: larger than {} bytes", self.limits.max_bytes));
            }
            Content::LargeArchive => self.unreadable.push(format!("{path}: {LARGE_ARCHIVE}")),
            _ => self.add_content(path, content, detector),
        }
    }

    /// Adds the result of another part of the same scan.
    pub fn append(&mut self, part: Self) {
        self.findings.extend(part.findings);
        self.accepted += part.accepted;
        self.scanned += part.scanned;
        self.binary += part.binary;
        self.too_large.extend(part.too_large);
        self.unreadable.extend(part.unreadable);
        self.warnings.extend(part.warnings);
    }

    pub fn add_unreadable(&mut self, path: &str, error: &io::Error) {
        self.unreadable.push(format!("{path}: {error}"));
    }

    /// Findings below the given severity are shown but do not fail the scan.
    pub fn exit_code(&self, fail_on: Severity) -> u8 {
        if self.findings.iter().any(|finding| finding.severity >= fail_on) {
            EXIT_FOUND
        } else if !self.unreadable.is_empty() {
            EXIT_ERROR
        } else {
            EXIT_CLEAN
        }
    }
}
