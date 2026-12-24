use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::content;
use crate::detector::Detector;
use crate::error::ScanError;
use crate::report::Report;
use crate::settings::Settings;

const GIT_DIRECTORY: &str = ".git";

struct Entry {
    /// Used to open the file.
    path: PathBuf,
    /// Relative to the scan root, used for reports and the settings.
    name: String,
}

pub fn scan(root: &Path, mut report: Report) -> Result<Report, ScanError> {
    let mut pending =
        list(root, "").map_err(|error| ScanError::io(format!("scan {}", root.display()), error))?;
    let detector = Detector::new(Settings::load(root)?)?;
    // An explicit stack, so deeply nested directories cannot exhaust the call stack.
    while let Some(entry) = pending.pop() {
        match visit(&entry, &detector, &mut report) {
            Ok(children) => pending.extend(children),
            Err(error) => report.add_unreadable(&entry.name, &error),
        }
    }
    Ok(report)
}

/// Scans a file, or returns the children of a directory.
fn visit(entry: &Entry, detector: &Detector, report: &mut Report) -> io::Result<Vec<Entry>> {
    // Symlinks are not followed and pipes are not opened: they could loop or block.
    let kind = fs::symlink_metadata(&entry.path)?.file_type();
    if kind.is_dir() && !detector.allows_directory(&entry.name) {
        return list(&entry.path, &format!("{}/", entry.name));
    }
    if kind.is_file() && !detector.allows_file(&entry.name) {
        let content = content::read_file(&entry.path, report.max_bytes)?;
        report.add_content(&entry.name, content, detector);
    }
    Ok(Vec::new())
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
