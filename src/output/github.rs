//! Workflow commands that GitHub Actions turns into annotations on the changed files.

use std::io::{self, Write};

use super::{file_of, remark};
use crate::detector::Finding;
use crate::report::Report;
use crate::severity::Severity;

#[cfg(test)]
mod tests;

pub fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    for finding in &report.findings {
        let level = level(finding.severity);
        writeln!(
            out,
            "::{level} {}title={}::{}",
            file(finding),
            property(&finding.rule),
            data(&remark(finding))
        )?;
    }
    out.flush()
}

fn file(finding: &Finding) -> String {
    match file_of(finding) {
        Some(path) => format!("file={},line={},", property(path), finding.line),
        None => String::new(),
    }
}

fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical | Severity::High => "error",
        Severity::Medium => "warning",
        Severity::Low => "notice",
    }
}

/// Without this, a file name could forge another command.
fn data(text: &str) -> String {
    text.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}

fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}
