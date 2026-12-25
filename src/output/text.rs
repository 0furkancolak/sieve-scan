use std::io::{self, Write};

use crate::detector::Finding;
use crate::report::Report;
use crate::rules::Checksum;
use crate::severity::Severity;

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
        writeln!(out, "severity: {}", severity_counts(&report.findings))?;
        write_checksum_note(&report.findings, out)?;
        writeln!(out, "{HINT}")?;
    }
    Ok(())
}

fn severity_counts(findings: &[Finding]) -> String {
    let count = |severity| findings.iter().filter(|finding| finding.severity == severity).count();
    let counts = Severity::ALL.map(|severity| (count(severity), severity));
    let present: Vec<String> = counts
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, severity)| format!("{count} {severity}"))
        .collect();
    present.join(", ")
}

fn write_checksum_note(findings: &[Finding], out: &mut impl Write) -> io::Result<()> {
    let wrong = findings.iter().filter(|finding| finding.checksum == Checksum::Mismatch).count();
    if wrong > 0 {
        writeln!(out, "note: {wrong} of these have a wrong checksum, so they are probably not real tokens")?;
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
