use std::io::{self, Write};

use crate::report::Report;

#[cfg(test)]
mod tests;

const SHORT_COMMIT_LENGTH: usize = 12;
const HINT: &str = "hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help";

pub fn write_findings(report: &Report, out: &mut impl Write) -> io::Result<()> {
    for finding in &report.findings {
        if let Some(commit) = &finding.commit {
            write!(out, "{}:", commit.get(..SHORT_COMMIT_LENGTH).unwrap_or(commit))?;
        }
        let path = printable(&finding.path);
        writeln!(out, "{path}:{}: {} {}", finding.line, finding.rule, finding.secret.masked())?;
    }
    out.flush()
}

pub fn write_summary(report: &Report, out: &mut impl Write) -> io::Result<()> {
    for warning in &report.warnings {
        writeln!(out, "warning: {}", printable(warning))?;
    }
    for path in &report.too_large {
        writeln!(out, "warning: skipped {}: larger than {} bytes", printable(path), report.max_bytes)?;
    }
    for problem in &report.unreadable {
        writeln!(out, "error: could not read {}", printable(problem))?;
    }
    write!(out, "findings: {}, ", report.findings.len())?;
    if report.accepted > 0 {
        write!(out, "accepted: {}, ", report.accepted)?;
    }
    writeln!(
        out,
        "files scanned: {}, skipped: {} binary, {} too large, {} unreadable",
        report.scanned,
        report.binary,
        report.too_large.len(),
        report.unreadable.len(),
    )?;
    if !report.findings.is_empty() {
        writeln!(out, "{HINT}")?;
    }
    Ok(())
}

/// A file name can contain newlines or escape codes that would forge output.
pub fn printable(text: &str) -> String {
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
