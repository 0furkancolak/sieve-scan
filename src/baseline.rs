//! A file of known findings, so that only new ones make the scan fail.
//!
//! Every line holds a fingerprint, a rule and a path. The file is usually committed,
//! so the fingerprint comes from a password hash: guessing a short secret from a
//! plain hash would take no time at all.

mod fingerprint;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::content::{self, Content};
use crate::date::Date;
use crate::detector::Finding;
use crate::error::ScanError;
use crate::report::Report;
use crate::secret::Secret;
use fingerprint::{Fingerprint, Salt, fingerprints};

#[cfg(test)]
mod tests;

/// The number stands for the format and the cost of the hash.
const HEADER: &str = "sieve-scan-baseline 1";
/// Used only if an entry has a note, so that other files stay readable for older versions.
const HEADER_WITH_NOTES: &str = "sieve-scan-baseline 1 with notes";
const UNTIL_PREFIX: &str = "  until ";
const REASON_PREFIX: &str = "  reason ";
const SALT_PREFIX: &str = "salt ";
/// Makes a file that was cut off recognizable.
const END: &str = "end";
const MAX_BASELINE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Entry {
    path: String,
    rule: String,
    fingerprint: Fingerprint,
}

struct Baseline {
    salt: Salt,
    entries: BTreeMap<Entry, Note>,
}

/// Why a finding is accepted, and the last day on which it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub reason: Option<String>,
    pub until: Option<Date>,
}

impl Note {
    fn is_expired(&self, today: Date) -> bool {
        self.until.is_some_and(|until| until < today)
    }
}

/// Moves findings listed in the file out of the report.
pub fn apply(path: &Path, report: &mut Report) -> Result<(), ScanError> {
    let baseline = read(path)?;
    // The hash is slow on purpose, so only findings that could match are hashed.
    let known = fingerprints(&baseline.salt, listed(&report.findings, &baseline.entries))?;
    accept(report, |finding| find_note(finding, &baseline.entries, &known).cloned());
    Ok(())
}

/// Values whose path and rule are in the file.
fn listed<'a>(findings: &'a [Finding], entries: &BTreeMap<Entry, Note>) -> Vec<&'a Secret> {
    let places: HashSet<(&str, &str)> =
        entries.keys().map(|entry| (entry.path.as_str(), entry.rule.as_str())).collect();
    let mut secrets = Vec::new();
    for finding in findings {
        let path = escaped(&finding.path);
        let is_listed = |rule: &str| places.contains(&(path.as_str(), rule));
        secrets.extend(names(finding).filter(|(rule, _)| is_listed(rule)).map(|(_, secret)| secret));
    }
    secrets
}

/// Moves findings with a note that has not expired out of the report.
fn accept(report: &mut Report, note_of: impl Fn(&Finding) -> Option<Note>) {
    let today = Date::today();
    let total = report.findings.len();
    let mut expired = 0;
    report.findings.retain(|finding| match note_of(finding) {
        None => true,
        Some(note) => {
            let is_expired = note.is_expired(today);
            expired += usize::from(is_expired);
            is_expired
        }
    });
    report.accepted = total - report.findings.len();
    if expired > 0 {
        report.warnings.push(format!("{expired} findings were accepted until a date that has passed"));
    }
}

fn find_note<'a>(
    finding: &Finding,
    entries: &'a BTreeMap<Entry, Note>,
    known: &HashMap<Secret, Fingerprint>,
) -> Option<&'a Note> {
    names(finding)
        .find_map(|(rule, secret)| entries.get(&entry(&finding.path, rule, known.get(secret)?.clone())))
}

/// Accepts everything in the report and replaces the file. Findings that are already
/// in the file keep their note, unless it has expired and the new one has a date.
pub fn write(path: &Path, note: &Note, report: &mut Report) -> Result<(), ScanError> {
    let old = read_existing(path)?;
    let current = report.findings.iter().map(|finding| &finding.secret);
    let known = fingerprints(&old.salt, listed(&report.findings, &old.entries).into_iter().chain(current))?;
    let today = Date::today();
    let note_of = |finding: &Finding| match find_note(finding, &old.entries, &known) {
        Some(earlier) if !earlier.is_expired(today) || note.until.is_none() => earlier.clone(),
        _ => note.clone(),
    };
    let entries = report.findings.iter().filter_map(|finding| {
        Some((entry(&finding.path, &finding.rule, known.get(&finding.secret)?.clone()), note_of(finding)))
    });
    let entries = entries.collect();
    let text = render(&old.salt, &entries);
    replace_file(path, &text).map_err(|error| file_error("write", path, error))?;
    accept(report, |finding| Some(note_of(finding)));
    Ok(())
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
fn read_existing(path: &Path) -> Result<Baseline, ScanError> {
    if path.exists() {
        return read(path);
    }
    Ok(Baseline { salt: Salt::random()?, entries: BTreeMap::new() })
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

fn render(salt: &Salt, entries: &BTreeMap<Entry, Note>) -> String {
    let has_notes = entries.values().any(|note| *note != Note::default());
    let header = if has_notes { HEADER_WITH_NOTES } else { HEADER };
    let mut text = format!("{header}\n{SALT_PREFIX}{salt}\n");
    for (entry, note) in entries {
        text.push_str(&format!("{} {} {}\n", entry.fingerprint, entry.rule, entry.path));
        if let Some(until) = note.until {
            text.push_str(&format!("{UNTIL_PREFIX}{until}\n"));
        }
        if let Some(reason) = &note.reason {
            text.push_str(&format!("{REASON_PREFIX}{reason}\n"));
        }
    }
    text.push_str(END);
    text.push('\n');
    text
}

fn parse(text: &str) -> Option<Baseline> {
    let mut lines = text.lines();
    let can_have_notes = match lines.next()? {
        HEADER => false,
        HEADER_WITH_NOTES => true,
        _ => return None,
    };
    let salt = Salt::parse(lines.next()?.strip_prefix(SALT_PREFIX)?)?;
    let mut entries: Vec<(Entry, Note)> = Vec::new();
    loop {
        match lines.next()? {
            END => break,
            line if can_have_notes && line.starts_with(' ') => add_note(&mut entries.last_mut()?.1, line)?,
            line => entries.push((parse_entry(line)?, Note::default())),
        }
    }
    // Text after the end means that the file was edited or merged badly.
    lines.next().is_none().then(|| Baseline { salt, entries: entries.into_iter().collect() })
}

/// A note follows the entry it belongs to.
fn add_note(note: &mut Note, line: &str) -> Option<()> {
    if let Some(date) = line.strip_prefix(UNTIL_PREFIX) {
        note.until = Some(Date::parse(date.trim_end())?);
    } else {
        note.reason = Some(line.strip_prefix(REASON_PREFIX)?.to_owned());
    }
    Some(())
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
