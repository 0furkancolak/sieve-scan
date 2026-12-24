use std::fmt;
use std::io;
use std::time::Duration;

#[derive(Debug)]
pub enum ScanError {
    Usage(String),
    Io { action: String, source: io::Error },
    Allowlist { line: usize, reason: String },
    AllowlistFile(String),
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
            Self::Allowlist { line, reason } => {
                write!(f, "{}:{line}: {reason}", crate::allowlist::FILE_NAME)
            }
            Self::AllowlistFile(reason) => {
                write!(f, "{}: {reason}", crate::allowlist::FILE_NAME)
            }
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
