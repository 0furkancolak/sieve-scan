//! What a commit or a branch would add.

use std::path::Path;
use std::time::Duration;

use crate::batch::{BatchScanner, Item, Part};
use crate::cli::Lines;
use crate::content::{Content, DEFAULT_MAX_BYTES};
use crate::detector::Detector;
use crate::error::ScanError;
use crate::git::{self, BlobReader, ChangedFile, Changes, Record};
use crate::report::Report;
use crate::settings::Settings;

pub fn scan(lines: Lines, timeout: Duration, report: Report) -> Result<Report, ScanError> {
    // Otherwise each later command would fail in its own way outside a repository.
    git::check_repository(Path::new("."), timeout)?;
    scan_changes(lines, timeout, report, || match lines {
        Lines::All => Changes::staged(timeout),
        Lines::Added => Changes::staged_with_renames(timeout),
    })
}

/// Lines that the current branch added since it left the base.
pub fn scan_diff(base: &str, timeout: Duration, report: Report) -> Result<Report, ScanError> {
    git::check_repository(Path::new("."), timeout)?;
    let base = git::resolve_commit(base, timeout)?;
    scan_changes(Lines::Added, timeout, report, || Changes::since_branching(&base, timeout))
}

fn scan_changes(
    lines: Lines,
    timeout: Duration,
    report: Report,
    list: impl FnOnce() -> Result<Changes, ScanError>,
) -> Result<Report, ScanError> {
    let mut blobs = BlobReader::start(timeout)?;
    let mut scanner = BatchScanner::new(Detector::new(load_settings(&mut blobs)?)?, report);
    let mut changes = list()?;
    while let Some(record) = changes.next()? {
        let Record::File(file) = record else {
            continue;
        };
        if scanner.allows_file(&file.path) {
            continue;
        }
        let content = read_blob(&mut blobs, &file, scanner.max_bytes())?;
        let part = match lines {
            Lines::All => Part::Everything,
            Lines::Added => Part::AddedTo(read_previous(&mut blobs, &file, scanner.max_bytes())?),
        };
        scanner.add(Item { commit: None, path: file.path, content, part });
    }
    changes.finish()?;
    blobs.finish()?;
    scanner.finish()
}

/// A new file has no older content.
fn read_previous(blobs: &mut BlobReader, file: &ChangedFile, max_bytes: u64) -> Result<Content, ScanError> {
    let nothing = Content::Text(Vec::new());
    match &file.previous {
        Some(object) => Ok(blobs.read(object, max_bytes)?.unwrap_or(nothing)),
        None => Ok(nothing),
    }
}

pub fn read_blob(blobs: &mut BlobReader, file: &ChangedFile, max_bytes: u64) -> Result<Content, ScanError> {
    let missing = || ScanError::Git(format!("the content of {} is missing", file.path));
    blobs.read(&file.object, max_bytes)?.ok_or_else(missing)
}

/// Read from the index too, so the result depends only on what will be committed.
pub fn load_settings(blobs: &mut BlobReader) -> Result<Settings, ScanError> {
    Settings::load_with(|name| blobs.read(&format!(":{name}"), DEFAULT_MAX_BYTES))
}
