use std::fmt;
use std::io;
use std::time::Duration;

#[derive(Debug)]
pub enum ScanError {
    Usage(String),
    Io { action: String, source: io::Error },
    Settings { file: String, line: usize, reason: String },
    SettingsFile { file: String, reason: String },
    Baseline(String),
    Git(String),
    GitTimeout(Duration),
    Rule(regex::Error),
}

impl ScanError {
    pub fn io(action: impl Into<String>, source: io::Error) -> Self {
        Self::Io { action: action.into(), source }
    }

    pub fn settings(file: &str, line: usize, reason: String) -> Self {
        Self::Settings { file: file.to_owned(), line, reason }
    }

    pub fn settings_file(file: &str, reason: &str) -> Self {
        Self::SettingsFile { file: file.to_owned(), reason: reason.to_owned() }
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(reason) => write!(f, "{reason} (see --help)"),
            Self::Io { action, source } => write!(f, "cannot {action}: {source}"),
            Self::Settings { file, line, reason } => write!(f, "{file}:{line}: {reason}"),
            Self::SettingsFile { file, reason } => write!(f, "{file}: {reason}"),
            Self::Baseline(reason) => write!(f, "{reason}"),
            Self::Git(reason) => write!(f, "git: {reason}"),
            Self::GitTimeout(limit) => {
                write!(f, "git did not answer within {} seconds", limit.as_secs())
            }
            Self::Rule(source) => write!(f, "invalid pattern: {source}"),
        }
    }
}

impl std::error::Error for ScanError {}

impl From<regex::Error> for ScanError {
    fn from(source: regex::Error) -> Self {
        Self::Rule(source)
    }
}
