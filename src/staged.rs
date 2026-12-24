use std::path::Path;
use std::time::Duration;

use crate::content::{Content, DEFAULT_MAX_BYTES};
use crate::detector::Detector;
use crate::error::ScanError;
use crate::git::{self, BlobReader, ChangedFile, Changes, Record};
use crate::report::Report;
use crate::settings::{self, Settings};

pub fn scan(timeout: Duration, mut report: Report) -> Result<Report, ScanError> {
    // Otherwise each later command would fail in its own way outside a repository.
    git::check_repository(Path::new("."), timeout)?;
    let mut blobs = BlobReader::start(timeout)?;
    let detector = Detector::new(load_settings(&mut blobs)?)?;
    let mut changes = Changes::staged(timeout)?;
    while let Some(record) = changes.next()? {
        let Record::File(file) = record else {
            continue;
        };
        if !detector.allows_file(&file.path) {
            let content = read_blob(&mut blobs, &file, report.max_bytes)?;
            report.add_content(&file.path, content, &detector);
        }
    }
    changes.finish()?;
    blobs.finish()?;
    Ok(report)
}

pub fn read_blob(blobs: &mut BlobReader, file: &ChangedFile, max_bytes: u64) -> Result<Content, ScanError> {
    let missing = || ScanError::Git(format!("the content of {} is missing", file.path));
    blobs.read(&file.object, max_bytes)?.ok_or_else(missing)
}

/// Read from the index too, so the result depends only on what will be committed.
pub fn load_settings(blobs: &mut BlobReader) -> Result<Settings, ScanError> {
    match blobs.read(&format!(":{}", settings::FILE_NAME), DEFAULT_MAX_BYTES)? {
        None => Ok(Settings::default()),
        Some(content) => Settings::from_content(content),
    }
}
