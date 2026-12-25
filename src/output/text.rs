use std::io::{self, Write};

use crate::detector::Finding;
use crate::groups;
use crate::report::Report;
use crate::rules::Checksum;
use crate::severity::Severity;

#[cfg(test)]
mod tests;

const SHORT_COMMIT_LENGTH: usize = 12;
/// Longer lists are in the JSON output.
const MAX_GROUPS: usize = 10;
const MAX_PLACES: usize = 5;
const HINT: &str = "hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help";

pub fn write_findings(report: &Report, out: &mut impl Write) -> io::Result<()> {
    for finding in &report.findings {
        writeln!(out, "{}: {} {}", place(finding), finding.rule, finding.secret.masked())?;
    }
    out.flush()
}

pub fn place(finding: &Finding) -> String {
    let commit = finding.commit.as_deref().unwrap_or_default();
    let commit = commit.get(..SHORT_COMMIT_LENGTH).unwrap_or(commit);
    let separator = if commit.is_empty() { "" } else { ":" };
    format!("{commit}{separator}{}:{}", printable(&finding.path), finding.line)
}

pub fn write_summary(report: &Report, out: &mut impl Write) -> io::Result<()> {
    for warning in &report.warnings {
        writeln!(out, "warning: {}", printable(warning))?;
    }
    for path in &report.too_large {
        writeln!(out, "warning: skipped {}: larger than {} bytes", printable(path), report.limits.max_bytes)?;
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
        write_groups(&report.findings, out)?;
        writeln!(out, "severity: {}", severity_counts(&report.findings))?;
        write_checksum_note(&report.findings, out)?;
        writeln!(out, "{HINT}")?;
    }
    Ok(())
}

/// Shows where the same value is, without showing the value.
fn write_groups(findings: &[Finding], out: &mut impl Write) -> io::Result<()> {
    let groups = groups::repeated(findings);
    for group in groups.iter().take(MAX_GROUPS) {
        let places: Vec<String> =
            group.findings.iter().take(MAX_PLACES).map(|finding| place(finding)).collect();
        write!(
            out,
            "same value in {} places, {} files: {}",
            group.findings.len(),
            group.files(),
            places.join(", ")
        )?;
        let hidden = group.findings.len() - places.len();
        writeln!(out, "{}", if hidden > 0 { format!(" and {hidden} more") } else { String::new() })?;
    }
    if groups.len() > MAX_GROUPS {
        writeln!(out, "{} more values are repeated", groups.len() - MAX_GROUPS)?;
    }
    Ok(())
}

pub fn severity_counts(findings: &[Finding]) -> String {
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
