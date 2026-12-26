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
    let content = content::read_file(path, report.limits)
        .map_err(|error| ScanError::io(format!("read {}", path.display()), error))?;
    report.add_requested(&name, &content, &detector);
    Ok(report)
}

pub fn scan_stdin(mut report: Report) -> Result<Report, ScanError> {
    let detector = current_directory_detector()?;
    let content = content::read(&mut io::stdin().lock(), report.limits)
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
    if let Ok(relative) = path.strip_prefix(&current) {
        return name_of(relative);
    }
    // The same directory can have another name: `/tmp` is a symlink on macOS, letter case
    // does not matter there and on Windows, and Windows also has short names (`PROGRA~1`).
    let current = current.canonicalize().unwrap_or(current);
    let resolved = resolve_directory(path).filter(|_| path.is_absolute());
    let relative = resolved.as_deref().and_then(|path| path.strip_prefix(&current).ok());
    name_of(relative.unwrap_or(path))
}

/// Keeps the last part, which can itself be a symlink that the settings name.
fn resolve_directory(path: &Path) -> Option<PathBuf> {
    Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?))
}

/// Written with `/` on every system, like the paths in the settings and in git.
fn name_of(path: &Path) -> String {
    let name = without_dots(path).to_string_lossy().into_owned();
    if cfg!(windows) { name.replace('\\', "/") } else { name }
}

fn without_dots(path: &Path) -> PathBuf {
    path.components().filter(|part| *part != Component::CurDir).collect()
}
