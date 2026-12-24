use std::fmt;
use std::io;
use std::time::Duration;

#[derive(Debug)]
pub enum ScanError {
    Usage(String),
    Io { action: String, source: io::Error },
    Settings { line: usize, reason: String },
    SettingsFile(String),
    Baseline(String),
    Git(String),
    GitTimeout(Duration),
    Rule(regex::Error),
}

impl ScanError {
    pub fn io(action: impl Into<String>, source: io::Error) -> Self {
        Self::Io { action: action.into(), source }
    }
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(reason) => write!(f, "{reason} (see --help)"),
            Self::Io { action, source } => write!(f, "cannot {action}: {source}"),
            Self::Settings { line, reason } => {
                write!(f, "{}:{line}: {reason}", crate::settings::FILE_NAME)
            }
            Self::SettingsFile(reason) => {
                write!(f, "{}: {reason}", crate::settings::FILE_NAME)
            }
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
