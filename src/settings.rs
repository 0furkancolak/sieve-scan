use std::io;
use std::path::Path;

use crate::content::{self, Content, DEFAULT_MAX_BYTES};
use crate::error::ScanError;
use crate::glob::Glob;
use crate::rules::{self, Rule};

#[cfg(test)]
mod tests;

pub const FILE_NAME: &str = ".sieve-scan-allow";
const INLINE_MARKER: &[u8] = b"sieve-scan:allow";
const MAX_CUSTOM_RULES: usize = 100;
const MAX_ID_LENGTH: usize = 64;

/// What the project allows, and the rules it adds.
#[derive(Default)]
pub struct Settings {
    allowed_paths: Vec<Glob>,
    allowed_rules: Vec<AllowedRule>,
    custom_rules: Vec<Rule>,
}

struct AllowedRule {
    id: String,
    line: usize,
}

impl Settings {
    /// A missing file means default settings.
    pub fn load(directory: &Path) -> Result<Self, ScanError> {
        match content::read_file(&directory.join(FILE_NAME), DEFAULT_MAX_BYTES) {
            Ok(content) => Self::from_content(content),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ScanError::io(format!("read {FILE_NAME}"), error)),
        }
    }

    pub fn from_content(content: Content) -> Result<Self, ScanError> {
        match content {
            Content::Text(bytes) => Self::parse(&bytes),
            Content::Binary => Err(ScanError::SettingsFile("not a text file".to_owned())),
            Content::TooLarge => Err(ScanError::SettingsFile("too large".to_owned())),
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, ScanError> {
        let text =
            std::str::from_utf8(bytes).map_err(|_| ScanError::SettingsFile("not valid UTF-8".to_owned()))?;
        let mut settings = Self::default();
        for (index, line) in text.lines().enumerate() {
            let line_number = index + 1;
            settings
                .add_line(line.trim(), line_number)
                .map_err(|reason| ScanError::Settings { line: line_number, reason })?;
        }
        settings.check_allowed_rules()?;
        Ok(settings)
    }

    fn add_line(&mut self, line: &str, line_number: usize) -> Result<(), String> {
        if line.is_empty() || line.starts_with('#') {
            return Ok(());
        }
        let (keyword, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match (keyword, rest.trim_start()) {
            ("path", pattern) if !pattern.is_empty() => self.allow_path(pattern),
            ("rule", id) if !id.is_empty() => {
                self.allowed_rules.push(AllowedRule { id: id.to_owned(), line: line_number });
                Ok(())
            }
            ("define", definition) => self.define_rule(definition),
            _ => {
                Err("expected `path <pattern>`, `rule <id>` or `define <id> <regular expression>`".to_owned())
            }
        }
    }

    fn allow_path(&mut self, pattern: &str) -> Result<(), String> {
        if pattern.starts_with('/') || pattern.starts_with("./") {
            return Err("paths are relative to the scan root, without a leading / or ./".to_owned());
        }
        let glob = Glob::new(pattern).map_err(|error| format!("invalid pattern: {error}"))?;
        self.allowed_paths.push(glob);
        Ok(())
    }

    fn define_rule(&mut self, definition: &str) -> Result<(), String> {
        let (id, pattern) = definition
            .split_once(char::is_whitespace)
            .ok_or_else(|| "expected `define <id> <regular expression>`".to_owned())?;
        if !is_valid_id(id) {
            return Err(format!("rule names use lower case letters, digits and `-`: {id:?}"));
        }
        if self.is_known_rule(id) {
            return Err(format!("the rule {id:?} already exists"));
        }
        if self.custom_rules.len() == MAX_CUSTOM_RULES {
            return Err(format!("more than {MAX_CUSTOM_RULES} rules"));
        }
        self.custom_rules.push(Rule::custom(id, pattern.trim_start())?);
        Ok(())
    }

    /// Runs last, because a rule can be allowed above the line that defines it.
    fn check_allowed_rules(&self) -> Result<(), ScanError> {
        match self.allowed_rules.iter().find(|rule| !self.is_known_rule(&rule.id)) {
            None => Ok(()),
            Some(rule) => {
                let reason = format!("unknown rule {:?}, known: {}", rule.id, self.known_rules().join(", "));
                Err(ScanError::Settings { line: rule.line, reason })
            }
        }
    }

    fn is_known_rule(&self, id: &str) -> bool {
        self.known_rules().contains(&id)
    }

    fn known_rules(&self) -> Vec<&str> {
        let mut known: Vec<&str> = rules::ids().collect();
        known.extend(self.custom_rules.iter().map(|rule| rule.id.as_str()));
        known
    }

    pub fn take_custom_rules(&mut self) -> Vec<Rule> {
        std::mem::take(&mut self.custom_rules)
    }

    pub fn allows_file(&self, path: &str) -> bool {
        self.allowed_paths.iter().any(|glob| glob.matches_file(path))
    }

    pub fn allows_directory(&self, path: &str) -> bool {
        self.allowed_paths.iter().any(|glob| glob.covers_directory(path))
    }

    pub fn allows_rule(&self, id: &str) -> bool {
        self.allowed_rules.iter().any(|allowed| allowed.id == id)
    }
}

fn is_valid_id(id: &str) -> bool {
    id.len() <= MAX_ID_LENGTH
        && id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn has_inline_marker(line: &[u8]) -> bool {
    line.windows(INLINE_MARKER.len()).any(|window| window == INLINE_MARKER)
}
