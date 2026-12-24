use std::time::Duration;

use crate::content::Content;
use crate::detector::Detector;
use crate::error::ScanError;
use crate::git::{self, BlobReader};
use crate::report::Report;
use crate::settings::{self, Settings};

pub fn scan(timeout: Duration, mut report: Report) -> Result<Report, ScanError> {
    // Otherwise each later command would fail in its own way outside a repository.
    git::check_repository(timeout)?;
    let mut blobs = BlobReader::start(timeout, report.max_bytes)?;
    let detector = Detector::new(load_settings(&mut blobs)?)?;
    for file in git::staged_files(timeout)? {
        if detector.allows_file(&file.path) {
            continue;
        }
        let content = read_blob(&mut blobs, &file.object, &file.path)?;
        report.add_content(&file.path, content, &detector);
    }
    blobs.finish()?;
    Ok(report)
}

pub fn read_blob(blobs: &mut BlobReader, object: &str, path: &str) -> Result<Content, ScanError> {
    blobs.read(object)?.ok_or_else(|| ScanError::Git(format!("the content of {path} is missing")))
}

/// Read from the index too, so the result depends only on what will be committed.
pub fn load_settings(blobs: &mut BlobReader) -> Result<Settings, ScanError> {
    match blobs.read(&format!(":{}", settings::FILE_NAME))? {
        None => Ok(Settings::default()),
        Some(content) => Settings::from_content(content),
    }
}
