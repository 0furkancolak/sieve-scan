//! One file or standard input, named by the user.

use std::io;
use std::path::{Component, Path, PathBuf};

use crate::content;
use crate::detector::Detector;
use crate::error::ScanError;
use crate::report::Report;
use crate::settings::Settings;

#[cfg(test)]
mod tests;

pub const STDIN_NAME: &str = "<stdin>";

pub fn scan_file(path: &Path, mut report: Report) -> Result<Report, ScanError> {
    let detector = current_directory_detector()?;
    let name = project_name(path);
    if detector.allows_file(&name) {
        return Ok(report);
    }
    let content = content::read_file(path, report.max_bytes)
        .map_err(|error| ScanError::io(format!("read {}", path.display()), error))?;
    report.add_requested(&name, &content, &detector);
    Ok(report)
}

pub fn scan_stdin(mut report: Report) -> Result<Report, ScanError> {
    let detector = current_directory_detector()?;
    let content = content::read(&mut io::stdin().lock(), report.max_bytes)
        .map_err(|error| ScanError::io("read standard input", error))?;
    report.add_requested(STDIN_NAME, &content, &detector);
    Ok(report)
}

fn current_directory_detector() -> Result<Detector, ScanError> {
    Detector::new(Settings::load(Path::new("."))?)
}

/// Relative to the current directory if possible, because that is how the settings
/// file there names paths. Editors usually pass absolute paths.
fn project_name(path: &Path) -> String {
    let current = std::env::current_dir().unwrap_or_default();
    let relative = path.strip_prefix(&current).unwrap_or(path);
    without_dots(relative).to_string_lossy().into_owned()
}

fn without_dots(path: &Path) -> PathBuf {
    path.components().filter(|part| *part != Component::CurDir).collect()
}
