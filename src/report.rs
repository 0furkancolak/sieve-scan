use std::io::{self, Write};

use crate::allowlist::Allowlist;
use crate::content::{Content, MAX_FILE_BYTES};
use crate::detector::{Detector, Finding};
use crate::error::ScanError;

#[cfg(test)]
mod tests;

const EXIT_CLEAN: u8 = 0;
const EXIT_FOUND: u8 = 1;
pub const EXIT_ERROR: u8 = 2;
const HINT: &str = "hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help";

#[derive(Default)]
pub struct Report {
    findings: Vec<Finding>,
    scanned: usize,
    binary: usize,
    too_large: Vec<String>,
    unreadable: Vec<String>,
}

impl Report {
    pub fn add_content(&mut self, path: &str, content: Content, detector: &Detector, allowlist: &Allowlist) {
        match content {
            Content::TooLarge => self.too_large.push(path.to_owned()),
            Content::Binary => self.binary += 1,
            Content::Text(bytes) => {
                self.scanned += 1;
                self.findings.extend(detector.scan(path, &bytes, allowlist));
            }
        }
    }

    pub fn add_unreadable(&mut self, path: &str, error: &io::Error) {
        self.unreadable.push(format!("{path}: {error}"));
    }

    pub fn exit_code(&self) -> u8 {
        if !self.findings.is_empty() {
            EXIT_FOUND
        } else if !self.unreadable.is_empty() {
            EXIT_ERROR
        } else {
            EXIT_CLEAN
        }
    }

    pub fn write(&self) -> Result<(), ScanError> {
        unless_closed(self.write_findings(&mut io::stdout().lock()))
            .and_then(|()| unless_closed(self.write_summary(&mut io::stderr().lock())))
            .map_err(|error| ScanError::io("write the report", error))
    }

    fn write_findings(&self, out: &mut impl Write) -> io::Result<()> {
        for finding in &self.findings {
            let path = printable(&finding.path);
            let (line, rule, masked) = (finding.line, finding.rule, &finding.masked);
            writeln!(out, "{path}:{line}: {rule} {masked}")?;
        }
        out.flush()
    }

    fn write_summary(&self, out: &mut impl Write) -> io::Result<()> {
        for path in &self.too_large {
            let path = printable(path);
            writeln!(out, "warning: skipped {path}: larger than {MAX_FILE_BYTES} bytes")?;
        }
        for problem in &self.unreadable {
            writeln!(out, "error: could not read {}", printable(problem))?;
        }
        writeln!(
            out,
            "findings: {}, files scanned: {}, skipped: {} binary, {} too large, {} unreadable",
            self.findings.len(),
            self.scanned,
            self.binary,
            self.too_large.len(),
            self.unreadable.len(),
        )?;
        if !self.findings.is_empty() {
            writeln!(out, "{HINT}")?;
        }
        Ok(())
    }
}

/// A reader such as `head` may stop early. That is its choice and not a failure.
fn unless_closed(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

pub fn write_text(text: &str) -> Result<(), ScanError> {
    unless_closed(io::stdout().write_all(text.as_bytes()))
        .map_err(|error| ScanError::io("write the output", error))
}

pub fn write_error(error: &ScanError) -> io::Result<()> {
    writeln!(io::stderr(), "error: {}", printable(&error.to_string()))
}

/// A file name can contain newlines or escape codes that would forge output.
fn printable(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() {
            safe.extend(character.escape_unicode());
        } else {
            safe.push(character);
        }
    }
    safe
}
