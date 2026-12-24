use std::time::Duration;

use crate::allowlist::{self, Allowlist};
use crate::detector::Detector;
use crate::error::ScanError;
use crate::git::{self, BlobReader};
use crate::report::Report;

pub fn scan(timeout: Duration) -> Result<Report, ScanError> {
    // Otherwise each later command would fail in its own way outside a repository.
    git::check_repository(timeout)?;
    let mut blobs = BlobReader::start(timeout)?;
    let allowlist = load_allowlist(&mut blobs)?;
    let files = git::staged_files(timeout)?;
    let detector = Detector::new()?;
    let mut report = Report::default();
    for file in files {
        if allowlist.allows_file(&file.path) {
            continue;
        }
        let content = blobs
            .read(&file.object)?
            .ok_or_else(|| ScanError::Git(format!("staged content of {} is missing", file.path)))?;
        report.add_content(&file.path, content, &detector, &allowlist);
    }
    blobs.finish()?;
    Ok(report)
}

/// Read from the index too, so the result depends only on what will be committed.
fn load_allowlist(blobs: &mut BlobReader) -> Result<Allowlist, ScanError> {
    match blobs.read(&format!(":{}", allowlist::FILE_NAME))? {
        None => Ok(Allowlist::default()),
        Some(content) => Allowlist::from_content(content),
    }
}
