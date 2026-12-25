//! A file of known findings, so that only new ones make the scan fail.
//!
//! Every line holds a fingerprint, a rule and a path. The file is usually committed,
//! so the fingerprint comes from a password hash: guessing a short secret from a
//! plain hash would take no time at all.

mod fingerprint;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::content::{self, Content};
use crate::detector::Finding;
use crate::error::ScanError;
use crate::report::Report;
use crate::secret::Secret;
use fingerprint::{Fingerprint, Salt, fingerprints};

#[cfg(test)]
mod tests;

/// The number stands for the format and the cost of the hash.
const HEADER: &str = "sieve-scan-baseline 1";
const SALT_PREFIX: &str = "salt ";
/// Makes a file that was cut off recognizable.
const END: &str = "end";
const MAX_BASELINE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct Entry {
    path: String,
    rule: String,
    fingerprint: Fingerprint,
}

struct Baseline {
    salt: Salt,
    entries: HashSet<Entry>,
}

/// Moves findings listed in the file out of the report.
pub fn apply(path: &Path, report: &mut Report) -> Result<(), ScanError> {
    let baseline = read(path)?;
    let places: HashSet<(&str, &str)> =
        baseline.entries.iter().map(|entry| (entry.path.as_str(), entry.rule.as_str())).collect();
    // The hash is slow on purpose, so only findings that could match are hashed.
    let candidates = report.findings.iter().flat_map(|finding| {
        let path = escaped(&finding.path);
        let is_listed = |rule: &str| places.contains(&(path.as_str(), rule));
        names(finding).filter(|(rule, _)| is_listed(rule)).map(|(_, secret)| secret).collect::<Vec<_>>()
    });
    let known = fingerprints(&baseline.salt, candidates)?;
    let is_accepted = |finding: &Finding| {
        names(finding).any(|(rule, secret)| {
            let fingerprint = known.get(secret);
            fingerprint.is_some_and(|fingerprint| {
                baseline.entries.contains(&entry(&finding.path, rule, fingerprint.clone()))
            })
        })
    };
    let total = report.findings.len();
    report.findings.retain(|finding| !is_accepted(finding));
    report.accepted = total - report.findings.len();
    Ok(())
}

/// Accepts everything in the report and replaces the file.
pub fn write(path: &Path, report: &mut Report) -> Result<(), ScanError> {
    let salt = existing_salt(path)?.map_or_else(Salt::random, Ok)?;
    let known = fingerprints(&salt, report.findings.iter().map(|finding| &finding.secret))?;
    let baseline = Baseline { salt, entries: entries(&report.findings, &known) };
    replace_file(path, &render(&baseline)).map_err(|error| file_error("write", path, error))?;
    report.accepted = report.findings.len();
    report.findings.clear();
    Ok(())
}

fn entries(findings: &[Finding], known: &HashMap<Secret, Fingerprint>) -> HashSet<Entry> {
    findings
        .iter()
        .filter_map(|finding| Some(entry(&finding.path, &finding.rule, known.get(&finding.secret)?.clone())))
        .collect()
}

fn entry(path: &str, rule: &str, fingerprint: Fingerprint) -> Entry {
    Entry { path: escaped(path), rule: rule.to_owned(), fingerprint }
}

/// The rule and value of a finding, then what earlier versions may have called it.
fn names(finding: &Finding) -> impl Iterator<Item = (&str, &Secret)> {
    let covered = finding.covered.iter().map(|covered| (covered.rule.as_str(), &covered.secret));
    std::iter::once((finding.rule.as_str(), &finding.secret)).chain(covered)
}

/// Keeping the salt keeps unchanged lines unchanged, which makes updates readable.
fn existing_salt(path: &Path) -> Result<Option<Salt>, ScanError> {
    if !path.exists() {
        return Ok(None);
    }
    read(path).map(|baseline| Some(baseline.salt))
}

fn read(path: &Path) -> Result<Baseline, ScanError> {
    let content = content::read_file(path, MAX_BASELINE_BYTES);
    match content.map_err(|error| file_error("read", path, error))? {
        Content::Text(bytes) => std::str::from_utf8(&bytes).ok().and_then(parse),
        Content::Binary | Content::TooLarge => None,
    }
    .ok_or_else(|| ScanError::Baseline(format!("{} is not a complete baseline file", path.display())))
}

fn file_error(action: &str, path: &Path, error: io::Error) -> ScanError {
    ScanError::io(format!("{action} the baseline {}", path.display()), error)
}

fn render(baseline: &Baseline) -> String {
    let mut entries: Vec<&Entry> = baseline.entries.iter().collect();
    entries.sort();
    let mut text = format!("{HEADER}\n{SALT_PREFIX}{}\n", baseline.salt);
    for entry in entries {
        text.push_str(&format!("{} {} {}\n", entry.fingerprint, entry.rule, entry.path));
    }
    text.push_str(END);
    text.push('\n');
    text
}

fn parse(text: &str) -> Option<Baseline> {
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let salt = Salt::parse(lines.next()?.strip_prefix(SALT_PREFIX)?)?;
    let mut entries = HashSet::new();
    loop {
        match lines.next()? {
            END => break,
            line => entries.insert(parse_entry(line)?),
        };
    }
    // Text after the end means that the file was edited or merged badly.
    lines.next().is_none().then_some(Baseline { salt, entries })
}

fn parse_entry(line: &str) -> Option<Entry> {
    let mut fields = line.splitn(3, ' ');
    let fingerprint = Fingerprint::parse(fields.next()?)?;
    let rule = fields.next()?.to_owned();
    let path = fields.next()?.to_owned();
    Some(Entry { path, rule, fingerprint })
}

/// Keeps every path on one line. Different paths stay different.
fn escaped(path: &str) -> String {
    let mut text = String::with_capacity(path.len());
    for character in path.chars() {
        if character.is_control() || character == '\\' {
            text.extend(character.escape_unicode());
        } else {
            text.push(character);
        }
    }
    text
}

/// Writes a second file first, so that an interruption cannot destroy the old one.
fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    let temporary = temporary_path(path);
    let written = fs::File::create_new(&temporary)
        .and_then(|mut file| file.write_all(text.as_bytes()).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        // The first error is the interesting one.
        let _ = fs::remove_file(&temporary);
    }
    written
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    PathBuf::from(name)
}
