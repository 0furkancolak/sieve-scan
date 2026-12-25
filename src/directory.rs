use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::content;
use crate::detector::Detector;
use crate::error::ScanError;
use crate::git;
use crate::parallel;
use crate::progress::Progress;
use crate::report::Report;
use crate::settings::Settings;

const GIT_DIRECTORY: &str = ".git";

struct Entry {
    /// Used to open the file.
    path: PathBuf,
    /// Relative to the scan root, used for reports and the settings.
    name: String,
}

/// What a missing file means.
#[derive(Clone, Copy, PartialEq)]
enum Missing {
    Problem,
    /// Deleted, but the deletion is not staged yet.
    Expected,
}

/// Scans only what git tracks or would add.
pub fn scan_not_ignored(root: &Path, timeout: Duration, report: Report) -> Result<Report, ScanError> {
    git::check_repository(root, timeout)?;
    let detector = Detector::new(Settings::load(root)?)?;
    let files = git::files_not_ignored(root, timeout)?;
    let entries: Vec<Entry> = files
        .iter()
        .map(|file| Entry { path: root.join(file), name: file.to_string_lossy().into_owned() })
        .collect();
    Ok(scan_entries(&entries, Missing::Expected, &detector, report))
}

pub fn scan(root: &Path, mut report: Report) -> Result<Report, ScanError> {
    let pending = list(root, "").map_err(|error| ScanError::io(format!("scan {}", root.display()), error))?;
    let detector = Detector::new(Settings::load(root)?)?;
    let entries = find_files(pending, &detector, &mut report);
    Ok(scan_entries(&entries, Missing::Problem, &detector, report))
}

/// Everything below the pending entries that is not a directory, in order.
fn find_files(mut pending: Vec<Entry>, detector: &Detector, report: &mut Report) -> Vec<Entry> {
    let mut files = Vec::new();
    // An explicit stack, so deeply nested directories cannot exhaust the call stack.
    while let Some(entry) = pending.pop() {
        match children(&entry, detector) {
            Ok(Some(children)) => pending.extend(children),
            Ok(None) => files.push(entry),
            Err(error) => report.add_unreadable(&entry.name, &error),
        }
    }
    files
}

/// Returns `None` for anything but a directory.
fn children(entry: &Entry, detector: &Detector) -> io::Result<Option<Vec<Entry>>> {
    if !fs::symlink_metadata(&entry.path)?.is_dir() {
        return Ok(None);
    }
    if detector.allows_directory(&entry.name) {
        return Ok(Some(Vec::new()));
    }
    list(&entry.path, &format!("{}/", entry.name)).map(Some)
}

fn scan_entries(entries: &[Entry], missing: Missing, detector: &Detector, mut report: Report) -> Report {
    let progress = Progress::new("files scanned", Some(entries.len()));
    let parts = parallel::map(entries, |entry| {
        let mut part = Report::new(report.max_bytes);
        match scan_file(entry, detector, &mut part) {
            Err(error) if error.kind() == io::ErrorKind::NotFound && missing == Missing::Expected => {}
            Err(error) => part.add_unreadable(&entry.name, &error),
            Ok(()) => {}
        }
        progress.advance();
        part
    });
    parts.into_iter().for_each(|part| report.append(part));
    report
}

fn scan_file(entry: &Entry, detector: &Detector, report: &mut Report) -> io::Result<()> {
    // Symlinks are not followed and pipes are not opened: they could loop or block.
    // A directory here is another repository, whose files are its own business.
    if fs::symlink_metadata(&entry.path)?.is_file() && !detector.allows_file(&entry.name) {
        let content = content::read_file(&entry.path, report.max_bytes)?;
        report.add_content(&entry.name, &content, detector);
    }
    Ok(())
}

/// Sorted in reverse, so that popping from the stack visits names in order.
fn list(directory: &Path, prefix: &str) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(directory)? {
        let item = item?;
        let file_name = item.file_name();
        if file_name == GIT_DIRECTORY {
            continue;
        }
        entries.push(Entry { path: item.path(), name: format!("{prefix}{}", file_name.to_string_lossy()) });
    }
    entries.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(entries)
}
